#!/usr/bin/env python3
"""Runs the release window checks against one checks build, and says which failed.

Usage:
    scripts/window_checks.py <checks-binary> [--only TEXT]... [--list]

WHY THIS EXISTS. The window checks drive a real window, so `gates.py` cannot
run them: on a machine with no unlocked screen they hang. That left them to be
run one at a time by whoever remembered, and on 2026-10-09 two of them had been
red for days without anyone reading them: the viewer check's command lists had
fallen behind the registry, and the mark check aimed its drag in the wrong
coordinates. One command that runs the release set is what a release step can name.

WHAT IT RUNS. The list below, each as its own process, one after the other:
they all want the screen. A check that exits non-zero, cannot start, or names
a fixture that is not there is a failure. A fixture that is missing is never a
skip, because a run that skipped everything would read as a run that passed.

`--only` keeps the checks whose name contains the text, for the loop while one
of them is being worked on. A value that matches nothing is refused.

A CHECK THAT WAS BLOCKED is counted apart. `mark_check.py` exits 3
(`desktop_quiet.BLOCKED`) with a `[BLOCKED]` line when its window could not keep
the focus, which on a machine somebody is using is that person and not tpdf.
Such a check neither passed nor failed, so the total names it on a line of its
own and the run exits 3 when nothing failed and something was blocked. A
failure still decides the exit: 1.

NOT A GATE. It needs an unlocked, unoccluded screen and several minutes, and
it takes the keyboard focus while it runs. `BUILD.md`, *Cutting a release*,
says when it is run. The binary is a checks build (`BUILD.md`, top).
"""

from __future__ import annotations

import argparse
import subprocess
import sys
import time
from pathlib import Path

from desktop_quiet import BLOCKED
from live_output import stream_results

ROOT = Path(__file__).resolve().parent.parent
TEXT = "testdata/text-heavy.pdf"
# Signed with a certificate its signer issued to themselves, which no computer
# trusts: what the viewer check's validation-data phase is refused for.
SIGNED = "testdata/incr-signed.pdf"

# Name, script, fixture, further arguments. A name is what `--only` matches and
# what the summary prints; the fixture is checked for before the script starts.
CHECKS: list[tuple[str, str, str, list[str]]] = [
    ("viewer", "viewer_check.py", TEXT, ["--signed", SIGNED, "--raise-if-hidden"]),
    ("marks on links", "mark_check.py", "testdata/links.pdf", []),
    ("marks on text", "mark_check.py", TEXT, []),
    # One embedded file: *Save an attachment* saves it with no question.
    ("marks on an attachment", "mark_check.py", "testdata/hostile-attachment.pdf", []),
    ("tabs", "tabs_check.py", TEXT, ["--phase", "tabs"]),
    ("closing tabs", "tabs_check.py", "testdata/links.pdf", ["--phase", "closing"]),
    ("tab positions", "tabs_check.py", TEXT, ["--phase", "tabs-position"]),
    ("sides", "tabs_check.py", TEXT, ["--phase", "sides"]),
    ("views", "tabs_check.py", TEXT, ["--phase", "views"]),
    (
        "answers",
        "tabs_check.py",
        "testdata/outline-simple.pdf",
        ["--phase", "answers", "--other", "testdata/comments.pdf"],
    ),
    ("form beside", "tabs_check.py", "testdata/form-beside.pdf", ["--phase", "form-beside"]),
    (
        "import",
        "tabs_check.py",
        "testdata/text-base14.pdf",
        ["--phase", "import", "--other", "testdata/links.pdf"],
    ),
    ("fit", "tabs_check.py", "testdata/comments.pdf", ["--phase", "fit"]),
    # A change on disk waits for the message on screen, then is asked about.
    ("disk change", "tabs_check.py", TEXT, ["--phase", "disk-change"]),
    (
        "compare",
        "tabs_check.py",
        "testdata/text-base14.pdf",
        ["--phase", "compare", "--other", "testdata/links.pdf"],
    ),
    # Page numbers, a watermark and Greek page numbers, read back from disk.
    ("add text", "tabs_check.py", "testdata/links.pdf", ["--phase", "add-text"]),
    # Recognition to a copy from the palette, and of one page from the find
    # bar's button, which 26.10.26 shipped disabled while no check clicked it.
    ("recognise", "tabs_check.py", "testdata/text-base14.pdf", ["--phase", "recognise"]),
    ("session", "session_check.py", TEXT, []),
    # Every route a document arrives by, and `--page` with `--zoom` on two of them.
    # And the page counter's printed numbers, on the fixture that states them.
    (
        "open",
        "open_check.py",
        TEXT,
        ["--other", "testdata/outline-simple.pdf", "--labels", "testdata/outline-labels.pdf"],
    ),
]


# Every dispatcher phase outside the release run needs a reason and an input.
# Keep these explicit: a blanket textedit-* exemption would hide a new phase.
SEPARATE = {
    "sign": "Interactive certificate and network access, text-base14.pdf plus --identity",
    "screen": "Takes over the desktop, run on an idle display with text-heavy.pdf",
    "screenshots": "Publication images, demo and signed inputs from screenshots.py",
    "signed-save-accept": "Consent and byte comparison, signed_save_check.py with a signed PDF",
    "signed-save-cancel": "Consent and byte comparison, signed_save_check.py with a signed PDF",
    "tabs-rotation": "Custom three-page PDF with a wide middle page",
    "thumbnail-menu": "Custom PDF with four distinct text pages",
    "forms": "PDFium compatibility probe, generated TPDF_FORM_FIXTURE",
    "forms-mixed": "Choice-field probe, generated mixed choice form",
    "signatures": "Visual signature probe, generated signature-source-0.pdf",
    "protect": "PDFium password round trip on text-base14.pdf",
    "pictures": "PDFium picture import probe with generated images and text-base14.pdf",
    "compress": "PDFium compression probe with a scan rendered from text-base14.pdf",
    "fields": "PDFium field placement probe on text-base14.pdf",
    "fields-turned": "PDFium rotated field probe on rotated-90.pdf",
    "redact-pages": "Four destructive redaction cases on generated redact-pages.pdf copies",
    "textedit": "Text round trip on the generated textedit-embedded.pdf or a producer sample",
    "textedit-grow": "Growth probe with the spare line width of textedit-embedded.pdf",
    "find-replace": "Find bar replacement probe on generated textedit-push.pdf",
    "textedit-push": "Line movement probe on generated textedit-push.pdf",
    "textedit-dash": "Generated symbolic font with a mapped en dash",
    "textedit-cff-unicode": "Generated CFF unicode-mapped.pdf",
    "textedit-cff-ligatures": "Generated CFF ligatures.pdf",
    "textedit-passport": "Public passport guide, vertical label on page 16",
    "textedit-agenda": "Public agenda, first page header",
    "textedit-agenda-page2": "Public agenda, second page heading",
    "textedit-factsheet": "Public consumer factsheet, page two table cell",
    "textedit-factsheet-body": "Public consumer factsheet, page two body heading",
    "textedit-w3c": "Public W3C dummy PDF",
    "textedit-latin1": "Generated Latin-1 producer sample",
    "textedit-cid-latin1": "Browser-exported CID Latin-1 sample",
    "textedit-overhang": "CID Latin-1 sample with an overhanging glyph",
    "textedit-multipage": "Two-page producer sample with independently editable pages",
    "textedit-wrapped": "Wrapped producer sample with a trailing source space",
    "textedit-wide-spacing": "Generated sample with a wide gap between columns",
    "textedit-list-child": "Browser-exported nested list sample",
    "textedit-w9": "Public W-9 form, first page",
    "textedit-centred": "Healdsburg slides, centred title on page three",
}


#: What one check came to: passed, failed, or blocked by a desktop in use.
PASSED, FAILED, REFUSED = "passed", "failed", "blocked"


def outcome(code: int) -> str:
    """The outcome of a check that exited with this code."""
    return PASSED if code == 0 else REFUSED if code == BLOCKED else FAILED


def summary(results: list[tuple[str, str, str]], left_out: int) -> tuple[list[str], int]:
    """The summary's lines and the run's exit code, from (name, outcome, detail).

    A blocked check is neither of the other two: it is listed apart and counted
    apart, so `16 of 19 passed` with three blocked does not read as three failures,
    and a run with one failure and one blocked check still says it failed.
    """
    mark = {PASSED: "[OK]     ", FAILED: "[FAIL]   ", REFUSED: "[BLOCKED]"}
    lines = ["=== summary"]
    lines += [f"{mark[kind]} {name:<16} {detail}" for name, kind, detail in results]
    if left_out:
        lines.append(
            f"[NOTE] {left_out} check(s) left out by --only; this is not the release's run"
        )
    lines.append("")
    failed = [name for name, kind, _ in results if kind == FAILED]
    blocked = [name for name, kind, _ in results if kind == REFUSED]
    passed = len(results) - len(failed) - len(blocked)
    if blocked:
        lines.append(
            f"[BLOCKED] {len(blocked)} of {len(results)} window checks were blocked by a "
            f"desktop in use, and neither passed nor failed: {', '.join(blocked)}"
        )
    if failed:
        lines.append(
            f"[FAIL] {len(failed)} of {len(results)} window checks failed: {', '.join(failed)}"
        )
        return lines, 1
    if blocked:
        lines.append(f"[NOTE] {passed} of {len(results)} passed; run the blocked ones again")
        return lines, BLOCKED
    lines.append(f"[OK] {len(results)}/{len(results)} window checks passed")
    return lines, 0


def fixtures_of(fixture: str, extra: list[str]) -> list[str]:
    """Every file under `testdata/` one check reads."""
    return [fixture, *[arg for arg in extra if arg.startswith("testdata/")]]


def main() -> int:
    stream_results()
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", nargs="?")
    parser.add_argument(
        "--only",
        action="append",
        default=[],
        metavar="TEXT",
        help="run the checks whose name contains this; repeatable",
    )
    parser.add_argument("--list", action="store_true")
    parser.add_argument(
        "--list-separate", action="store_true", help="show separate phases and inputs"
    )
    args = parser.parse_args()

    if args.list_separate:
        if args.only or args.list or args.binary:
            parser.error("--list-separate is a standalone inventory")
        for phase, reason in sorted(SEPARATE.items()):
            print(f"{phase:<26} {reason}")
        return 0

    unmatched = [
        text for text in args.only if not any(text.lower() in name.lower() for name, *_ in CHECKS)
    ]
    if unmatched:
        parser.error(f"--only matches no check: {', '.join(unmatched)}")
    chosen = [
        check
        for check in CHECKS
        if not args.only or any(text.lower() in check[0].lower() for text in args.only)
    ]

    if args.list:
        for name, script, fixture, extra in chosen:
            print(f"{name:<16} {script} {fixture} {' '.join(extra)}".rstrip())
        return 0
    if not args.binary:
        parser.error("the checks binary is required")

    # Absolute, because three of the checks start the binary as they are given
    # it, and on Windows a relative path written with forward slashes, the form
    # BUILD.md shows, is not found by CreateProcess (Python 3.15, 2026-10-18):
    # viewer, marks and session failed in a second while the rest passed.
    binary = str(Path(args.binary).resolve())
    results: list[tuple[str, str, str]] = []
    for name, script, fixture, extra in chosen:
        print(f"=== {name}: {script} {fixture} {' '.join(extra)}".rstrip())
        missing = [path for path in fixtures_of(fixture, extra) if not (ROOT / path).is_file()]
        if missing:
            why = f"no {', '.join(missing)}"
            print(f"[FAIL] {name}: {why}")
            results.append((name, FAILED, why))
            continue
        started = time.monotonic()
        try:
            code = subprocess.run(
                [sys.executable, str(ROOT / "scripts" / script), binary, fixture, *extra],
                cwd=ROOT,
                check=False,
            ).returncode
        except OSError as e:
            print(f"[FAIL] {name}: did not start: {e}")
            results.append((name, FAILED, "did not start"))
            continue
        took = f"{time.monotonic() - started:.0f}s"
        results.append((name, outcome(code), took if code == 0 else f"exit {code} after {took}"))

    print()
    lines, exit_code = summary(results, len(CHECKS) - len(chosen))
    for line in lines:
        print(line)
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
