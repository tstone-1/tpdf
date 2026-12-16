#!/usr/bin/env python3
"""Ends tpdf's WebView2 under a running window and requires tpdf to say so and exit.

Windows only. On 2026-12-14 a program that opened its exported PDF in tpdf passed
its own `WEBVIEW2_USER_DATA_FOLDER` on, and on finishing ended every WebView2
process of that folder. tpdf kept a black window that its close button could not
close, because the close waits for the page, and the page was gone. Only Task
Manager ended it. `src-tauri/src/webview_lost.rs` is the answer: on
`ProcessFailed` for the browser or the page's renderer it shows a message and
exits with code 3.

This check does what that program did. It starts tpdf with a WebView2 folder of its
own, waits for the page's renderer, ends every WebView2 process whose command line
names that folder, and then requires, in order:

  1. tpdf still running before the WebView2 processes are ended (the control: a
     tpdf that exits by itself would pass everything below for the wrong reason);
  2. a message box owned by tpdf, titled `tpdf`, whose text says the window
     stopped working and that unsaved changes are lost;
  3. after OK, tpdf gone with exit code 3, and the log line
     `[webview] the page is lost; tpdf closes`.

The binary must have the page built in and keep the inherited folder: `npm run build`,
then `cargo build --features tauri/custom-protocol,checks --bin tpdf`. Without the
`checks` feature tpdf removes every `WEBVIEW2_*` variable at startup
(`src-tauri/src/webview_env.rs`), its WebView2 never uses this folder, and the check
stops at *the page's renderer never started*. No other tpdf of the same
identifier may run: the single-instance plugin would hand this launch to it, and
the check reports that rather than a pass.

Usage: python scripts/webview_lost_check.py src-tauri/target/debug/tpdf.exe
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

LOST_LINE = "[webview] the page is lost; tpdf closes"
EXIT_CODE = 3
BM_CLICK = 0x00F5
#: The control id of a message box's text.
MESSAGE_TEXT_ID = 0xFFFF

failures = 0


def check(label: str, condition: object, detail: object = "") -> None:
    """Print one result; a failure shows what was found instead."""
    global failures
    if condition:
        print(f"[OK] {label}")
    else:
        failures += 1
        print(f"[FAIL] {label} -- found: {detail}")


def webview_processes(folder: Path) -> list[tuple[int, str]]:
    """Process id and command line of each WebView2 process using this folder."""
    script = (
        "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
        "Where-Object { $_.CommandLine -like ('*' + $env:LOST_CHECK_FOLDER + '*') } | "
        "ForEach-Object { '{0} {1}' -f $_.ProcessId, $_.CommandLine }"
    )
    env = dict(os.environ, LOST_CHECK_FOLDER=str(folder))
    done = subprocess.run(
        ["powershell", "-NoProfile", "-Command", script],
        env=env,
        capture_output=True,
        text=True,
        check=True,
        timeout=60,
    )
    found = []
    for line in done.stdout.splitlines():
        pid, _, command = line.strip().partition(" ")
        if pid.isdigit():
            found.append((int(pid), command))
    return found


def workers_of(pid: int) -> list[int]:
    """Process ids of the tpdf processes this process started: its render workers."""
    script = (
        "Get-CimInstance Win32_Process -Filter \"Name='tpdf.exe'\" | "
        "Where-Object { $_.ParentProcessId -eq [int]$env:LOST_CHECK_PARENT } | "
        "ForEach-Object { $_.ProcessId }"
    )
    env = dict(os.environ, LOST_CHECK_PARENT=str(pid))
    done = subprocess.run(
        ["powershell", "-NoProfile", "-Command", script],
        env=env,
        capture_output=True,
        text=True,
        check=True,
        timeout=60,
    )
    return [int(line) for line in done.stdout.split() if line.isdigit()]


def message_box(pid: int) -> tuple[int, str, str] | None:
    """The first dialog window of this process: handle, title and message text."""
    user32 = ctypes.windll.user32
    found: list[tuple[int, str, str]] = []

    def visit(hwnd: int, _: int) -> bool:
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value != pid:
            return True
        kind = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, kind, 64)
        if kind.value != "#32770":
            return True
        title = ctypes.create_unicode_buffer(256)
        user32.GetWindowTextW(hwnd, title, 256)
        text = ctypes.create_unicode_buffer(2048)
        user32.GetDlgItemTextW(hwnd, MESSAGE_TEXT_ID, text, 2048)
        found.append((hwnd, title.value, text.value))
        return False

    callback = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)(visit)
    user32.EnumWindows(callback, 0)
    return found[0] if found else None


def buttons_of(dialog: int) -> list[int]:
    """The handles of a dialog's child windows of class Button."""
    user32 = ctypes.windll.user32
    found: list[int] = []

    def visit(hwnd: int, _: int) -> bool:
        kind = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, kind, 64)
        if kind.value == "Button":
            found.append(hwnd)
        return True

    callback = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)(visit)
    user32.EnumChildWindows(wt.HWND(dialog), callback, 0)
    return found


def wait_for(what: str, ready, seconds: float):
    """Poll `ready` until it returns something true, or None after `seconds`."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = ready()
        if value:
            return value
        time.sleep(0.25)
    print(f"[INFO] gave up waiting for {what} after {seconds:.0f} s")
    return None


def main() -> int:
    if sys.platform != "win32":
        print("[FAIL] this check ends WebView2 processes and runs on Windows only")
        return 1
    if len(sys.argv) != 2:
        print("Usage: python scripts/webview_lost_check.py src-tauri/target/debug/tpdf.exe")
        return 2
    exe = Path(sys.argv[1]).resolve()
    if not exe.is_file():
        print(f"[FAIL] {exe} is missing")
        return 1
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        folder = Path(tmp) / "webview"
        folder.mkdir()
        log = Path(tmp) / "tpdf.log"
        env = dict(
            os.environ,
            WEBVIEW2_USER_DATA_FOLDER=str(folder),
            TPDF_LOG_FILE=str(log),
            TPDF_SESSION_FILE=str(Path(tmp) / "session.json"),
        )
        app = subprocess.Popen(
            [str(exe)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        try:
            renderer = wait_for(
                "the page's renderer",
                lambda: (
                    app.poll() is not None
                    or any("--type=renderer" in command for _, command in webview_processes(folder))
                ),
                60,
            )
            if app.poll() is not None:
                print(
                    f"[FAIL] tpdf exited with code {app.returncode} before its page ran; if another tpdf "
                    "is running, the single-instance plugin handed this launch to it"
                )
                return 1
            if not renderer:
                print(
                    "[FAIL] the page's renderer never started in the folder this check gave; "
                    "a build without the `checks` feature ignores WEBVIEW2_USER_DATA_FOLDER"
                )
                return 1
            time.sleep(3)  # the page loads and registers its close handler
            check("tpdf runs until its web view is ended", app.poll() is None, app.returncode)
            # The control for the last check: workers that never started cannot fail to end.
            check(
                "tpdf has started a render worker", workers_of(app.pid) != [], workers_of(app.pid)
            )
            ended = webview_processes(folder)
            for pid, _ in ended:
                subprocess.run(
                    ["taskkill", "/F", "/PID", str(pid)], capture_output=True, check=False
                )
            print(f"[INFO] ended {len(ended)} WebView2 processes")
            box = wait_for(
                "the message box", lambda: app.poll() is None and message_box(app.pid), 20
            )
            check("tpdf shows a message box titled tpdf", box is not None and box[1] == "tpdf", box)
            text = box[2] if box else ""
            check(
                "the message says the window stopped working and unsaved changes are lost",
                "stopped working" in text and "not saved are lost" in text,
                text,
            )
            if box:
                # Its one button, clicked. Not by IDOK: an MB_OK box's button has
                # control id 2, so a WM_COMMAND IDOK posted to the box left it open,
                # with its thread answering (measured 2026-12-14).
                buttons = buttons_of(box[0])
                check("the message box has one button", len(buttons) == 1, buttons)
                for button in buttons[:1]:
                    ctypes.windll.user32.PostMessageW(button, BM_CLICK, 0, 0)
                gone = wait_for(
                    "the message box to close",
                    lambda: not ctypes.windll.user32.IsWindow(box[0]),
                    10,
                )
                check("OK closes the message box", gone, "still open")
            try:
                code = app.wait(timeout=20)
            except subprocess.TimeoutExpired:
                code = None
            check(f"after OK tpdf exits with code {EXIT_CODE}", code == EXIT_CODE, code)
            left = (
                wait_for("the render workers to end", lambda: not workers_of(app.pid), 10)
                if code is not None
                else None
            )
            check("its render workers end with it", left is True, workers_of(app.pid))
            said = log.read_text(encoding="utf-8", errors="replace") if log.exists() else ""
            for line in said.splitlines():
                if "[webview]" in line:
                    print(f"[INFO] log: {line}")
            # WebView2 reports the browser and the renderer each; one close, one message.
            check(
                "the log says once why tpdf closed",
                said.count(LOST_LINE) == 1,
                said.count(LOST_LINE),
            )
        finally:
            if app.poll() is None:
                app.kill()
                app.wait()
            for pid, _ in webview_processes(folder):
                subprocess.run(
                    ["taskkill", "/F", "/PID", str(pid)], capture_output=True, check=False
                )
    print(f"[FAIL] {failures} check(s) failed" if failures else "[OK] all checks passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
