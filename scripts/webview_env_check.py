#!/usr/bin/env python3
"""Starts a normal Windows build of tpdf with another program's WebView2 settings.

Usage, on Windows, in a session with a desktop:
    python scripts/webview_env_check.py src-tauri/target/release/tpdf.exe

WHY THIS EXISTS. A program that opens a document in tpdf passes its environment
on, and WebView2 reads `WEBVIEW2_*` variables from it over what Tauri asks for.
On 2026-12-14 one handed tpdf its `WEBVIEW2_USER_DATA_FOLDER` and then ended
tpdf's WebView2 with its own (`docs/TRAPS.md`, *A program that opens a document in
tpdf can hand it a WebView2 folder, and then end tpdf's WebView2*). On 2026-12-16
an inherited `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<n>`
served tpdf's page to any local process. A normal build now removes every
`WEBVIEW2_*` variable first thing in `main` (`src-tauri/src/webview_env.rs`).

WHAT IT HOLDS, each line one check:

  1. with an inherited remote-debugging port, the port stays closed and tpdf's
     WebView2 is not started with the switch;
  2. with an inherited `WEBVIEW2_USER_DATA_FOLDER`, tpdf's WebView2 uses tpdf's
     own `EBWebView` folder;
  3. the inherited folder is the same after tpdf closes as before;
  4. a setting changed in that session is there after a restart without the
     variable: *Disable automatic update checks* (or *Enable*), read back through
     whether the launch writes an `[update] launch check` line to the log.

Each has a control that must pass first: a port this script opens is seen as
open, the start without any variable finds tpdf's WebView2 and its folder, the
folder comparison sees a file added to a copy, and the setting changed and read
back without any variable flips the log line. The last pair also puts the setting
back as it was, so a later update check finds updates switched on as before.

A NORMAL BUILD, NOT A CHECKS BUILD. A checks build keeps the variables, because
`webview_lost_check.py` and `tabs_check.py` set them on purpose (the `checks`
feature, which `tauri.checks.conf.json` turns on). Build it with
`npm run tauri build -- --no-bundle`; `run_on_windows.py --webview-env` does that
and runs this. Given a checks build, the check refuses with exit 2 rather than
failing: its WebView2 folder is the checks identity's.

IT TYPES INTO TPDF. Item 4 opens the command palette with Ctrl+K and types the
command's English title, so the window must keep the focus for a few seconds. It
waits for the desktop to be left alone first (`desktop_quiet.py`) and refuses with
`[BLOCKED]` and exit 3 when it is not, or when the window does not get the focus.

IT WRITES to tpdf's own WebView2 folder (`%LOCALAPPDATA%\\com.timostein.tpdf`),
which an installed tpdf on the same machine shares; the setting is put back.

Exit codes: 0 every check passed, 1 a check failed, 2 the run could not start,
3 blocked by a desktop in use.
"""

from __future__ import annotations

import ctypes
import json
import os
import re
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import desktop_quiet
from live_output import stream_results
from stray import clear_strays

#: What the window writes to the log when it asked for updates at launch.
LAUNCH_CHECK = "[update] launch check after"
#: tpdf's own WebView2 folder, under %LOCALAPPDATA%, for a normal build.
OWN_IDENTIFIER = "com.timostein.tpdf"
#: The palette's command titles, English (`src/lib/appcommands.ts`).
TURN_OFF = "Disable automatic update checks"
TURN_ON = "Enable automatic update checks"
#: How long a start may take before tpdf's WebView2 page renderer runs.
START_SECONDS = 60.0
#: How long the launch update check may take to reach the log. It is in the log
#: about a second after start (`docs/TRAPS.md`); the rest is a slow network.
UPDATE_SECONDS = 25.0

failures = 0


def check(label: str, condition: object, detail: object = "") -> bool:
    """Print one result; a failure shows what was found instead."""
    global failures
    if condition:
        print(f"[OK] {label}")
        return True
    failures += 1
    print(f"[FAIL] {label} -- found: {detail}")
    return False


class Blocked(Exception):
    """The desktop is in use, or the window could not get the focus."""


def webview_processes() -> list[dict]:
    """Every msedgewebview2.exe: id, parent and command line."""
    script = (
        "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
        "Select-Object ProcessId, ParentProcessId, CommandLine | ConvertTo-Json -Compress"
    )
    done = subprocess.run(
        ["powershell", "-NoProfile", "-Command", script],
        capture_output=True,
        text=True,
        check=True,
        timeout=60,
    )
    text = done.stdout.strip()
    if not text:
        return []
    found = json.loads(text)
    return found if isinstance(found, list) else [found]


def user_data_dir(command: str) -> str | None:
    """The `--user-data-dir` a WebView2 browser process was started with."""
    match = re.search(r'--user-data-dir=(?:"([^"]+)"|(\S+))', command or "")
    return (match.group(1) or match.group(2)) if match else None


def browser_of(pid: int) -> dict | None:
    """tpdf's WebView2 browser process: the one it started, with no `--type`."""
    for process in webview_processes():
        command = process.get("CommandLine") or ""
        if process.get("ParentProcessId") == pid and "--type=" not in command:
            return process
    return None


def renderer_running(browser: dict) -> bool:
    """Whether the browser process has a page renderer yet."""
    return any(
        process.get("ParentProcessId") == browser["ProcessId"]
        and "--type=renderer" in (process.get("CommandLine") or "")
        for process in webview_processes()
    )


def port_open(port: int) -> bool:
    with socket.socket() as probe:
        probe.settimeout(0.5)
        return probe.connect_ex(("127.0.0.1", port)) == 0


def free_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def snapshot(folder: Path) -> dict[str, tuple[int, int]]:
    """Every file under `folder`: size and modification time, by relative path."""
    return {
        str(path.relative_to(folder)): (path.stat().st_size, path.stat().st_mtime_ns)
        for path in sorted(folder.rglob("*"))
        if path.is_file()
    }


def top_window(pid: int) -> int | None:
    """The visible top-level window of this process, or None."""
    from ctypes import wintypes

    user = ctypes.windll.user32
    found: list[int] = []

    def visit(hwnd: int, _: int) -> bool:
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd) and not user.GetWindow(hwnd, 4):
            found.append(hwnd)
            return False
        return True

    user.EnumWindows(ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)(visit), 0)
    return found[0] if found else None


def send_keys(events: list[tuple[int, int, int]]) -> None:
    """`SendInput` of (virtual key, scan code, flags) keyboard events, in order."""
    from ctypes import wintypes

    class KeyboardInput(ctypes.Structure):
        _fields_ = [
            ("vk", wintypes.WORD),
            ("scan", wintypes.WORD),
            ("flags", wintypes.DWORD),
            ("time", wintypes.DWORD),
            ("extra", ctypes.c_size_t),
        ]

    class Union(ctypes.Union):
        # The mouse member is the largest; its size is the union's.
        _fields_ = [("ki", KeyboardInput), ("pad", ctypes.c_byte * 32)]

    class Input(ctypes.Structure):
        _fields_ = [("type", wintypes.DWORD), ("u", Union)]

    for vk, scan, flags in events:
        item = Input(type=1)  # INPUT_KEYBOARD
        item.u.ki = KeyboardInput(vk, scan, flags, 0, 0)
        if ctypes.windll.user32.SendInput(1, ctypes.byref(item), ctypes.sizeof(item)) != 1:
            raise OSError(f"SendInput refused key {vk:#x}/{scan:#x}")
        time.sleep(0.02)


def run_command(pid: int, title: str) -> None:
    """Opens tpdf's command palette and runs the command with this title."""
    from mark_check import raise_window

    reason = desktop_quiet.wait_until_quiet()
    if reason:
        raise Blocked(reason)
    user = ctypes.windll.user32
    raise_window(user, pid)
    window = top_window(pid)
    if not window or user.GetForegroundWindow() != window:
        raise Blocked(
            f"tpdf's window did not get the focus (foreground {user.GetForegroundWindow():#x})"
        )
    control, key_k, enter, up, unicode = 0x11, 0x4B, 0x0D, 0x0002, 0x0004
    send_keys([(control, 0, 0), (key_k, 0, 0), (key_k, 0, up), (control, 0, up)])
    time.sleep(1.0)
    typed = []
    for char in title:
        typed += [(0, ord(char), unicode), (0, ord(char), unicode | up)]
    send_keys(typed)
    time.sleep(0.5)
    if user.GetForegroundWindow() != window:
        raise Blocked("tpdf's window lost the focus while the command was typed")
    send_keys([(enter, 0, 0), (enter, 0, up)])
    time.sleep(1.0)


class Run:
    """One start of tpdf, with its log and the environment it was given."""

    def __init__(self, exe: Path, scratch: Path, name: str, extra: dict[str, str]) -> None:
        self.log = scratch / f"{name}.log"
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith("WEBVIEW2_")}
        env.update(
            TPDF_LOG_FILE=str(self.log),
            TPDF_SESSION_FILE=str(scratch / f"{name}-session.json"),
            **extra,
        )
        self.app = subprocess.Popen(
            [str(exe)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        self.browser: dict | None = None

    def wait_for_page(self) -> bool:
        """True once tpdf's WebView2 has a page renderer; False if tpdf ended or it did not."""
        deadline = time.monotonic() + START_SECONDS
        while time.monotonic() < deadline and self.app.poll() is None:
            self.browser = self.browser or browser_of(self.app.pid)
            if self.browser and renderer_running(self.browser):
                return True
            time.sleep(0.5)
        return False

    def said(self) -> str:
        return self.log.read_text(encoding="utf-8", errors="replace") if self.log.exists() else ""

    def checked_for_updates(self) -> bool:
        """Whether the launch update check reached the log within its time."""
        deadline = time.monotonic() + UPDATE_SECONDS
        while time.monotonic() < deadline:
            if LAUNCH_CHECK in self.said():
                return True
            time.sleep(0.5)
        return False

    def close(self) -> int | None:
        """Asks the window to close, as its close button does; the exit code, or None."""
        window = top_window(self.app.pid) if self.app.poll() is None else None
        if window:
            ctypes.windll.user32.PostMessageW(window, 0x0010, 0, 0)  # WM_CLOSE
        try:
            return self.app.wait(timeout=20)
        except subprocess.TimeoutExpired:
            return None

    def end(self) -> None:
        """Ends this run's tpdf and its children if it is still there."""
        if self.app.poll() is None:
            subprocess.run(
                ["taskkill", "/T", "/F", "/PID", str(self.app.pid)],
                capture_output=True,
                check=False,
            )
            self.app.wait()


def main() -> int:
    stream_results()
    if sys.platform != "win32":
        print("[FAIL] this check is about WebView2 and runs on Windows only")
        return 2
    if len(sys.argv) != 2:
        print("Usage: python scripts/webview_env_check.py src-tauri/target/release/tpdf.exe")
        return 2
    exe = Path(sys.argv[1]).resolve()
    if not exe.is_file():
        print(f"[FAIL] {exe} is missing")
        return 2
    clear_strays(exe)
    own = Path(os.environ["LOCALAPPDATA"]) / OWN_IDENTIFIER / "EBWebView"
    runs: list[Run] = []
    automatic: bool | None = None

    def start(name: str, scratch: Path, extra: dict[str, str] | None = None) -> Run:
        run = Run(exe, scratch, name, extra or {})
        runs.append(run)
        print(f"=== {name}")
        return run

    with tempfile.TemporaryDirectory(prefix="tpdf-webview-env-", ignore_cleanup_errors=True) as tmp:
        scratch = Path(tmp)
        try:
            # Control: no variable. Which folder tpdf's WebView2 uses, and whether
            # this launch checks for updates, which is the setting item 4 turns.
            plain = start("control: no inherited variable", scratch)
            if not plain.wait_for_page():
                print(
                    f"[FAIL] tpdf's WebView2 page never started (exit {plain.app.poll()}); "
                    "if another tpdf is running, the single-instance plugin took this launch"
                )
                return 2
            folder = user_data_dir(plain.browser["CommandLine"]) if plain.browser else None
            print(f"[INFO] tpdf's WebView2 folder: {folder}")
            if folder and folder.rstrip("\\").lower().endswith(".checks\\ebwebview"):
                print(
                    "[FAIL] this is a checks build, which keeps the inherited variables on "
                    "purpose; build a normal one with `npm run tauri build -- --no-bundle`"
                )
                return 2
            check(
                "control: tpdf's WebView2 uses tpdf's own folder",
                folder and Path(folder).resolve() == own.resolve(),
                folder,
            )
            automatic = plain.checked_for_updates()
            print(f"[INFO] automatic update checks are {'on' if automatic else 'off'}")
            plain.close()

            # Control for item 1: the probe sees a port that is open.
            with socket.socket() as listener:
                listener.bind(("127.0.0.1", 0))
                listener.listen()
                check(
                    "control: an open port is seen as open",
                    port_open(listener.getsockname()[1]),
                    "closed",
                )
            port = free_port()
            debug = start(
                "an inherited remote-debugging port",
                scratch,
                {"WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={port}"},
            )
            if check("tpdf's page starts", debug.wait_for_page(), debug.app.poll()):
                time.sleep(3)
                check(f"port {port} stays closed", not port_open(port), "open")
                command = (debug.browser or {}).get("CommandLine") or ""
                check(
                    "tpdf's WebView2 was not started with --remote-debugging-port",
                    "--remote-debugging-port" not in command,
                    command[:300],
                )
            debug.close()

            # Items 2 to 4: another program's folder, with a file of its own in it.
            foreign = scratch / "foreign"
            (foreign / "EBWebView").mkdir(parents=True)
            (foreign / "the other program.txt").write_text("not tpdf's\n", encoding="utf-8")
            before = snapshot(foreign)
            copy = scratch / "control-copy"
            copy.mkdir()
            (copy / "the other program.txt").write_text("not tpdf's\n", encoding="utf-8")
            unchanged = snapshot(copy)
            (copy / "added").write_text("x", encoding="utf-8")
            check(
                "control: the folder comparison sees a file added",
                snapshot(copy) != unchanged and "the other program.txt" in before,
                snapshot(copy),
            )
            inherited = start(
                "an inherited WebView2 folder",
                scratch,
                {"WEBVIEW2_USER_DATA_FOLDER": str(foreign)},
            )
            if check("tpdf's page starts", inherited.wait_for_page(), inherited.app.poll()):
                used = user_data_dir((inherited.browser or {}).get("CommandLine") or "")
                check(
                    "tpdf's WebView2 uses tpdf's own folder, not the inherited one",
                    used and Path(used).resolve() == own.resolve(),
                    used,
                )
                inherited.checked_for_updates()  # let the page settle before typing
                run_command(inherited.app.pid, TURN_ON if not automatic else TURN_OFF)
            check("tpdf closes", inherited.close() == 0, inherited.app.poll())
            ignored = [line for line in inherited.said().splitlines() if "[webview]" in line]
            check(
                "the log names the inherited WebView2 setting tpdf ignored",
                any("ignored the inherited WEBVIEW2_USER_DATA_FOLDER" in line for line in ignored),
                ignored,
            )
            check(
                "the inherited folder is unchanged",
                snapshot(foreign) == before,
                sorted(set(snapshot(foreign)) ^ set(before))[:5],
            )

            after = start("a restart without the variable", scratch)
            if check("tpdf's page starts", after.wait_for_page(), after.app.poll()):
                check(
                    "the setting changed in that session is there after the restart",
                    after.checked_for_updates() is not automatic,
                    f"automatic update checks still {'on' if automatic else 'off'}",
                )
                # The control for that line, and the way back: the same change
                # made without any variable, read back by another restart.
                run_command(after.app.pid, TURN_ON if automatic else TURN_OFF)
            after.close()
            back = start("control: the setting put back, after a restart", scratch)
            if check("tpdf's page starts", back.wait_for_page(), back.app.poll()):
                check(
                    "control: the setting changed without any variable reads back",
                    back.checked_for_updates() is automatic,
                    f"automatic update checks are not {'on' if automatic else 'off'} again",
                )
            back.close()
        except Blocked as blocked:
            if automatic is not None:
                print(
                    f"[WARN] automatic update checks were {'on' if automatic else 'off'} "
                    "before this run, and may not be now"
                )
            return desktop_quiet.refuse(str(blocked))
        finally:
            for run in runs:
                run.end()
    print(f"[FAIL] {failures} check(s) failed" if failures else "[OK] all checks passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
