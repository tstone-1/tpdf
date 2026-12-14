"""Guards shared by every script that drives a frame loop inside the webview.

WebKit suspends a page whose window is not visible, and behind a lock screen or
a dark display every window qualifies. The suspension stops
`requestAnimationFrame` *and* `setTimeout`, so a run in that state does not go
slowly -- it does not go at all, and it cannot report that, because whatever
would report it is suspended alongside the thing it was watching.

Both callers need exactly this and the message is long, so it lives once. A
second copy would drift, and the copy that drifted would be the one printed at
the moment someone is trying to work out why nothing happened.

`require_visible_session` answers the question *before* a run, and that leaves the
harder half: the screen can lock, or a window can be covered, **during** one. Then
a harness reports a timeout, which is the same thing it reports for a page stuck in
a loop. `diagnose_silence` samples recent CPU usage. The viewer watchdog
reports window visibility separately on macOS.
"""

from __future__ import annotations

import os
import subprocess
import sys
import time

LOCKED_MESSAGE = """[FAIL] the screen is locked, so every window is occluded and WebKit
       suspends the page. requestAnimationFrame never fires and the
       run cannot even time itself out. Unlock and re-run.

       There is no way to unlock a macOS session from a script, by
       design, so this can only be prevented rather than recovered
       from. Holding `caffeinate -du` covers one run and not the gap
       before it -- a long headless bench alongside it holds nothing.
       Wrap a whole batch instead:

           caffeinate -du bash -c '<run> ; <run> ; <run>'"""


def hold_display_awake() -> subprocess.Popen[bytes] | None:
    """Keeps the display awake and on for as long as this process lives.

    `-u` as well as `-d`: `-d` only prevents the display going idle, and a
    display that is already off stays off. `-u` declares user activity, which
    turns it back on. The assertion is released when this process exits.
    """
    if sys.platform != "darwin":
        return None
    try:
        return subprocess.Popen(
            ["caffeinate", "-du", "-w", str(os.getpid())],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    except OSError:
        print(
            "[WARN] caffeinate not available; a sleeping display will hang the run", file=sys.stderr
        )
        return None


def screen_is_locked() -> bool:
    """Whether the login session is locked, which makes every window invisible."""
    if sys.platform != "darwin":
        return False
    result = subprocess.run(
        ["ioreg", "-n", "Root", "-d1", "-a"], capture_output=True, text=True, check=False
    )
    marker = "<key>CGSSessionScreenIsLocked</key>"
    index = result.stdout.find(marker)
    return index >= 0 and "<true/>" in result.stdout[index : index + 120]


def _cpu_seconds(pid: int) -> float | None:
    """CPU time the process has used so far, in seconds, or `None` if it is gone."""
    if sys.platform == "win32":
        return None
    result = subprocess.run(
        ["ps", "-o", "cputime=", "-p", str(pid)], capture_output=True, text=True, check=False
    )
    text = result.stdout.strip()
    if not text:
        return None
    # `[[dd-]hh:]mm:ss[.ss]`, most-significant part first, so parse from the end.
    parts = text.replace("-", ":").split(":")
    try:
        numbers = [float(part) for part in parts]
    except ValueError:
        return None
    seconds = 0.0
    for factor, number in zip((1, 60, 3600, 86400), reversed(numbers)):
        seconds += factor * number
    return seconds


def diagnose_silence(pid: int, seconds: float = 2.0) -> str:
    """Report recent CPU use when the outer timeout beats the native watchdog.

    A process waiting for a reply can use as little CPU as a suspended one.
    Sample the delta because a lifetime average includes the initial render.
    """
    before = _cpu_seconds(pid)
    if before is None:
        return "process CPU time unavailable at timeout"
    time.sleep(seconds)
    after = _cpu_seconds(pid)
    if after is None:
        return "process CPU time unavailable on the second sample"
    sample = f"the process used {after - before:.2f}s of CPU in {seconds:.0f}s"
    if screen_is_locked():
        return f"{sample}. The screen locked during the run."
    return f"{sample}. Check the last viewer step and its page visibility."


def require_visible_session() -> bool:
    """Refuses to continue behind a lock screen, and holds the display awake."""
    if screen_is_locked():
        print(LOCKED_MESSAGE, file=sys.stderr)
        return False
    hold_display_awake()
    return True
