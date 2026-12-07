#!/usr/bin/env python3
"""Checks that a PDF handed to tpdf from outside actually opens.

Usage:
    scripts/open_check.py <app-bundle.app|tpdf.exe> <file.pdf> [--other OTHER.pdf] [--timeout SECONDS]

On macOS this takes the **`.app` bundle**, not the executable inside it, because the
cold-double-click phase goes through Launch Services and there is nothing else to hand
`open`. On Windows it takes the **executable**: there is no bundle and WebView2 needs no
bundle identity.

**Five of the six phases run on both platforms.** Only the cold double-click is macOS-only,
and for a reason that is not a gap: an Explorer or Linux file-manager double-click hands the
path over in `argv`,
which the `argv` phase already covers, so there is no second mechanism there to test. The
handover to a *running* app used to skip on Windows too and no longer does --- see
`HANDS_OVER_TO_RUNNING`. A phase with no route prints `[SKIP]` with its reason rather than
disappearing, so the phase names are the same list on both platforms.

What each phase asserts is in `src/lib/opencheck.ts`. What this script adds is
the delivery, which is the part that cannot be arranged from inside a process:

  * `argv`         -- the terminal and Windows double-click route.
  * `double-click` -- an Apple Event to a *cold* app. This is how virtually
                      everyone will actually open a document on macOS, and
                      nothing in `argv` arrives at all.
  * `beats`        -- a handed-over document wins over the remembered one.
  * `control`      -- with nothing handed over, the remembered one opens; without
                      this, `beats` passes on an app that ignores the session
                      entirely.
  * `race`         -- two opens issued without waiting for the first, the case
                      `openPath`'s chain exists for. Issued from inside the app:
                      Launch Services hands over one document at a time, so the
                      overlap cannot be arranged from out here.
  * `running`      -- an Apple Event wakes an app that is already up to handle
                      the queued document and acknowledge it.

The environment does reach an app that Launch Services started --- verified, and
it is what makes the double-click phase testable rather than merely argued. Both
`open` phases capture the app's stdout with `open --stdout`.

Requires an unlocked screen for the same reason the viewer check does. On macOS it
also needs a bundle rather than a raw binary, because WKWebView needs the bundle
identity or the page never runs; on Windows it needs a binary built with
`--features tauri/custom-protocol`, or the window shows "localhost refused to
connect" and no phase produces a summary. Note `webview_guard` returns early off
darwin, so on Windows nothing here protects against an *occluded* window --- and
Chromium throttles those too. Keep the window visible; see the trap.
"""

from __future__ import annotations

import argparse
import json
import os
import plistlib
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from harness_launch import SUMMARY, report, run_app
from live_output import stream_results
from stray import clear_strays
from webview_guard import require_visible_session

COLD_CLICK = "double-click (Apple Event, cold)"
"""The cold-launch phase's name, written once.

Two call sites use it --- `report` where the route exists and `skip` where it does
not --- and a phase name is what a reader diffs across platforms to see that the
list is the same one. Two copies of it would eventually differ, and the diff would
then show a check that had vanished on one platform when nothing had.
"""

RUNNING_HANDOVER = "a document handed to a running app"
"""The running-handover phase's name. See [`COLD_CLICK`]."""

PLACE = ["--page", "12", "--zoom", "fit-page"]
"""A place on the command line (`launch.rs`, `launchplace.ts`). Page 12 and fit
page because a document with no session opens at page 1 and fit width, so
neither can be satisfied by doing nothing. The document needs 12 pages."""

PLACED = "|12|page"
"""What `opencheck.ts` is told to expect of [`PLACE`]: the page and the fit."""

PLACED_ARGV = "argv with --page and --zoom"
FORWARD_ARGV = "argv with --forward-search"
"""LaTeX forward search on `testdata/synctex`: `main.tex` line 8 is on page 2,
so the page cannot be satisfied by a document opening where it starts."""
SYNCTEX = Path(__file__).resolve().parent.parent / "testdata" / "synctex"
PLACED_RUNNING = "--page and --zoom handed to a running app"

SECOND_EXIT_S = 15
"""How long a second launch that hands over may take to end. On macOS one that
found no window to take it would start a window of its own and never end."""

USES_LAUNCH_SERVICES = sys.platform == "darwin"
"""Whether launching goes through Launch Services and an `.app` bundle.

Split out from [`HANDS_OVER_TO_RUNNING`] on 2026-07-30, because that constant had been
standing for two different facts and flipping it for Windows broke the run instantly:
the harness demanded a `.app` on a platform that has none. They coincided only while
macOS was the only platform with a handover.

The two are genuinely independent. This one governs *how a launch is spelled* --- an
`.app` bundle, `open -a`, an Apple Event for a double-click. The other governs *whether a
second launch reaches the first process*, which Windows now does through argv forwarding
with no Launch Services anywhere in it.
"""

HANDS_OVER_TO_RUNNING = True
"""Whether this platform delivers a document to an app that is already running.

**Both platforms do, since 2026-07-30, by different routes.** macOS receives an Apple
Event in `RunEvent::Opened`, which is `#[cfg(target_os = "macos")]`. Windows had no
counterpart and this constant was `sys.platform == "darwin"` --- measured, not inferred:
two launches produced **two independent processes**, each with its own window and its own
worker pool, where macOS produced one app that swapped documents. That is now closed by
`tauri-plugin-single-instance`, whose callback forwards the second process's argv to the
first and exits, feeding the same `Launch` queue and emitting the same `OPEN_EVENT`.

Kept as a named constant rather than deleted along with the skip. It is the thing to flip
if a third platform arrives without a handover route, and it documents that the phase
below tests one *property* reached two ways rather than two different properties.

Named once rather than inlined, because `AGENTS.md` records what becomes of two copies
of a platform distinction --- and this file has just paid for the opposite mistake, one
name standing for two distinctions. See [`USES_LAUNCH_SERVICES`].
"""


def executable(target: Path) -> Path:
    """The binary to launch directly, given a bundle or a bare executable.

    Takes either, because the two platforms hand over different things. macOS
    needs the `.app` --- Launch Services has nothing else to accept, and WKWebView
    needs the bundle identity or the page never runs. Windows has no bundle:
    WebView2 needs no identity, so a `target/release/tpdf.exe` built with
    `--features tauri/custom-protocol` is the whole story.
    """
    if target.suffix == ".app":
        with (target / "Contents/Info.plist").open("rb") as source:
            name = plistlib.load(source)["CFBundleExecutable"]
        return target / "Contents/MacOS" / name
    return target


def write_session(path: Path, pdf: str) -> None:
    """Plants a remembered document, so precedence has something to lose to."""
    path.write_text(
        json.dumps({"places": [{"path": pdf, "page": 3, "zoom": 1.0, "fitting": False}]})
    )


def skip(phase: str, reason: str) -> bool:
    """Records a phase that cannot run here, in the same shape as one that did.

    Returns `True`: a phase with no route on this platform is not a failure. But
    it is printed, with its name and its reason --- `AGENTS.md` records that a
    check which silently stops existing on some inputs cannot be told apart from
    one that ran, and the name is what a reader diffs across platforms.
    """
    print(f"--- {phase} ---")
    print(f"[SKIP] {reason}")
    return True


def run_direct(binary: Path, mode: str, session: Path, args: list[str], timeout: float):
    """Launches the executable itself, so stdout is ours.

    The launch and the transcript reader are `harness_launch.py`'s; what is left
    here is the environment one phase needs.
    """
    env = dict(os.environ, TPDF_OPENCHECK=mode, TPDF_SESSION_FILE=str(session))
    done = run_app([str(binary), *args], env=env, timeout=timeout)
    return done.code, done.out


def run_via_open(bundle: Path, mode: str, session: Path, pdf: str, timeout: float, scratch: Path):
    """Launches through Launch Services, which is what a double-click does."""
    captured = scratch / "open-stdout.txt"
    captured.write_text("")
    env = dict(os.environ, TPDF_OPENCHECK=mode, TPDF_SESSION_FILE=str(session))
    done = run_app(
        ["open", "-a", str(bundle), "--stdout", str(captured), "--wait-apps", pdf],
        env=env,
        timeout=timeout,
    )
    # A run that never answered is reported as it stands. The captured file is
    # not read for one: `open` may have left it empty or half written, and the
    # exit code computed from it below would then say "the app concluded
    # nothing" where the truth is "the app never finished". `timed_out` is
    # carried on the result rather than read back out of the transcript, because
    # a timeout and a refusal are both exit 1 with no summary line.
    if done.timed_out:
        return done.code, done.out
    # `open` reports whether it could *launch*, never what the app concluded, so
    # the app's own exit code is unavailable here. The transcript is the verdict,
    # and `report` fails a run that produced none.
    text = captured.read_text()
    code = 0 if SUMMARY.search(text) and "[FAIL]" not in text else 1
    return code, text + done.out


"""How many launches the race phase gets.

Each launch is one cold attempt at the interleaving, and a cold attempt is the
only kind worth having: repeating the round *inside* a launch was measured and
is worse than useless, because every round after the first runs against warmed
workers and an already-open document and lands in the same order every time.

A single cold attempt reports a removed queue about two runs in three, so four
of them miss it roughly once in eighty. That is a smoke check and this file
should not pretend otherwise -- the property itself is pinned deterministically
by `src/lib/serial.test.ts`, which runs in the gates. What only this can say is
that the application still routes its opens through that queue.
"""
RACE_LAUNCHES = 4


def race_phase(binary: Path, pdf: str, other: str, room: Path, timeout: float) -> bool:
    """Two overlapping opens, from a cold start, several times over.

    No document handed over and no session, so each launch starts on the empty
    state the phase's own control asserts. Both opens are issued from inside the
    app: what is being tested is the serialisation of two calls that overlap,
    which nothing out here can arrange, since Launch Services delivers one
    document at a time.
    """
    ok = True
    for launch in range(1, RACE_LAUNCHES + 1):
        session = room / f"race-{launch}.json"
        code, out = run_direct(binary, f"race:{pdf}|{other}", session, [], timeout)
        ok &= report(out, code, f"two overlapping opens, launch {launch}/{RACE_LAUNCHES}")
    return ok


def main() -> int:
    # Before anything prints: a redirected run is block-buffered otherwise,
    # and then a partial transcript is an empty file. See `live_output`.
    stream_results()
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle")
    parser.add_argument("pdf")
    parser.add_argument("--other", default=None, help="a second document, for precedence")
    parser.add_argument(
        "--labels", default=None, help="a document with page labels, for the page counter"
    )
    parser.add_argument("--timeout", type=float, default=180.0)
    args = parser.parse_args()

    if not require_visible_session():
        return 1

    bundle = Path(args.bundle).resolve()
    try:
        binary = executable(bundle)
    except (OSError, KeyError, plistlib.InvalidFileException) as error:
        print(f"[FAIL] cannot read the executable name from {bundle}: {error}")
        return 1
    # The executable inside a bundle, as `window_checks.py` passes it: the
    # bundle is three folders up, and the executable is the one given, whose
    # name need not be the bundle's (`tpdf Checks.app` holds `tpdf`).
    if bundle.parent.name == "MacOS" and bundle.parents[2].suffix == ".app":
        binary, bundle = bundle, bundle.parents[2]
    # See `stray`. This harness is the one that *depends* on the single-instance
    # forwarding for its handover phase, which makes it the one a leftover instance
    # misleads most: the handover would appear to work while going to the wrong
    # process entirely.
    clear_strays(binary)
    if not binary.exists():
        hint = "pass the .app, not the binary" if USES_LAUNCH_SERVICES else "pass the .exe"
        print(f"[FAIL] no executable at {binary} -- {hint}")
        return 1
    if USES_LAUNCH_SERVICES and bundle.suffix != ".app":
        print(f"[FAIL] {bundle} is not a .app -- two phases go through Launch Services")
        return 1

    pdf = str(Path(args.pdf).resolve())
    other = str(Path(args.other).resolve()) if args.other else pdf

    # `ignore_cleanup_errors` because the handover phase redirects the app's stdout to a
    # file in here, and the app's render workers **inherit that handle** --- so on Windows
    # the file can still be locked for a moment after every check has passed, and
    # `PermissionError: [WinError 32]` would fail a run whose phases were all green.
    #
    # Worth noting which way that traded, because it is the same inheritance in both
    # directions: with a *pipe* the consequence was a silent timeout with no transcript
    # before any result; with a *file* it is a loud unlink error after every result. The
    # second is strictly the better failure, and this line downgrades it to nothing.
    with tempfile.TemporaryDirectory(
        prefix="tpdf-open-check-", ignore_cleanup_errors=True
    ) as scratch:
        room = Path(scratch)
        ok = True

        # Each phase gets its own session file. Shared ones get written by the
        # phase before -- a control contaminated that way is already recorded in
        # AGENTS.md, from the session check.
        code, out = run_direct(binary, f"opened:{pdf}", room / "argv.json", [pdf], args.timeout)
        ok &= report(out, code, "argv")

        code, out = run_direct(
            binary, f"opened:{pdf}{PLACED}", room / "placed.json", [pdf, *PLACE], args.timeout
        )
        ok &= report(out, code, PLACED_ARGV)

        forward_pdf = str(SYNCTEX / "main.pdf")
        code, out = run_direct(
            binary,
            f"opened:{forward_pdf}|2|width|marked",
            room / "forward.json",
            [forward_pdf, "--forward-search", f"{SYNCTEX / 'main.tex'}:8"],
            args.timeout,
        )
        ok &= report(out, code, FORWARD_ARGV)

        if USES_LAUNCH_SERVICES:
            code, out = run_via_open(
                bundle, f"opened:{pdf}", room / "click.json", pdf, args.timeout, room
            )
            ok &= report(out, code, COLD_CLICK)
        else:
            ok &= skip(
                COLD_CLICK,
                "no such route here --- an Explorer or file-manager double-click hands the path over in argv, "
                "which the phase above already covers, so there is no second mechanism to test",
            )

        if other != pdf:
            remembered = room / "beats.json"
            write_session(remembered, other)
            code, out = run_direct(binary, f"opened:{pdf}", remembered, [pdf], args.timeout)
            ok &= report(out, code, "a handed-over document beats the remembered one")

            control = room / "control.json"
            write_session(control, other)
            code, out = run_direct(binary, f"opened:{other}", control, [], args.timeout)
            ok &= report(out, code, "control: with nothing handed over, the remembered one opens")
            ok &= race_phase(binary, pdf, other, room, args.timeout)
        else:
            print("--- precedence ---")
            print("[SKIP] needs --other, a second document to remember")
            print("--- overlapping opens ---")
            print("[SKIP] needs --other, a second document to race against")

        ok &= running_phase(binary, bundle, pdf, room, args.timeout)
        ok &= running_phase(binary, bundle, pdf, room, args.timeout, place=True)

        if args.labels:
            labels = str(Path(args.labels).resolve())
            code, out = run_direct(
                binary, f"printed:{labels}", room / "printed.json", [labels], args.timeout
            )
            ok &= report(out, code, "printed page numbers beside the positions")
        else:
            print("--- printed page numbers beside the positions ---")
            print("[SKIP] needs --labels, a document that states its page numbers")

    print()
    print("[OK] file associations verified" if ok else "[FAIL] file associations are not verified")
    return 0 if ok else 1


RUNNING_CONTROL = "nothing is open before one is handed over"
"""The control `src/lib/opencheck.ts` prints in `arrives` mode before it waits."""


def wait_for_control(log: Path, app: subprocess.Popen, timeout: float) -> None:
    """Waits until the app has printed [`RUNNING_CONTROL`], has exited, or `timeout` passes.

    Returns either way: a control that never printed is reported by the phase
    itself, as a missing summary or as the control's own failure.
    """
    until = time.monotonic() + timeout
    while time.monotonic() < until and app.poll() is None:
        if RUNNING_CONTROL in log.read_text(encoding="utf-8", errors="replace"):
            return
        time.sleep(0.2)


def running_phase(
    binary: Path, bundle: Path, pdf: str, room: Path, timeout: float, place: bool = False
) -> bool:
    """Hands a document to an app that is already up.

    This phase requires a live event to wake the listener and drain the queue.
    It catches a mismatch between the native and frontend event names. Started with no document so the check's own control
    -- nothing open before one is handed over -- can hold.

    With `place`, the second launch carries [`PLACE`] and is the executable on
    every platform: on macOS that is `secondlaunch.rs`'s route, which `open -a`
    does not take. The second process must also end, and with 0.
    """
    phase = PLACED_RUNNING if place else RUNNING_HANDOVER
    if not HANDS_OVER_TO_RUNNING:
        return skip(
            phase,
            "this platform has no route for delivering a document to an app already "
            "running, so a second launch is a second process with its own window and its "
            "own worker pool, so the first window never gets the live notification. macOS "
            "routes an Apple Event to `RunEvent::Opened`; Windows forwards argv through "
            "`tauri-plugin-single-instance`. A third platform needs one of the two before "
            "this phase can mean anything",
        )

    expect = f"arrives:{pdf}{PLACED if place else ''}"
    env = dict(os.environ, TPDF_OPENCHECK=expect, TPDF_SESSION_FILE=str(room / f"run-{place}.json"))
    # **A file, not a pipe, and this is the one phase where that matters.** tpdf's
    # render workers are re-execs of the same binary and **inherit the app's stdout**,
    # so a pipe reaches EOF only once every worker has also gone. `communicate()` waits
    # for EOF as well as for exit, so a worker that outlives the app by a moment turns
    # this phase into a timeout that prints *nothing at all* --- observed, and it reads
    # exactly like the app hanging. `docs/TRAPS.md` records the pipe-versus-process
    # distinction from the Rust side; this is the same hazard from the harness side.
    #
    # A file has no EOF to wait for: the process is waited on, then the file is read.
    log = room / f"running-{place}.log"
    second_ended: str | None = None
    second_failed: str | None = None
    handle = log.open("w", encoding="utf-8", errors="replace")
    app = subprocess.Popen([str(binary)], env=env, stdout=handle, stderr=subprocess.STDOUT)
    try:
        # Until the app has printed its control, so the document genuinely
        # arrives at a running app rather than racing the boot. This was a
        # fixed six seconds, and on Linux under Xvfb, where WebKitGTK renders
        # in software, the boot plus the check's quiet window took longer: the
        # handover landed first and the control read "already showing" the
        # very document being handed over (2026-10-14).
        wait_for_control(log, app, timeout)
        # The second launch, spelled the way each platform spells it. `open -a` asks
        # Launch Services to route to the running app; on Windows the plain
        # executable *is* the route --- the single-instance plugin makes the second
        # process forward its argv and exit, so what looks like a fresh launch is the
        # handover. Running the second process without waiting for it is deliberate:
        # on Windows it terminates on its own, and blocking on it would be waiting for
        # the process whose job is to disappear.
        if sys.platform == "darwin" and not place:
            subprocess.run(
                ["open", "-a", str(bundle), pdf], capture_output=True, timeout=30, check=False
            )
        else:
            second = subprocess.Popen(
                [str(binary), pdf, *(PLACE if place else [])],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            started = time.monotonic()
            try:
                code = second.wait(timeout=SECOND_EXIT_S if place else 30)
                second_ended = f"ended with {code} after {time.monotonic() - started:.1f} s"
                if code != 0:
                    second_failed = f"the second launch {second_ended}"
            except subprocess.TimeoutExpired:
                second.kill()
                second_failed = (
                    f"the second launch was still running after "
                    f"{SECOND_EXIT_S if place else 30} s, so it opened a window of its own"
                )
        code = app.wait(timeout=timeout)
        handle.close()
        out = log.read_text(encoding="utf-8", errors="replace")
    except subprocess.TimeoutExpired:
        app.kill()
        handle.close()
        # The partial transcript, not just the word "timeout". A run that stopped
        # partway names the last thing it completed, and discarding that is the failure
        # `docs/TRAPS.md` records under a timeout throwing away its evidence --- it is
        # also what made this phase's own flake take three runs to understand, since
        # `no summary line` was all it ever said. Writing to a file rather than a pipe is
        # what makes the partial output available here at all.
        out = log.read_text(encoding="utf-8", errors="replace")
        out += f"[FAIL] run timed out after {timeout:.0f} s\n"
        code = 1
    if place and second_ended is not None and second_failed is None:
        out += f"the second launch {second_ended}\n"
    # Only the place's phase holds the second launch to ending: the plain
    # phase's second launch is `open -a` on macOS, which has nothing to wait for.
    return report(out, code, phase, extra=lambda _out: second_failed if place else None)


if __name__ == "__main__":
    sys.exit(main())
