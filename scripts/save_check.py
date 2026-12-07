#!/usr/bin/env python3
"""Drives an edit and a Save through the real menu, and reads the file back.

It also drives a Print, once, after a second writer has changed the file --- see
phase 7, which is about a refusal rather than about printing.

WHY THIS EXISTS
===============

Nothing else here writes a file. `viewer_check.py` names `file.save` in its
`undriven` table with the reason -- driving it would write over the corpus fixture
the rest of the run is reading -- `save.rs`'s unit tests build their plans
directly, and `edits.test.ts` asserts the shape of the `invoke` call. So the one
thing no check covered was the whole path: a reader edits a document, chooses
Save, and the bytes on disk change.

That gap is why a doubt about saving could not be settled. The 26.8.6 release
commit records saving as "reported broken from the running application" and
neither reproduced nor fixed --- and when that line was put to its author on
2026-08-21 the answer was that he had never said saving broke. Which is the
point: a repository with no check over this path cannot answer the question in
either direction, so an unattributed line in a commit message stood as the only
evidence and could not be tested against anything.

**The menu is the instrument.** macOS exposes the whole menu bar through
accessibility, so an edit and a Save can be driven exactly as a reader drives
them -- `Page > Rotate page clockwise`, `File > Save` -- with no synthetic key
events, which `docs/TRAPS.md` records as never reaching the web view anyway. What
the run then reads is not the application's opinion of what it did: it is the
file, by digest, and `qpdf --check` over the result.

WHAT IT CHECKS
==============

1. A document with no edits offers no Save. The control, and it runs first: if
   Save were always enabled every phase below would pass without meaning it.
2. A page rotation enables Save, and choosing it changes the bytes on disk.
3. The saved file is structurally sound, read by `qpdf`, which shares no code
   with anything in this repository.
4. Save greys again afterwards, so the document that comes back from the reopen
   is a clean one rather than a dirty one nobody rewrote.
5. A highlight over the page's own text is a second, different kind of edit, and
   it saves too --- it adds an annotation where a rotation changes an attribute.
6. Nothing is left beside the file. Staging writes a sibling and renames it, so a
   leftover is a failed commit that reported success.
7. A print of a file that changed underneath is refused before any panel opens.
   The one refusal this harness can reach, because the condition for it -- a
   second writer -- is one line of Python and the rest need a document it cannot
   make.

WHAT IT DOES NOT CHECK
======================

Save a copy and Extract pages, both of which open a panel this cannot answer, and
every refusal `save.rs` states except the one phase 7 provokes --- an encrypted
document, a missing fingerprint, a job that will not read back. Those have tests
that reach them directly; what this adds is the join.

**And it does not read the prompt phase 7 produces.** A refusal that names Save a
copy has to arrive with Save a copy beside it, and those buttons are in the web
view. This harness's whole instrument is the menu bar, the process's own windows
and the file on disk --- System Events reads all three and reaches none of the
document's own chrome, which is also why `docs/TRAPS.md` records that a synthetic
click never gets there. So phase 7 asserts the half that is observable from
outside the process: the job was refused rather than handed to a printer. The
blind direction is stated rather than papered over --- a print broken some other
way opens no panel either, and the control that would separate them means opening
the panel, which `NSPrintOperation.runOperation` makes application-modal and
nothing here can dismiss.

**It needs an unlocked screen and it says so rather than passing.** A locked
session suspends the web view, so the document never opens and every menu item
stays greyed --- which reads exactly like an application that ignores its own
menu. That misreading cost this file's author twenty minutes on the day it was
written, and it is the reason the lock is checked before anything else.

Usage:
    scripts/save_check.py
    scripts/save_check.py <path-to.app> [fixture.pdf]
"""

from __future__ import annotations

import atexit
import hashlib
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from mac_check_app import MacCheckApp

APP: MacCheckApp

ROOT = Path(__file__).resolve().parent.parent
BUNDLE = ROOT / "src-tauri/target/release/bundle/macos/tpdf.app"
FIXTURE = ROOT / "testdata/outline-simple.pdf"

# By name, quoted for AppleScript, and not by position: these were 3, 4 and 5
# until 2026-10-04, when an Arrange menu went in before Page and this check
# clicked "Rotate page clockwise" in a menu that does not have it.
FILE_MENU = '"File"'
EDIT_MENU = '"Edit"'
PAGE_MENU = '"Page"'


def osa(script: str, timeout: float = 120) -> str:
    done = subprocess.run(
        ["osascript", "-e", script],
        capture_output=True,
        text=True,
        # `text=True` alone decodes with the locale codec, and what comes back
        # here is interface text: a window title, which is the document's file
        # name. A name with a character the locale codec cannot map kills the
        # reader thread with UnicodeDecodeError and `.stdout` arrives as None,
        # so the check reports a traceback rather than a verdict.
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
        check=False,
    )
    if done.returncode != 0:
        raise RuntimeError(done.stderr.strip())
    return done.stdout.strip()


def screen_is_locked() -> bool:
    # Same reason as `osa` above: decoded explicitly, never by the locale codec.
    out = subprocess.run(
        ["ioreg", "-n", "Root", "-d1"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    return "CGSSessionScreenIsLocked" in out.stdout and "Yes" in "".join(
        line for line in out.stdout.splitlines() if "CGSSessionScreenIsLocked" in line
    )


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def enabled(menu: str, item: str) -> bool:
    try:
        answer = osa(
            f'tell application "System Events" to tell {APP.process} to return enabled of '
            f'menu item "{item}" of menu 1 of menu bar item {menu} of menu bar 1'
        )
    except RuntimeError as why:
        raise MenuGone(f'"{item}" in menu {menu}: {why}') from why
    # Only "true" is true. An answer this does not recognise is not a quiet
    # `false` -- that would read as a correctly withheld command and pass the
    # control below for the wrong reason.
    if answer not in ("true", "false"):
        raise MenuGone(f'"{item}" in menu {menu} answered {answer!r}, not true or false')
    return answer == "true"


def window_count(timeout: float = 20) -> int:
    """How many windows the process is showing, panels included.

    The cheapest thing that distinguishes a print that was refused from one that
    reached the platform: a refusal leaves the document window alone, and
    `NSPrintOperation` adds a window of its own. Deliberately a count rather than
    a walk of the window's contents --- `entire contents` of a window holding a
    web view enumerates the page's own text, which is minutes on a text-heavy
    document and is how a check of this shape turns into a hang.

    Its own timeout, well under `osa`'s default, because the state this is asked
    about is the one where the answer may not come: a modal panel is what phase 7
    is looking for, and waiting two minutes to be told so is the same outcome as
    not asking.
    """
    return int(
        osa(
            f'tell application "System Events" to tell {APP.process} to return count of windows',
            timeout=timeout,
        )
    )


def kill_app() -> None:
    """Ends tpdf without an Apple Event, for the one case that cannot answer one.

    A print panel is application-modal, so `tell application "tpdf" to quit`
    joins the queue behind a dialog nobody is going to dismiss --- and the caller
    quits in a `finally`, which would make one failed assertion the end of the
    run rather than a line in it. Only phase 7's failure path reaches this: every
    other outcome leaves an application that answers.
    """
    APP.kill()


class MenuGone(Exception):
    """A menu item this check drives is not in the bar under that name.

    Its own exception because it is a different finding from anything the save
    path can produce: the check is aimed at a menu that has been renamed or
    rearranged, and reporting that as a failed save would send the next reader
    into `save.rs` for a defect that is in this file. `menu_check.py` is the
    instrument for the bar itself; this one only has to say which item it
    reached for.
    """


def click(menu: str, item: str, settle: float = 3.0) -> None:
    APP.activate()
    time.sleep(0.5)
    try:
        osa(
            f'tell application "System Events" to tell {APP.process} to click '
            f'menu item "{item}" of menu 1 of menu bar item {menu} of menu bar 1'
        )
    except RuntimeError as why:
        raise MenuGone(f'"{item}" in menu {menu}: {why}') from why
    time.sleep(settle)


def wait_for_document(seconds: int = 30) -> bool:
    """Print is guarded on there being a document, and nothing else."""
    for _ in range(seconds):
        time.sleep(1)
        try:
            if enabled(FILE_MENU, "Print"):
                return True
        except RuntimeError:
            continue
    return False


def qpdf_ok(path: Path) -> tuple[bool, str]:
    if shutil.which("qpdf") is None:
        return True, "[SKIP] qpdf is not installed, so the saved file was not read back"
    done = subprocess.run(
        ["qpdf", "--check", str(path)],
        capture_output=True,
        text=True,
        # qpdf quotes the document's own strings back in its report, so this is
        # document text like every other transcript here.
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    # A warning is exit 3 and is not a failure: the fixtures are generated and
    # several carry structures qpdf comments on. Exit 2 is a file it cannot read.
    if done.returncode in (0, 3):
        return True, f"[OK]   qpdf reads the saved file back (exit {done.returncode})"
    return False, f"[FAIL] qpdf cannot read the saved file: {done.stdout.strip()[:400]}"


def main() -> int:
    args = sys.argv[1:]
    app = Path(args[0]) if args else BUNDLE
    fixture = Path(args[1]) if len(args) > 1 else FIXTURE
    if not app.exists():
        print(f"[FAIL] no bundle at {app} --- npm run tauri build -- --bundles app")
        return 2
    if not fixture.exists():
        print(f"[FAIL] no fixture at {fixture} --- see BUILD.md on generating them")
        return 2
    if screen_is_locked():
        print("[FAIL] the screen is locked, so the web view is suspended and no")
        print("[FAIL] document will open. This cannot be answered from a script;")
        print("[FAIL] unlock the screen and run it again.")
        return 2

    problems = 0
    # `mkdtemp` hands back a directory and forgets it. This one holds a copy of
    # the fixture that every phase below writes to, so a run that ends anywhere
    # after this line --- and six of them return before the end --- used to leave
    # a PDF in the system temp directory for good. `TemporaryDirectory` owns it
    # instead, and `ignore_cleanup_errors` is there for the same reason
    # `open_check.py` passes it: on Windows the child can still hold the file
    # open a moment after it exits, and a `PermissionError` while tidying up
    # must not fail a run whose phases were all green.
    #
    # Registered with `atexit` rather than wrapped in a `with`, because the body
    # it would have to wrap returns from six places and one of them is inside a
    # `finally` that quits the application.
    scratch = tempfile.TemporaryDirectory(prefix="tpdf-save-check-", ignore_cleanup_errors=True)
    atexit.register(scratch.cleanup)
    work = Path(scratch.name)
    target = work / fixture.name
    shutil.copy2(fixture, target)
    before = digest(target)

    global APP
    APP = MacCheckApp(app)
    APP.start(target)
    if not wait_for_document():
        print("[FAIL] no document was open 30s after launch (Print never enabled)")
        return 2
    print(f"[OK]   the document opened from {target}")

    try:
        # 1. The control. Save must be withheld before anything is edited, or
        #    every assertion below is satisfied by a menu that is always live.
        if enabled(FILE_MENU, "Save"):
            print("[FAIL] Save is offered on a document with no edits")
            problems += 1
        else:
            print("[OK]   Save is withheld on a document with no edits")

        # 2. A page rotation, which changes an attribute rather than adding an
        #    object -- the cheapest edit there is, and it needs no selection.
        click(PAGE_MENU, "Rotate page clockwise")
        if not enabled(FILE_MENU, "Save"):
            print("[FAIL] Save is still withheld after a page rotation")
            return 2
        print("[OK]   a page rotation offers Save")

        click(FILE_MENU, "Save", settle=5.0)
        after_rotate = digest(target)
        if after_rotate == before:
            print("[FAIL] the file on disk is byte-identical after Save")
            problems += 1
        else:
            print(f"[OK]   Save changed the file ({len(target.read_bytes())} bytes)")

        ok, said = qpdf_ok(target)
        print(said)
        if not ok:
            problems += 1

        # 4. And the reopen the save performs must produce a clean document.
        if enabled(FILE_MENU, "Save"):
            print("[FAIL] Save is still offered after saving, so the reopened document is dirty")
            problems += 1
        else:
            print("[OK]   Save is withheld again after the save")

        # 5. A second kind of edit, over the page's own text. This one adds an
        #    annotation, so the file grows -- a different path through `save.rs`
        #    than an attribute change.
        click(EDIT_MENU, "Select all on page", settle=2.0)
        if not enabled(EDIT_MENU, "Highlight selection"):
            print(
                "[SKIP] this document has no selectable text, so the annotation half was not driven"
            )
        else:
            click(EDIT_MENU, "Highlight selection")
            if not enabled(FILE_MENU, "Save"):
                print("[FAIL] Save is withheld after a highlight")
                problems += 1
            else:
                click(FILE_MENU, "Save", settle=5.0)
                after_mark = digest(target)
                if after_mark == after_rotate:
                    print("[FAIL] the file is unchanged after highlighting and saving")
                    problems += 1
                else:
                    print(f"[OK]   a highlight saved too ({len(target.read_bytes())} bytes)")
                ok, said = qpdf_ok(target)
                print(said)
                if not ok:
                    problems += 1

        # 6. Staging writes a sibling and renames it. Anything else left in the
        #    directory is a commit that did not happen and did not say so.
        strays = [p.name for p in work.iterdir() if p != target]
        if strays:
            print(f"[FAIL] the save left {strays} beside the document")
            problems += 1
        else:
            print("[OK]   nothing was left beside the document")

        # 7. A second writer changes the file under the open document, and the
        #    print built from it is refused before anything reaches a printer.
        #    `save::print_bytes` states that refusal and the window turns it into
        #    a message carrying Save a copy and Reload -- those buttons are in
        #    the web view and are not read here, for the reason the docstring
        #    gives. What is read is whether a panel appeared.
        #
        #    Last, and that is not ordering for its own sake: this is the only
        #    phase that can leave a modal panel on screen, so everything above
        #    has already reported by the time it runs, and its failure path ends
        #    the process rather than the run.
        #
        #    The rotation is the precondition rather than decoration. A print of
        #    an unedited document goes through `print::route`'s passthrough,
        #    which `print_ready` guards; an edited one goes through the writer a
        #    save uses. Both refuse a changed file, and driving the second is
        #    what makes this the same path phases 2 to 5 exercise.
        click(PAGE_MENU, "Rotate page clockwise")
        if not enabled(FILE_MENU, "Save"):
            print("[FAIL] Save is withheld after the rotation phase 7 edits with, so")
            print("[FAIL] nothing was proved about printing a file that changed")
            problems += 1
        elif not enabled(FILE_MENU, "Print"):
            print("[FAIL] Print is withheld on an open document, so nothing was printed")
            problems += 1
        else:
            target.write_bytes(target.read_bytes() + b"\n% a second writer\n")
            try:
                windows = window_count()
                click(FILE_MENU, "Print", settle=5.0)
                opened = window_count()
            except (RuntimeError, subprocess.TimeoutExpired) as why:
                # Not counted as an inconclusive read. A window list that stops
                # answering is what an application-modal panel looks like from
                # here, and a panel is exactly the outcome this phase forbids.
                print(f"[FAIL] the window list stopped answering after Print ({why});")
                print("[FAIL] a modal print panel is what that looks like, so the job")
                print("[FAIL] was not refused")
                problems += 1
                kill_app()
            else:
                if opened > windows:
                    print(f"[FAIL] Print opened {opened - windows} window(s) although the file")
                    print("[FAIL] had changed on disk -- the job reached a panel instead of")
                    print("[FAIL] the refusal that keeps the reader's edits off the paper")
                    problems += 1
                    kill_app()
                else:
                    print("[OK]   a print of a file that changed underneath opened no panel")
    except MenuGone as why:
        # Deliberately not counted as a save problem. The check could not ask
        # its question, which is a third outcome and has to read as one.
        print(f"[FAIL] this check drives a menu item that is not there: {why}")
        print(
            "[FAIL] nothing was proved about saving -- fix the item name here "
            "or run menu_check.py to see what the bar holds now"
        )
        return 2
    finally:
        APP.quit()

    if problems:
        print(f"[FAIL] {problems} problem(s) writing or printing the open document")
        return 2
    print("[OK] the document saved over itself from the menu, twice, and reads back;")
    print("[OK] a print of it after a second writer was refused before any panel")
    return 0


if __name__ == "__main__":
    sys.exit(main())
