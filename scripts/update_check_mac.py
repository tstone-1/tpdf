#!/usr/bin/env python3
"""Runs the previous release on a Mac and applies the published update to it.

Usage, on a Mac, logged in, with a session that is not locked:
    python3 scripts/update_check_mac.py <tpdf_<previous>_aarch64.dmg> <document.pdf>

WHY THIS EXISTS. It is `update_check.py` for the other platform: `BUILD.md`,
*Cutting a release*, step 12, as one command. No test fetches the real
`latest.json`, checks a real signature or replaces a real bundle; the step was
done by hand and so was skipped.

WHAT IT DOES, in order, and each line it prints is one check:
  1. reads `latest.json` as an installed copy does, for the version on offer;
  2. copies the previous release's application out of its disk image into a
     scratch folder, and starts it on a copy of the document that lies under a
     folder with a space in its name;
     every other visible app is hidden for the run and shown again
     after it, because a window in front of the relaunched copy keeps its
     page from drawing (`other_apps_hidden`);
  3. waits for *Install update* in the application's menu to become available,
     which is the offer, and chooses it; when the copy's own check was
     answered `current`, it quits the copy and starts it once more
     (`update_log.py`, `SECOND_START_S`);
  4. waits for *Restart to finish update* and chooses that;
  5. waits for the application to come back: another process from the same
     bundle, the tool inside the bundle at the new version, the document open
     again as two checks (the new process holds the file, and its menu has
     *Close tab* enabled), and *Install update* not available in the new copy;
  6. reads the replaced bundle's signature, which has to be the notarized
     Developer ID one;
  7. quits the application and removes the scratch folder.

On a Mac the two steps of 3 and 4 are two, where Windows has one: the plugin
replaces the bundle on disk and leaves the old process running until it is
restarted.

HOW THE MENU IS CHOSEN. Through System Events, which needs the Accessibility
permission for whatever starts this script (the terminal, or `sshd-keygen-
wrapper` for a run over SSH); without it the first read of the menu fails and
the run says so. The button in the window is not used: the accessibility tree
of the web view was measured as unreliable for it (`BUILD.md`, step 12), and
the menu is the application's own second way to the same command.

THE SESSION. As in `update_check.py`: the application is started with
`TPDF_SESSION_FILE` in the scratch folder, the real session file is moved away
for the run and put back, and after the restart the new process must hold the PDF open and offer
Close tab. The two are printed apart, so a failure names the half that failed: the file
handle is the back end's, the enabled menu item is the page's.

It refuses to start while tpdf is running. It needs the network.

CONTROL. `--control no-press` waits for the offer and chooses nothing. The run
then ends with exit code 0 exactly when the checks of the update failed and no
other did.

Exit codes: 0 every check passed, 1 a check failed, 2 the run could not start.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from collections.abc import Iterator
from pathlib import Path

from update_log import (
    SECOND_START_S,
    UpdateAttempt,
    explain,
    isolated_session,
    last_launch,
    log_timestamp,
    relaunched_answer,
    served_old,
)

LATEST = "https://github.com/tstone-1/tpdf/releases/latest/download/latest.json"
NAME = re.compile(r"^tpdf_(\d+\.\d+\.\d+)_aarch64\.dmg$")
REAL_SESSION = Path.home() / "Library/Application Support/com.timostein.tpdf/session.json"
# The names of the visible apps, one per line, so a name with a comma stays whole.
LIST_VISIBLE = (
    'tell application "System Events"\n'
    "set found to name of every process whose visible is true\n"
    "set AppleScript's text item delimiters to linefeed\n"
    "return found as text\n"
    "end tell"
)
# Sets one process's visibility; the name and the value come in as arguments.
SET_VISIBLE = (
    "on run argv\n"
    'tell application "System Events" to set visible of process (item 1 of argv) '
    'to ((item 2 of argv) is "true")\n'
    "end run"
)

NO_PRESS = [
    "Install update is chosen",
    "Restart to finish update becomes available",
    "the application that was running ends",
    "the application comes back",
    "the tool in the bundle is version",
    "the new process holds the document",
    "the new process offers Close tab",
    "the new copy offers no update",
]


class Checks:
    def __init__(self) -> None:
        self.failed: list[str] = []
        self.count = 0

    def note(self, ok: bool, name: str, detail: str = "") -> bool:
        self.count += 1
        if not ok:
            self.failed.append(name)
        print(f"{'[PASS]' if ok else '[FAIL]'} {name}{': ' + detail if detail else ''}", flush=True)
        return ok


def run(*command: str, timeout: float = 60) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            list(command), capture_output=True, text=True, timeout=timeout, check=False
        )
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(
            list(command), 124, "", f"no answer within {timeout:g} s"
        )


def offered() -> str:
    with urllib.request.urlopen(LATEST, timeout=30) as answer:
        manifest = json.load(answer)
    if "darwin-aarch64" not in manifest.get("platforms", {}):
        raise RuntimeError("latest.json offers nothing for darwin-aarch64")
    return str(manifest["version"])


def copies(binary: Path) -> list[int]:
    """The applications running this bundle's main binary.

    A worker is the same binary started by the application, so a process whose
    parent is one of these is left out (`update_check.py` has what counting
    them cost).
    """
    found: dict[int, int] = {}
    for line in run("ps", "-axo", "pid=,ppid=,args=").stdout.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and (parts[2] == str(binary) or parts[2].startswith(str(binary) + " ")):
            found[int(parts[0])] = int(parts[1])
    return [pid for pid, parent in found.items() if parent not in found]


def menu(pid: int, item: str, press: bool = False) -> str:
    """`enabled`, `disabled`, `pressed`, or what System Events said instead."""
    index, german = {
        "Install update": (2, "Update installieren"),
        "Restart to finish update": (2, "Neu starten, um das Update abzuschließen"),
        "Close tab": (3, "Tab schließen"),
    }[item]
    act = (
        'click targetItem\nreturn "pressed"' if press else "return (enabled of targetItem) as text"
    )
    script = f'''tell application "System Events" to tell (first process whose unix id is {pid})
        tell menu 1 of menu bar item {index} of menu bar 1
            if exists menu item "{item}" then
                set targetItem to menu item "{item}"
            else
                set targetItem to menu item "{german}"
            end if
            {act}
        end tell
    end tell'''
    asked = run("osascript", "-e", script, timeout=20)
    if asked.returncode:
        return asked.stderr.strip() or f"exit {asked.returncode}"
    answer = asked.stdout.strip()
    return {"true": "enabled", "false": "disabled"}.get(answer, answer)


def wait_for(pid: int, item: str, want: str, limit: float) -> str:
    said = ""
    deadline = time.monotonic() + limit
    while time.monotonic() < deadline:
        said = menu(pid, item)
        if said == want:
            break
        time.sleep(1)
    return said


def holds_file(pid: int, document: Path) -> bool:
    """The process holds the exact fixture open.

    The app retains the source handle for the deferred edit fingerprint. A recent
    path has no such handle. lsof intersects the PID and the file with -a.
    """
    held = run(
        "/usr/sbin/lsof", "-nP", "-a", "-p", str(pid), "-Fp", "--", str(document), timeout=10
    )
    return held.returncode == 0 and f"p{pid}" in held.stdout.splitlines()


def document_open(pid: int, document: Path) -> tuple[bool, str]:
    """The two halves of *the document is open again*, for one process.

    Whether it holds the file, and what its menu says of *Close tab*: `enabled`
    once the page has a tab. Both have to hold for the same process.
    """
    return holds_file(pid, document), menu(pid, "Close tab")


def update(
    checks: Checks,
    app: Path,
    document: Path,
    scratch: Path,
    old: str,
    new: str,
    wait: float,
    press: bool,
    attempt: UpdateAttempt,
) -> None:
    """`attempt` receives the first launch's answer and the outcome of a retry."""
    binary = app / "Contents/MacOS/tpdf"
    cli = app / "Contents/MacOS/tpdf-cli"
    session = scratch / "session.json"
    print(f"--- {old} opens the document and offers the update ---")
    log = scratch / "tpdf.log"
    said = run(str(cli), "--version").stdout.strip()
    checks.note(said.endswith(old), f"the tool in the bundle is version {old}", said)
    pid, opened = start(app, binary, document, session, log, wait)
    if not checks.note(bool(pid), "the application starts", opened):
        return
    try:
        offer = wait_for(pid, "Install update", "enabled", wait)
        attempt.answer = last_launch(log)
        if offer != "enabled" and served_old(log):
            attempt.second_offer = False
            print(
                f"[INFO] {old} was told it is current ({explain(log)}), while latest.json "
                f"offers {new}; it asks once per launch, so it is started again in "
                f"{SECOND_START_S} s, once"
            )
            stop(binary)
            time.sleep(SECOND_START_S)
            pid, opened = start(app, binary, document, session, log, wait)
            offer = wait_for(pid, "Install update", "enabled", wait) if pid else opened
            attempt.second_offer = offer == "enabled"
        checks.note(offer == "enabled", "the menu offers Install update", offer)
        if offer != "enabled":
            print(f"[INFO] the application's own update checks: {explain(scratch / 'tpdf.log')}")
            return
        if press:
            checks.note(
                menu(pid, "Install update", press=True) == "pressed", "Install update is chosen"
            )
        else:
            checks.note(False, "Install update is chosen", "not chosen")
        ready = wait_for(pid, "Restart to finish update", "enabled", wait * 3 if press else 10)
        checks.note(ready == "enabled", "Restart to finish update becomes available", ready)
        restart_after = log_timestamp()
        if ready == "enabled":
            menu(pid, "Restart to finish update", press=True)

        print("--- the application comes back as the new version ---")
        gone_by = time.monotonic() + (wait if ready == "enabled" else 5)
        while time.monotonic() < gone_by and pid in copies(binary):
            time.sleep(0.3)
        checks.note(pid not in copies(binary), "the application that was running ends")
        again: list[int] = []
        # Per new process: (holds the file, Close tab). The best one is reported.
        seen: dict[int, tuple[bool, str]] = {}
        deadline = time.monotonic() + (wait if ready == "enabled" else 5)
        while time.monotonic() < deadline:
            again = [p for p in copies(binary) if p != pid]
            seen = {p: document_open(p, document) for p in again}
            if any(held and tab == "enabled" for held, tab in seen.values()):
                break
            time.sleep(0.5)
        checks.note(bool(again), "the application comes back, from the same bundle")
        said = run(str(cli), "--version").stdout.strip()
        checks.note(said.endswith(new), f"the tool in the bundle is version {new}", said)
        held, tab = max(
            seen.values(), key=lambda s: (s[0] and s[1] == "enabled", s[0]), default=(False, "")
        )
        checks.note(
            held,
            "the new process holds the document, from under a folder with a space",
            str(document),
        )
        checks.note(
            tab == "enabled",
            "the new process offers Close tab",
            tab or "no new copy to ask",
        )
        if again:
            default_log = Path.home() / "Library/Logs/com.timostein.tpdf/tpdf.log"
            completed = relaunched_answer((log, default_log), restart_after, again[0], wait)
            now = menu(again[0], "Install update")
            checks.note(
                completed == "current" and now == "disabled",
                "the new copy offers no update",
                f"launch check: {completed or 'no answer'}; menu: {now}",
            )
        else:
            checks.note(False, "the new copy offers no update", "no new copy to ask")
        gate = run("spctl", "-a", "-vv", str(app))
        checks.note(
            "Notarized Developer ID" in gate.stderr,
            "the bundle on disk is notarized Developer ID",
            " ".join(gate.stderr.split())[:160],
        )
    finally:
        stop(binary)


def start(
    app: Path, binary: Path, document: Path, session: Path, log: Path, wait: float
) -> tuple[int, str]:
    """Starts the old copy on the document: its pid, or 0 and what `open` said."""
    opened = run(
        "open",
        "-n",
        "-a",
        str(app),
        str(document),
        "--env",
        f"TPDF_SESSION_FILE={session}",
        "--env",
        f"TPDF_LOG_FILE={log}",
    )
    first: list[int] = []
    deadline = time.monotonic() + wait
    while time.monotonic() < deadline and not first:
        first = copies(binary)
        time.sleep(0.3)
    return (first[0] if first else 0), opened.stderr.strip()


def stop(binary: Path) -> None:
    for running in copies(binary):
        run("kill", str(running))
    time.sleep(1)
    for running in copies(binary):
        run("kill", "-9", str(running))


@contextlib.contextmanager
def other_apps_hidden() -> Iterator[None]:
    """Hides every visible app for the run and shows each again afterwards.

    A window in front of the relaunched copy keeps WebKit from drawing its page,
    and the reopen half of step 5 then fails on a machine, not on the code: from
    2026-12-12 to 2026-12-14 the same release images failed here and passed after
    a restart. `run_on_mac.py` hides apps for the window checks for the same
    reason (`docs/TRAPS.md`, *A browser window left covering the second Mac's
    screen made the open check hang on every tree*). Hidden, never quit: each app
    keeps its windows and its work. When System Events refuses, the run says so
    and goes on.
    """
    listed = run("osascript", "-e", LIST_VISIBLE)
    names = [n for n in listed.stdout.splitlines() if n] if listed.returncode == 0 else []
    if listed.returncode != 0:
        print(f"[WARN] could not list the visible apps: {listed.stderr.strip()}")
    hidden: list[str] = []
    try:
        for name in names:
            done = run("osascript", "-e", SET_VISIBLE, name, "false")
            if done.returncode == 0:
                hidden.append(name)
            else:
                print(f"[WARN] could not hide {name}: {done.stderr.strip()}")
        if hidden:
            print(f"--- hidden for the run: {', '.join(hidden)} ---")
        yield
    finally:
        for name in hidden:
            run("osascript", "-e", SET_VISIBLE, name, "true")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("dmg", help="the disk image of the release before the published one")
    parser.add_argument("pdf")
    parser.add_argument("--wait", type=float, default=60)
    parser.add_argument("--control", choices=["no-press"])
    args = parser.parse_args()

    if sys.platform != "darwin":
        print("[ERROR] this check runs the macOS bundle; run it on a Mac")
        return 2
    dmg, pdf = Path(args.dmg).resolve(), Path(args.pdf).resolve()
    for path in (dmg, pdf):
        if not path.is_file():
            print(f"[ERROR] no {path}")
            return 2
    named = NAME.match(dmg.name)
    if not named:
        print(f"[ERROR] {dmg.name} does not name its version")
        return 2
    old = named.group(1)
    try:
        new = offered()
    except (RuntimeError, OSError, ValueError, KeyError) as e:
        print(f"[ERROR] {e}")
        return 2
    if new == old:
        print(f"[ERROR] latest.json offers {new}, which is the image given; give the one before")
        return 2
    if run("pgrep", "-x", "tpdf").stdout.strip():
        print("[ERROR] tpdf is running; a second start would be handed to it")
        return 2

    control = args.control
    if control:
        print("--- control: the offer is waited for and nothing is chosen ---")
    checks = Checks()
    attempt = UpdateAttempt()
    # Resolved, because `ps` prints the path without the `/var` link in it.
    try:
        with (
            isolated_session(REAL_SESSION),
            tempfile.TemporaryDirectory(prefix="tpdf-update-check-") as tmp,
        ):
            scratch = Path(tmp).resolve()
            mount = scratch / "image"
            spaced = scratch / "a folder with a space"
            spaced.mkdir()
            document = spaced / pdf.name
            shutil.copyfile(pdf, document)
            print(f"--- latest.json offers {new}; taking {old} out of {dmg.name} ---")
            attached = run(
                "hdiutil",
                "attach",
                "-nobrowse",
                "-readonly",
                "-mountpoint",
                str(mount),
                str(dmg),
                timeout=120,
            )
            app = scratch / "tpdf.app"
            copied = (
                attached.returncode == 0
                and run("ditto", str(mount / "tpdf.app"), str(app), timeout=120).returncode == 0
            )
            run("hdiutil", "detach", "-quiet", str(mount))
            if checks.note(
                copied,
                "the application is copied out of the disk image",
                "" if copied else attached.stderr.strip(),
            ):
                with other_apps_hidden():
                    update(
                        checks,
                        app,
                        document,
                        scratch,
                        old,
                        new,
                        args.wait,
                        press=control != "no-press",
                        attempt=attempt,
                    )
    except (OSError, RuntimeError) as exc:
        print(f"[ERROR] {exc}")
        return 2

    print()
    first = attempt.summary()
    if control:
        unexpected = [n for n in checks.failed if not any(n.startswith(e) for e in NO_PRESS)]
        missing = [e for e in NO_PRESS if not any(n.startswith(e) for n in checks.failed)]
        if unexpected or missing:
            print(
                f"[FAIL] control '{control}': did not fail but should have: {missing or 'nothing'}; "
                f"failed but should not have: {unexpected or 'nothing'}"
            )
            return 1
        print(
            f"[OK] control '{control}': what it is aimed at failed ({len(NO_PRESS)}), and nothing else"
        )
        return 0
    if checks.failed:
        print(
            f"[FAIL] {len(checks.failed)} of {checks.count} checks failed: {'; '.join(checks.failed)}; {first}"
        )
        return 1
    print(
        f"[OK] {checks.count}/{checks.count} checks passed: {old} updated itself to {new}; {first}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
