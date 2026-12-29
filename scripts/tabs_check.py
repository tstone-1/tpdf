#!/usr/bin/env python3
"""Exercise document tabs in a built application, using disposable PDF copies.

Usage: uv run scripts/tabs_check.py src-tauri/target/release/tpdf.exe testdata/links.pdf
Requires a visible, unlocked desktop. The check edits and saves only its copies.
Use --phase tabs-position with a three-page-or-longer PDF to check nonzero scroll
restoration and the final page in all zoom modes. A mixed-size regression input
can be generated with pypdf: add_blank_page for (600, 800), (1200, 1600), (600, 400).
For --phase tabs-rotation, use (600, 800), (1200, 400), (600, 800) to expose a
preceding sheet expanding under the old scroll offset.
--phase textedit-grow types past the box the editor opens, on a line with room after
it, and reads the popup's own status line: a longer draft has to preview, a much longer
one has to say the line is full rather than name a box, and typing a width has to hand
the box back to the reader. Growth is only visible in the running application.
It needs a fixture whose "SYNTHETIC FIRST" line has room for four more of its own
characters. testdata/textedit-embedded.pdf does: sixteen more of its own round-trip
there against a 108 pt box. The draft is built from the run's own characters on
purpose -- " AND MORE" is nine characters that do not fit that line, which is a
refusal about those glyphs rather than about growth.
--phase textedit-push types past the room the line has and reads what the application
does about it: a draft longer than the room has to preview rather than refuse, because
the run after it on the line moves along; a draft of 1,000 characters has to say the
line cannot wrap because the next line is in the way. Applying the first draft
has to leave both the replacement and the run it moved on the page, and the line below
untouched. It needs testdata/textedit-push.pdf, which is the only fixture in testdata
whose first line has a second run on it -- both runs of textedit-embedded.pdf are on
lines of their own, so a longer draft there grows the box and moves nothing. Like every
testdata PDF it is generated rather than committed:
  python3 testdata/make_textedit_push.py
  uv run scripts/tabs_check.py <app> testdata/textedit-push.pdf --phase textedit-push
--phase find-replace types in the find bar's own fields and presses Replace and Replace all:
one match and then the next, each with its own undo, every match with one undo, only the
match in a selection, read back from a saved copy and undone in the original, a
replacement with no room refused with its reason, and both off for a regular expression:
  uv run scripts/tabs_check.py <app> testdata/textedit-push.pdf --phase find-replace
For --phase thumbnail-menu, pass a PDF with four textually distinct pages.
For --phase import, pass --other with a second PDF of at least three pages whose
pages differ in their text from each other and from the first PDF's first page. Past
the file dialog, the palette's page question is dismissed (nothing inserted, the file
released), answered with 2-N (exactly those pages, in order), and left blank (every
page), which is then read, searched, undone, redone and saved into the disposable copy:
  uv run scripts/tabs_check.py <app> testdata/text-base14.pdf --phase import --other testdata/links.pdf
--phase redact-pages reads the sentence a reader is shown after a redaction, off
the message area rather than out of the reply that produced it. It needs
testdata/redact-pages.pdf, whose four marked words each make the report answer
differently -- one survives on the page that was marked, one only on a page that
was not, one in a form object both pages draw, and one is genuinely removed and
must be named nowhere. A fourth pass marks only that last word and must come back
verified. Four passes, so this phase gets a third and a fourth disposable copy;
each pass opens one, marks regions on page 1 through the real IPC, runs
file.redactDocument, confirms at its warning and reads what is left on screen.
file.redactCopy is the sibling command and is not used: it opens a native save
panel, which no phase can answer, and both report through the same sentence.
  python3 testdata/make_redact_pages_pdf.py
  uv run scripts/tabs_check.py <app> testdata/redact-pages.pdf --phase redact-pages
--saved-copy keeps the first pass's redacted output, which is a real redacted
file an independent reader can be pointed at.
--phase compare opens the PDF and --other, compares the first with the second through
Compare with..., and reads both viewers and both sidebars: removed words painted on the
first, added words on the second, both on the first change, Next and Previous change moving
both, an edit taking the paint off and saying the list is out of date, and closing the
second ending it; then a picture of the first page, made here, has to be refused with the
reason and nothing compared. --other must differ from the PDF in at least two places in its words:
  uv run scripts/tabs_check.py <app> testdata/text-base14.pdf --phase compare --other testdata/links.pdf
--phase add-text runs Save a copy with page numbers and Save a copy with a watermark through
their dialog: a field that is not one is refused with the dialog left open, Escape asks for
no name, Greek page numbers are written in the embedded font, and the three copies are read
back by the tool afterwards. It needs a PDF of two or more pages:
  uv run scripts/tabs_check.py <app> testdata/links.pdf --phase add-text
--phase closing opens three documents and closes to the right of the middle one, reopens
it, closes to the left, closes the others, and reopens the one closed last, reading the
window's own tab list after each:
  uv run scripts/tabs_check.py <app> testdata/links.pdf --phase closing
--phase screen goes full screen and back, presents, blanks the screen with b, leaves with
Esc, and takes the window out of full screen directly to see tpdf follow. It takes the
screen it runs on: run it on a machine nobody is working at, with a PDF of two or more pages:
  uv run scripts/tabs_check.py <app> testdata/links.pdf --phase screen
--phase sides puts two documents side by side and takes the split apart again: a tab
moved to the right, a press in the other side, switching sides, closing a side's last
tab, Show side by side with... by name, a tab moved back from its own menu, and Close
all tabs from a split. Use text-heavy.pdf: the end-of-document check scrolls beyond page 700.

  uv run scripts/tabs_check.py <checks-binary> testdata/text-heavy.pdf --phase sides
--phase views shows one document on both sides: two tabs and two viewers on one handle
and one edit model. An edit made in either view is drawn in the other, closing one view
closes no document and asks nothing, and a save leaves both views on the new handle.
A fixture of four pages or more.

  uv run scripts/tabs_check.py <checks-binary> testdata/text-heavy.pdf --phase views

--phase answers opens a document with an outline and, from --other, one with comments
and a link, and reads off the window what each was asked once its first screen was up:
the outline's entries and the comments in the sidebar, and the links the viewer holds.

  uv run scripts/tabs_check.py <checks-binary> testdata/outline-simple.pdf --phase answers --other testdata/comments.pdf

--phase form-beside puts a form on the side the reader is not in: its controls follow
their page when that side is scrolled, and what one of them says is shown in its own
document. The fixture needs at least two controls so Tab can move the keyboard to
the next field.

  uv run scripts/tabs_check.py <checks-binary> testdata/form-beside.pdf --phase form-beside

--phase pictures runs New document from pictures in the window, with no document open.

  uv run scripts/tabs_check.py <checks-binary> testdata/text-base14.pdf --phase pictures

--phase protect runs the two password commands in the window: the new-password dialog,
  a refused repeat, the copy, opening it with the password and removing it again.

  uv run scripts/tabs_check.py <checks-binary> testdata/text-base14.pdf --phase protect

--phase recognise runs Recognise text and save as in the window: the palette, the
save panel's suggestion, the toolbar's page line and Stop button, the sentence
afterwards, the copy opened and searched, the refusal of unsaved changes, a
stopped run, and Recognize this page clicked in the find bar after its search
found nothing. The scan is made here from the fixture's first page, with tpdf-cli
beside the binary; the fixture must show the word "quartz" once.
  uv run scripts/tabs_check.py <checks-binary> testdata/text-base14.pdf --phase recognise
--phase sign signs with a certificate through the window a reader signs in:
Sign document... from the palette, the chooser, a DigiCert timestamp, the saved
copy's properties, Sectigo with long-term data refused, Sign without long-term
data, the remembered choice, and Cancel. NEVER in the gates or in CI: it signs
with a real key from the keychain, so macOS asks the person at the machine to
allow it (three times with "Allow", once with "Always Allow"), and it asks two
timestamp authorities over the network. It refuses to run without --identity,
the SHA-256 of the signing certificate; there is no default. BUILD.md has the
test identity, the command and what the person clicks.
  uv run scripts/tabs_check.py <checks-binary> testdata/text-base14.pdf --phase sign --identity <sha256>
--phase disk-change changes the open copy on disk while a message is on screen, and reads
that the message stays, that no Reload is offered and nothing is reloaded until it is
dismissed, in the mode that asks and in the one that reloads; with the bar empty the
change is asked about at once, which is the control. The webview cannot write a file,
so the app prints `[disk-change] rewrite N` and this script appends a PDF comment to the
copy for each such line (`src/lib/diskchangecheck.ts`). Use a PDF that opens without a
message, so the empty-bar control can pass:
  uv run scripts/tabs_check.py <checks-binary> testdata/text-heavy.pdf --phase disk-change
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import shutil
import signal
import subprocess
import tempfile
import time
from pathlib import Path

from harness_launch import report
from win_worker_exit import check_worker_exit

PHASES = (
    "thumbnail-menu",
    "tabs",
    "sides",
    "views",
    "answers",
    "form-beside",
    "tabs-position",
    "tabs-rotation",
    "forms",
    "forms-mixed",
    "signatures",
    "textedit",
    "textedit-dash",
    "textedit-cff-unicode",
    "textedit-cff-ligatures",
    "textedit-passport",
    "textedit-agenda",
    "textedit-agenda-page2",
    "textedit-factsheet",
    "textedit-factsheet-body",
    "textedit-w3c",
    "textedit-latin1",
    "textedit-cid-latin1",
    "textedit-overhang",
    "textedit-multipage",
    "textedit-wrapped",
    "textedit-wide-spacing",
    "textedit-list-child",
    "textedit-grow",
    "textedit-push",
    "find-replace",
    "textedit-w9",
    "textedit-centred",
    "import",
    "redact-pages",
    "compare",
    "add-text",
    "sign",
    "recognise",
    "protect",
    "pictures",
    "compress",
    "fields",
    "fields-turned",
    "screen",
    "closing",
    "fit",
    "disk-change",
)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("pdf", type=Path)
    parser.add_argument(
        "--phase",
        choices=PHASES,
        default="tabs",
    )
    parser.add_argument(
        "--other", type=Path, help="The second file --phase import and --phase answers read"
    )
    parser.add_argument(
        "--identity", help="--phase sign only: the SHA-256 of the signing certificate"
    )
    # 90 s by default; the signing phase waits on a person answering the
    # keychain's prompt three times and on two authorities, so it gets 900.
    parser.add_argument("--timeout", type=float, default=None)
    parser.add_argument(
        "--saved-copy", type=Path, help="Keep the first saved PDF for independent readback"
    )
    args = parser.parse_args()
    if (args.phase == "sign") != (args.identity is not None):
        parser.error("--identity is required by --phase sign, and taken by nothing else")
    if args.timeout is None:
        # Leave time for cold OCR (up to 150 s in the window) in addition
        # to the ordinary 90 s for the rest of the workflow.
        defaults = {"sign": 900, "compare": 240, "redact-pages": 240, "recognise": 240}
        args.timeout = defaults.get(args.phase, 90)
    if not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error("--timeout must be a positive finite number")
    if args.saved_copy:
        args.saved_copy.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tpdf-tabs-") as directory:
        room = Path(directory)
        first, second = room / "first.pdf", room / "second.pdf"
        shutil.copyfile(args.pdf, first)
        copies = [first, second]
        if args.phase == "answers" and not args.other:
            parser.error("--phase answers needs --other, a PDF with comments and a link")
        if args.phase == "compare" and not args.other:
            parser.error(
                "--phase compare needs --other, a second PDF whose words differ from the first's"
            )
        if args.phase in ("import", "answers", "compare"):
            if not args.other:
                parser.error(
                    "--phase import needs --other, a second PDF of three or more pages with different text"
                )
            # A copy as well, so a save that went wrong could not touch the input.
            second = room / "other.pdf"
            copies = [first, second]
            shutil.copyfile(args.other, second)
        else:
            shutil.copyfile(args.pdf, second)
        # The recognise phase makes this scan and reads both back at the end.
        scan, scan_bytes = room / "scan.pdf", b""
        if args.phase == "import":
            copies.append(Path(__file__).resolve().parents[1] / "testdata" / "tagged.pdf")
        if args.phase == "tabs":
            subdir = room / "sub"
            subdir.mkdir()
            copies.append(subdir / ".." / first.name)
        if args.phase in ("tabs", "sides", "closing"):
            # A third tab, so that a side still has one when its front tab
            # moves, and so that a middle tab has one on each side.
            shutil.copyfile(args.pdf, room / "third.pdf")
            copies.append(room / "third.pdf")
        if args.phase == "tabs":
            fourth = room / "fourth.pdf"
            shutil.copyfile(args.pdf, fourth)
            copies.append(fourth)
        if args.phase == "compare":
            # A picture of the fixture's first page, with no text: the window
            # has to refuse to compare with it, as `tpdf compare` does.
            scan, picture = room / "scan.pdf", room / "page.png"
            tool = args.binary.resolve().parent / (
                "tpdf-cli.exe" if os.name == "nt" else "tpdf-cli"
            )
            made = subprocess.run(
                [str(tool), "render", str(first), "-o", str(picture), "--dpi", "100"],
                capture_output=True,
                text=True,
                timeout=120,
                check=False,
            )
            if made.returncode != 0:
                print(f"[FAIL] {tool} could not render the fixture: {made.stderr.strip()}")
                return 1
            scan.write_bytes(scan_pdf(picture.read_bytes(), 100, 1))
            copies.append(scan)
        if args.phase == "redact-pages":
            # A third and a fourth, because a redaction spends the file it is
            # applied to and the phase makes four of them. Each case needs a
            # document with all four of the fixture's words still in it.
            for extra in ("third.pdf", "fourth.pdf"):
                shutil.copyfile(args.pdf, room / extra)
                copies.append(room / extra)
        if args.phase == "recognise":
            # A picture of the fixture's first page, the same picture six times
            # over, and a directory for the copies. Nothing here is the input.
            copied = room / "copies"
            copied.mkdir()
            scan, long = room / "scan.pdf", room / "long.pdf"
            picture = room / "page.png"
            tool = args.binary.resolve().parent / (
                "tpdf-cli.exe" if os.name == "nt" else "tpdf-cli"
            )
            made = subprocess.run(
                [str(tool), "render", str(first), "-o", str(picture), "--dpi", "200"],
                capture_output=True,
                text=True,
                timeout=120,
                check=False,
            )
            if made.returncode != 0:
                print(f"[FAIL] {tool} could not render the fixture: {made.stderr.strip()}")
                return 1
            scan_bytes = scan_pdf(picture.read_bytes(), 200, 1)
            scan.write_bytes(scan_bytes)
            long.write_bytes(scan_pdf(picture.read_bytes(), 200, 6))
            copies = [scan, long, copied]
        if args.phase in ("protect", "add-text", "find-replace"):
            copied = room / "copies"
            copied.mkdir()
            copies = [first, copied]
        if args.phase == "compress":
            # A picture of the fixture's first page at 200 pixels an inch, and a
            # directory for the copies.
            copied = room / "copies"
            copied.mkdir()
            scan = room / "scan.pdf"
            picture = room / "page.png"
            tool = args.binary.resolve().parent / (
                "tpdf-cli.exe" if os.name == "nt" else "tpdf-cli"
            )
            made = subprocess.run(
                [str(tool), "render", str(first), "-o", str(picture), "--dpi", "200"],
                capture_output=True,
                text=True,
                timeout=120,
                check=False,
            )
            if made.returncode != 0:
                print(f"[FAIL] {tool} could not render the fixture: {made.stderr.strip()}")
                return 1
            scan_bytes = scan_pdf(picture.read_bytes(), 200, 1)
            scan.write_bytes(scan_bytes)
            copies = [scan, copied]
        if args.phase == "pictures":
            copied = room / "copies"
            copied.mkdir()
            copies = [*picture_inputs(room), copied]
        if args.phase in ("pictures", "recognise"):
            # Open first.pdf through a different directory spelling. A symlink
            # on Unix covers a real save-panel alias. Windows needs no link privilege.
            alias = room / "alias"
            if os.name == "nt":
                alias.mkdir()
                alias = alias / ".."
            else:
                alias.symlink_to(room, target_is_directory=True)
            copies.extend([alias / first.name, first])
        if args.phase == "closing":
            favourites = [
                {"path": str(second), "page": page, "name": f"Saved {page}"} for page in range(499)
            ]
            (room / "session.json").write_text(
                json.dumps({"favourites": favourites}), encoding="utf-8"
            )
        if args.phase == "sign":
            # The fixture, a directory of its own for the signed copies, and the
            # identity; the copy itself is signed and never written.
            signed = room / "signed"
            signed.mkdir()
            copies = [first, signed]
            copies.append(args.identity)
        joined = "|".join(str(copy) for copy in copies)
        watchdog = math.ceil(args.timeout)
        # The app starts its timer after launch. Give it time to print the
        # startup timeline and exit before killing an unresponsive process.
        parent_timeout = watchdog + 5
        env = dict(
            os.environ,
            TPDF_OPENCHECK=f"{args.phase}:{joined}",
            TPDF_OPENCHECK_TIMEOUT=str(watchdog),
            TPDF_SESSION_FILE=str(room / "session.json"),
        )
        if os.name == "nt":
            # Keep this unattended check running behind other windows without
            # changing the flags used by the shipped application.
            env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = (
                env.get("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "")
                + " --disable-background-timer-throttling --disable-renderer-backgrounding"
                + " --disable-backgrounding-occluded-windows"
            )
        # A worker can inherit stdout. A file keeps an orphaned worker from
        # holding communicate() open after the timeout has killed its parent.
        # WebView2 can retain its inherited log handle briefly after the app
        # exits. Keep the diagnostic artifact outside the disposable PDF folder.
        logs = Path(__file__).resolve().parent.parent / "scratch"
        logs.mkdir(exist_ok=True)
        with tempfile.NamedTemporaryFile(
            mode="wb", prefix="tabs-check-", suffix=".log", dir=logs, delete=False
        ) as output:
            log = Path(output.name)
            process = subprocess.Popen(
                [str(args.binary.resolve())],
                env=env,
                stdout=output,
                stderr=subprocess.STDOUT,
                start_new_session=os.name != "nt",
            )
            try:
                if args.phase == "disk-change":
                    code = answer_rewrites(process, log, first, parent_timeout)
                else:
                    code = process.wait(timeout=parent_timeout)
            except subprocess.TimeoutExpired:
                if os.name == "nt":
                    subprocess.run(
                        ["taskkill", "/PID", str(process.pid), "/T", "/F"],
                        capture_output=True,
                        timeout=10,
                        check=False,
                    )
                else:
                    os.killpg(process.pid, signal.SIGKILL)
                process.wait(timeout=10)
                print("[FAIL] tab check timed out")
                code = 1
        passed = report(log.read_text(encoding="utf-8", errors="replace"), code, phase=args.phase)
        passed = check_worker_exit(process, args.binary) and passed
        if args.phase in ("pictures", "recognise"):
            unchanged = first.read_bytes() == args.pdf.read_bytes()
            print(
                f"[{'OK' if unchanged else 'FAIL'}]   the aliased open PDF kept its original bytes"
            )
            passed = unchanged and passed
        if args.phase == "sign":
            passed = signed_files(room / "signed") and passed
        if args.phase == "recognise":
            unchanged = scan.is_file() and scan.read_bytes() == scan_bytes
            print(
                f"[{'OK' if unchanged else 'FAIL'}]   the recognised scan kept its original bytes"
            )
            passed = recognised_files(room / "copies") and unchanged and passed
        if args.phase == "protect":
            passed = protected_files(room / "copies", args.binary) and passed
        if args.phase == "add-text":
            passed = text_added_files(room / "copies", args.binary, first) and passed
        if args.phase == "pictures":
            passed = picture_files(room / "copies", args.binary) and passed
        if args.phase == "compress":
            passed = smaller_files(room / "scan.pdf", room / "copies", args.binary) and passed
        if args.phase == "fields":
            passed = placed_fields(first, args.binary) and passed
        if args.phase == "fields-turned":
            passed = turned_fields(first, args.binary) and passed
        if passed and args.saved_copy:
            shutil.copyfile(first, args.saved_copy)
        return 0 if passed else 1


#: What `src/lib/diskchangecheck.ts` prints to ask for a change on disk, followed by
#: its number. `diskchangecheck.test.ts` holds the two spellings equal.
REWRITE_REQUEST = re.compile(r"^\[disk-change\] rewrite \d+$", re.MULTILINE)


def answer_rewrites(process: subprocess.Popen, log: Path, target: Path, timeout: float) -> int:
    """`process.wait(timeout)`, appending to `target` once for each request it prints.

    The webview has no filesystem, so the disk-change phase asks this side to change
    the open copy. A PDF comment after the end is appended rather than the file
    rewritten: a file another process has mapped cannot be truncated on Windows, and
    the watch compares by content, so a new timestamp alone would not be a change.
    Matched by whole line, so a failure detail that quotes the request is not one.
    Raises `TimeoutExpired` as `wait` does.
    """
    deadline = time.monotonic() + timeout
    answered = 0
    while True:
        try:
            return process.wait(timeout=0.1)
        except subprocess.TimeoutExpired:
            if time.monotonic() > deadline:
                raise
        asked = len(REWRITE_REQUEST.findall(log.read_text(encoding="utf-8", errors="replace")))
        while answered < asked:
            answered += 1
            with target.open("ab") as copy:
                copy.write(b"\n%% tpdf disk-change check %d\n" % answered)


def placed_fields(saved: Path, binary: Path) -> bool:
    """The file the window saved, read by the command-line tool.

    The window's own check asks the open document for its form. This asks the
    file on disk, through `tpdf fields` and then `tpdf fill`, which is what a
    reader does with a form somebody made.
    """
    import re

    tool = binary.resolve().parent / ("tpdf-cli.exe" if os.name == "nt" else "tpdf-cli")
    print("--- the saved file, read by the command-line tool ---")
    listed = subprocess.run(
        [str(tool), "fields", str(saved), "--json"],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    try:
        fields = {f["name"]: f for f in json.loads(listed.stdout)["fields"]}
    except (ValueError, KeyError):
        print(f"[FAIL] tpdf fields could not read the saved file: {listed.stderr.strip()}")
        return False
    wanted = {
        "Name": ("text", False),
        "Text 2": ("text", True),
        "Checkbox 1": ("checkbox", False),
        "Dropdown 1": ("choice_combo", False),
        "Pay": ("radio", False),
    }
    ok = True
    for name, (kind, multiline) in wanted.items():
        field = fields.get(name)
        good = (
            field is not None
            and field["kind"] == kind
            and field["multiline"] == multiline
            and field["editable"] is True
        )
        ok &= good
        print(f"{'[OK]  ' if good else '[FAIL]'} the file has {name!r} as a fillable {kind} field")
    # The empty signature field is listed among the kinds `fill` does not
    # answer, and the form says it has one.
    place = fields.get("Signature 1")
    flagged = len(re.findall(rb"/SigFlags\s+1\b", saved.read_bytes()))
    good = (
        place is not None
        and place["kind"] == "other"
        and place["editable"] is False
        and flagged == 1
    )
    ok &= good
    print(
        f"{'[OK]  ' if good else '[FAIL]'} the file has an empty signature field, and its form says so: {place and place['kind']}, flags {flagged}"
    )
    wanted["Signature 1"] = ("other", False)
    only = set(fields) == set(wanted)
    ok &= only
    print(f"{'[OK]  ' if only else '[FAIL]'} and no other field: {sorted(fields)}")
    # A text field, the dropdown and the signature field were placed with a line round them and one
    # text field with the line turned off; a checkbox declares none. The file
    # is written without object streams, so the key a border is declared by
    # can be counted in its bytes.
    declared = saved.read_bytes().count(b"/BC")
    good = declared == 3
    ok &= good
    print(
        f"{'[OK]  ' if good else '[FAIL]'} three fields declare a border, the ones placed with it: {declared}"
    )
    # The page says its fields are tabbed through in rows, which a save that
    # adds a field writes.
    import re

    rows = len(re.findall(rb"/Tabs\s*/R", saved.read_bytes()))
    good = rows >= 1
    ok &= good
    print(
        f"{'[OK]  ' if good else '[FAIL]'} the page tells a reader to tab through its fields in rows: {rows}"
    )
    # The second button's value was changed in the window after the group was
    # saved, so the group is answered with the new value and refuses the old.
    filled = saved.with_name("filled.pdf")
    answers = saved.with_name("answers.json")
    answers.write_text(json.dumps({"Pay": "Choice 2"}))
    old = subprocess.run(
        [
            str(tool),
            "fill",
            str(saved),
            "-o",
            str(saved.with_name("filled-old.pdf")),
            "--values",
            str(answers),
        ],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    good = old.returncode != 0
    ok &= good
    print(
        f"{'[OK]  ' if good else '[FAIL]'} tpdf fill refuses the value the button no longer has: {(old.stderr or old.stdout).strip()[:120]}"
    )
    answers.write_text(
        json.dumps(
            {
                "Name": "Ada",
                "Text 2": "one\ntwo",
                "Checkbox 1": True,
                "Dropdown 1": "No, by post",
                "Pay": "By post",
            }
        )
    )
    done = subprocess.run(
        [str(tool), "fill", str(saved), "-o", str(filled), "--values", str(answers)],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    good = done.returncode == 0
    ok &= good
    print(
        f"{'[OK]  ' if good else '[FAIL]'} tpdf fill answers all five: {(done.stderr or done.stdout).strip()[:200]}"
    )
    return bool(ok)


def turned_fields(saved: Path, binary: Path) -> bool:
    """The two fields the window placed on a turned page, in the file on disk.

    One was placed on the page as the document turns it and one after the
    reader turned it a quarter more, so the file declares a quarter turn on one
    and a half turn on the other. `tpdf fill` then answers both.
    """
    import re

    tool = binary.resolve().parent / ("tpdf-cli.exe" if os.name == "nt" else "tpdf-cli")
    print("--- the saved file, read by the command-line tool ---")
    listed = subprocess.run(
        [str(tool), "fields", str(saved), "--json"],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    try:
        fields = json.loads(listed.stdout)["fields"]
    except (ValueError, KeyError):
        print(f"[FAIL] tpdf fields could not read the saved file: {listed.stderr.strip()}")
        return False
    names = sorted(f["name"] for f in fields)
    ok = len(fields) == 2 and all(
        f["kind"] == "text" and f["editable"] is True and f["pages"] == [1] for f in fields
    )
    print(
        f"{'[OK]  ' if ok else '[FAIL]'} the file has two fillable text fields on page 1: {names}"
    )
    data = saved.read_bytes()
    # Without object streams, so the turn a field declares is in the bytes.
    turns = {degrees: len(re.findall(rb"/R\s+%d\b" % degrees, data)) for degrees in (90, 180)}
    good = turns == {90: 1, 180: 1}
    ok &= good
    print(
        f"{'[OK]  ' if good else '[FAIL]'} one declares a quarter turn and one a half turn: {turns}"
    )
    filled = saved.with_name("filled.pdf")
    answers = saved.with_name("answers.json")
    answers.write_text(json.dumps({name: "Ada" for name in names}))
    done = subprocess.run(
        [str(tool), "fill", str(saved), "-o", str(filled), "--values", str(answers)],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    good = done.returncode == 0
    ok &= good
    print(
        f"{'[OK]  ' if good else '[FAIL]'} tpdf fill answers both: {(done.stderr or done.stdout).strip()[:200]}"
    )
    return bool(ok)


def scan_pdf(png: bytes, dpi: int, pages: int) -> bytes:
    """A PDF of `pages` pages, each showing the PNG and holding no text.

    Written here because a scan is what the phase needs and `testdata/` has none
    with words a recogniser reads. The PNG is the tool's own render: 8-bit RGBA,
    not interlaced. Its rows are unfiltered and the alpha dropped, since a PDF
    image has no use for either.
    """
    import struct
    import zlib

    assert png[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
    at, data, width, height = 8, b"", 0, 0
    while at < len(png):
        (length,) = struct.unpack(">I", png[at : at + 4])
        kind, body = png[at + 4 : at + 8], png[at + 8 : at + 8 + length]
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert (depth, colour, interlace) == (8, 6, 0), "expected 8-bit RGBA, not interlaced"
        elif kind == b"IDAT":
            data += body
        at += 12 + length
    raw, stride, rows, before = zlib.decompress(data), width * 4, [], bytes(width * 4)
    for y in range(height):
        kind, line = (
            raw[y * (stride + 1)],
            bytearray(raw[y * (stride + 1) + 1 : (y + 1) * (stride + 1)]),
        )
        for x in range(stride):
            left = line[x - 4] if x >= 4 else 0
            up, corner = before[x], before[x - 4] if x >= 4 else 0
            if kind == 1:
                line[x] = (line[x] + left) & 255
            elif kind == 2:
                line[x] = (line[x] + up) & 255
            elif kind == 3:
                line[x] = (line[x] + (left + up) // 2) & 255
            elif kind == 4:
                p = left + up - corner
                nearest = min(
                    (abs(p - left), 0, left), (abs(p - up), 1, up), (abs(p - corner), 2, corner)
                )[2]
                line[x] = (line[x] + nearest) & 255
        before = bytes(line)
        rows.append(bytes(b for i, b in enumerate(line) if i % 4 != 3))
    pixels = zlib.compress(b"".join(rows))
    w_pt, h_pt = width * 72 / dpi, height * 72 / dpi
    content = f"q {w_pt} 0 0 {h_pt} 0 0 cm /Im0 Do Q".encode()
    kids = " ".join(f"{5 + n} 0 R" for n in range(pages))
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        f"<< /Type /Pages /Kids [{kids}] /Count {pages} >>".encode(),
        f"<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB"
        f" /BitsPerComponent 8 /Filter /FlateDecode /Length {len(pixels)} >>\nstream\n".encode()
        + pixels
        + b"\nendstream",
        f"<< /Length {len(content)} >>\nstream\n".encode() + content + b"\nendstream",
    ] + [
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w_pt} {h_pt}] /Contents 4 0 R"
        f" /Resources << /XObject << /Im0 3 0 R >> >> >>".encode()
        for _ in range(pages)
    ]
    out, offsets = bytearray(b"%PDF-1.7\n"), []
    for number, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    start = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    out += b"".join(f"{offset:010} 00000 n \n".encode() for offset in offsets)
    out += (
        f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n".encode()
    )
    return bytes(out)


def recognised_files(directory: Path) -> bool:
    """What the recognition phase left on disk, read from outside the app.

    The copy that was read to the end is there; the one that was stopped is
    not, and neither is anything staged beside either of them.
    """
    ok = True
    for name, wanted in (("copy.pdf", True), ("stopped.pdf", False)):
        path = directory / name
        present = path.is_file() and path.read_bytes()[:5] == b"%PDF-"
        good = present == wanted
        ok = ok and good
        print(f"[{'OK' if good else 'FAIL'}]   {name}: {'written' if present else 'not written'}")
    extra = sorted(p.name for p in directory.iterdir() if p.name != "copy.pdf")
    print(f"[{'OK' if not extra else 'FAIL'}]   nothing else is left in the directory: {extra}")
    return ok and not extra


def smaller_files(source: Path, directory: Path, binary: Path) -> bool:
    """What the compress phase left on disk, read by the tool from outside the app.

    `small.pdf` was made for a screen and `tiny.pdf` with coarser numbers, so
    each is smaller than the one before it; both still have the source's page.
    """
    tool = binary.resolve().parent / ("tpdf-cli.exe" if os.name == "nt" else "tpdf-cli")

    def pages(path: Path) -> object:
        done = subprocess.run(
            [str(tool), "info", str(path), "--json"],
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
        try:
            return json.loads(done.stdout)["files"][0]["document"]["pages"]
        except (ValueError, KeyError, IndexError):
            return None

    small, tiny = directory / "small.pdf", directory / "tiny.pdf"
    if small.is_file() and tiny.is_file():
        sizes = [source.stat().st_size, small.stat().st_size, tiny.stat().st_size]
        checks = [
            (f"each copy is smaller than the one before: {sizes}", sizes[0] > sizes[1] > sizes[2]),
            ("small.pdf has the source's one page", pages(small) == 1),
            ("tiny.pdf has the source's one page", pages(tiny) == 1),
        ]
    else:
        checks = [("small.pdf and tiny.pdf were written", False)]
    extra = sorted(p.name for p in directory.iterdir() if p.name not in ("small.pdf", "tiny.pdf"))
    checks.append((f"nothing else is left in the directory: {extra}", not extra))
    for what, good in checks:
        print(f"[{'OK' if good else 'FAIL'}]   {what}")
    return all(good for _, good in checks)


def picture_inputs(directory: Path) -> list[Path]:
    """Two RGB PNGs with no density metadata, so one pixel occupies one PDF point.

    Rendering the same page at two DPIs preserves its physical size in both PNGs.
    Use different physical extents so the saved pages identify both inputs and their order.
    """
    import struct
    import zlib

    def chunk(kind: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
        )

    paths = []
    for name, width, height, colour in (
        ("landscape.png", 96, 48, b"\xff\x00\x00"),
        ("portrait.png", 48, 96, b"\x00\x00\xff"),
    ):
        header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
        rows = (b"\x00" + colour * width) * height
        path = directory / name
        path.write_bytes(
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows))
            + chunk(b"IEND", b"")
        )
        paths.append(path)
    return paths


def picture_files(directory: Path, binary: Path) -> bool:
    """What the pictures phase left on disk, read by the tool from outside the app.

    The 96 by 48 point landscape page precedes the 48 by 96 point portrait.
    The refused document was never written.
    """
    tool = binary.resolve().parent / ("tpdf-cli.exe" if os.name == "nt" else "tpdf-cli")
    album = directory / "album.pdf"
    checks = []
    if album.is_file():
        done = subprocess.run(
            [str(tool), "info", str(album), "--json"],
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
        try:
            described = json.loads(done.stdout)["files"][0]["document"]
        except (ValueError, KeyError, IndexError):
            described = {}
        sizes = described.get("page_sizes", [])
        extents = [(size["width_pt"], size["height_pt"]) for size in sizes]
        checks = [
            ("album.pdf has two pages", described.get("pages") == 2),
            (
                f"the pages have their pictures' sizes in selection order: {extents}",
                extents == [(96, 48), (48, 96)],
            ),
        ]
    else:
        checks = [("album.pdf was written", False)]
    extra = sorted(p.name for p in directory.iterdir() if p.name != "album.pdf")
    checks.append((f"nothing else is left in the directory: {extra}", not extra))
    for what, good in checks:
        print(f"[{'OK' if good else 'FAIL'}]   {what}")
    return all(good for _, good in checks)


def protected_files(directory: Path, binary: Path) -> bool:
    """What the password phase left on disk, read by the tool from outside the app.

    `locked.pdf` must refuse to give its text without the password the phase
    typed and give it with; `open.pdf` must give it unasked. The refused and
    the dismissed copies were never written.
    """
    tool = binary.resolve().parent / ("tpdf-cli.exe" if os.name == "nt" else "tpdf-cli")

    def text(path: Path, password: str | None) -> tuple[int, str]:
        command = [str(tool), "text", str(path)]
        env = dict(os.environ)
        if password is not None:
            command += ["--password-env", "TPDF_CHECK_PASSWORD"]
            env["TPDF_CHECK_PASSWORD"] = password
        done = subprocess.run(
            command, capture_output=True, text=True, timeout=120, check=False, env=env
        )
        return done.returncode, done.stdout

    locked, opened = directory / "locked.pdf", directory / "open.pdf"
    checks = []
    if locked.is_file() and opened.is_file():
        checks = [
            ("locked.pdf gives no text without the password", text(locked, None)[0] == 3),
            ("locked.pdf gives no text with another password", text(locked, "another")[0] == 3),
            (
                "locked.pdf gives its text with the password",
                "quartz" in text(locked, "sample-cafe\u0301-\uff21")[1],
            ),
            ("open.pdf gives its text unasked", "quartz" in text(opened, None)[1]),
            ("open.pdf holds no encryption dictionary", b"/Encrypt" not in opened.read_bytes()),
        ]
    else:
        checks = [("locked.pdf and open.pdf were written", False)]
    extra = sorted(p.name for p in directory.iterdir() if p.name not in ("locked.pdf", "open.pdf"))
    checks.append((f"nothing else is left in the directory: {extra}", not extra))
    for what, good in checks:
        print(f"[{'OK' if good else 'FAIL'}]   {what}")
    return all(good for _, good in checks)


# What `addtextcheck.ts` writes, in the order it writes them.
ADDED_TEXT_FILES = ("numbered.pdf", "watermarked.pdf", "greek.pdf")


def text_added_files(directory: Path, binary: Path, source: Path) -> bool:
    """What the page-number and watermark phase left on disk, read by the tool.

    `numbered.pdf` must read "Seite 1 von N" on its first page and "Seite N von
    N" on its last, the text typed in the dialog with its fields filled in;
    `watermarked.pdf` must read DRAFT on page 1 and nowhere else, after the
    page's own lines; and `greek.pdf` must read its Greek page number, set in
    the embedded Noto Sans. The dismissed copy was never written.

    Read as UTF-8 whatever the console's code page: the tool writes UTF-8, and
    the Greek is the point. The labels printed stay ASCII.
    """
    tool = binary.resolve().parent / ("tpdf-cli.exe" if os.name == "nt" else "tpdf-cli")

    def report(*args: str) -> dict:
        done = subprocess.run(
            [str(tool), *args, "--json"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=120,
            check=False,
        )
        return json.loads(done.stdout) if done.returncode == 0 else {}

    def hits(path: Path, phrase: str) -> list[int]:
        files = report("search", str(path), "--text", phrase).get("files", [])
        return [hit["page"] for file in files for hit in file["matches"]]

    numbered, marked, greek = (directory / name for name in ADDED_TEXT_FILES)
    checks = []
    if numbered.is_file() and marked.is_file() and greek.is_file():
        original = report("text", str(source)).get("pages", [])
        last = len(original)
        checks += [
            (
                "numbered.pdf holds its first page's number",
                hits(numbered, f"Seite 1 von {last}") == [1],
            ),
            (
                f"and its last page's, Seite {last} von {last}",
                hits(numbered, f"Seite {last} von {last}") == [last],
            ),
            ("watermarked.pdf holds DRAFT on page 1 alone", hits(marked, "DRAFT") == [1]),
            (
                "greek.pdf holds its first page's Greek number",
                hits(greek, f"Σελίδα 1 από {last}") == [1],
            ),
        ]
        for output in (numbered, marked, greek):
            pages = report("text", str(output)).get("pages", [])
            checks.append(
                (
                    f"{output.name} keeps the source pages and their tagged body text",
                    last > 0
                    and len(pages) == last
                    and all(
                        after == before
                        for before, after in zip(original, pages)
                        if before["order"] == "tagged"
                    ),
                )
            )
            if output == marked and original and original[0]["order"] == "geometric":
                checks.append(
                    (
                        "geometric order reads the watermark after the page's own text",
                        bool(pages) and pages[0]["text"].rstrip().endswith("DRAFT"),
                    )
                )
    else:
        checks.append((f"{', '.join(ADDED_TEXT_FILES)} were written", False))
    extra = sorted(p.name for p in directory.iterdir() if p.name not in ADDED_TEXT_FILES)
    checks.append((f"nothing else is left in the directory: {extra}", not extra))
    for what, good in checks:
        print(f"[{'OK' if good else 'FAIL'}]   {what}")
    return all(good for _, good in checks)


def signed_files(directory: Path) -> bool:
    """What the signing phase left on disk, read from outside the app.

    The app's own checks read the sentences; whether each file exists is a fact
    about the disk that the webview cannot see. Written by the first two
    signings, and nothing at all by the cancelled one.
    """
    expected = {"digicert.pdf", "sectigo.pdf"}
    found = {entry.name for entry in directory.iterdir()}
    if found != expected:
        print(f"[FAIL] signing outputs: expected {sorted(expected)}, found {sorted(found)}")
        return False
    ok = True
    for name in sorted(expected):
        path = directory / name
        good = False
        if path.is_file():
            with path.open("rb") as stream:
                good = stream.read(5) == b"%PDF-"
        print(f"[{'OK' if good else 'FAIL'}]   {name} has a PDF header")
        ok = ok and good
    return ok


if __name__ == "__main__":
    raise SystemExit(main())
