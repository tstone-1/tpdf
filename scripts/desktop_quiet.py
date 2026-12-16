"""Waits for the Windows desktop to be left alone before a check that needs the focus.

WHY THIS EXISTS. A window check that types into tpdf or copies to the clipboard
fails when its window loses the focus during the phase (`docs/TRAPS.md`, *A window
check that copies to the clipboard fails when the window loses focus, and passes
run alone*). A person working at the machine takes it, and `run_on_windows.py`
cannot tell: it sees the session as `Active` whether anybody is at it or not. So
the phase reads the time since the last keyboard or mouse input itself, and waits
for a quiet spell or refuses with `[BLOCKED]`, an outcome of its own that the
release run counts apart from a failure (`window_checks.py`).

`GetLastInputInfo` answers only for the session the calling process runs in. Over
ssh it reports the ssh session, which has no keyboard, so this runs inside the
check, in the desktop session where the scheduled task started it.

THE CHECK'S OWN INPUT COUNTS TOO. `mark_check.py` sends one synthetic F24 press to
get past Windows' foreground lock, and synthetic input moves the last input time
like a real key does. So the phase after a mark check waits until that press is
`QUIET_SECONDS` old, which is part of what the constant is chosen against.

Off Windows nothing here waits.
"""

from __future__ import annotations

import sys
import time

#: The exit code of a check that refused to run because the desktop was in use.
#: Not 1, so `window_checks.py` can count it apart from a failure, and not 2,
#: which several checks use for a run that could not start.
BLOCKED = 3

#: How long the desktop must have had no input before a focus-sensitive phase.
#:
#: Measured on the Windows test machine, 2026-12-16, with nobody at it: in each of
#: the three mark phases tpdf held the focus for 0.3 to 0.6 s, from raising its
#: window to its exit, and the next mark phase started 0.8 and 1.6 s after the
#: previous one's own F24 press. So every mark phase after the first waits this
#: long whatever a person does: 10 s costs a run 20 s, where 30 s cost it 60 s.
#: Against a window that short, a person who has not touched the machine for 10 s
#: is unlikely to take the focus in it. How long a person at work pauses was not
#: measured; a person who pauses longer and comes back in that half second still
#: gets the focus refusal, which is now `[BLOCKED]` and not a failure.
QUIET_SECONDS = 10.0

#: How long a phase waits for that quiet before it refuses: the previous phase's
#: own press (`QUIET_SECONDS`) and a few short pauses of a person. A person who
#: goes on working past it gets `[BLOCKED]` rather than a run held for minutes.
WAIT_SECONDS = 60.0


def idle_seconds() -> float | None:
    """Seconds since this session's last keyboard or mouse input; None off Windows."""
    if sys.platform != "win32":
        return None
    import ctypes
    from ctypes import wintypes

    class LastInputInfo(ctypes.Structure):
        _fields_ = [("size", wintypes.UINT), ("time", wintypes.DWORD)]

    info = LastInputInfo()
    info.size = ctypes.sizeof(info)
    if not ctypes.windll.user32.GetLastInputInfo(ctypes.byref(info)):
        return None
    # Both are milliseconds since boot in 32 bits, so the difference wraps with them.
    now = ctypes.windll.kernel32.GetTickCount() & 0xFFFFFFFF
    return ((now - info.time) & 0xFFFFFFFF) / 1000.0


def wait_until_quiet(
    quiet: float = QUIET_SECONDS,
    limit: float = WAIT_SECONDS,
    idle=idle_seconds,
    sleep=time.sleep,
    clock=time.monotonic,
) -> str | None:
    """None once the desktop has had no input for `quiet` seconds, else why not.

    The reason is the line after `[BLOCKED]`. `idle`, `sleep` and `clock` are
    seams for the unit tests.
    """
    deadline = clock() + limit
    waited = False
    while True:
        seconds = idle()
        if seconds is None:
            return None
        if seconds >= quiet:
            if waited:
                print(f"[INFO] the desktop has had no input for {seconds:.0f} s; going on")
            return None
        if clock() + (quiet - seconds) > deadline:
            return (
                f"the desktop had input {seconds:.0f} s ago and was not left alone for "
                f"{quiet:.0f} s within {limit:.0f} s; somebody is using this machine"
            )
        if not waited:
            print(
                f"[INFO] the desktop had input {seconds:.1f} s ago; waiting for "
                f"{quiet:.0f} s without any before taking the focus"
            )
            waited = True
        sleep(min(quiet - seconds, 5.0))


def refuse(reason: str) -> int:
    """Prints the `[BLOCKED]` line and returns the exit code that goes with it."""
    print(f"[BLOCKED] {reason}")
    return BLOCKED
