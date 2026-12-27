#!/usr/bin/env python3
"""Drives tpdf under NVDA on Windows and checks what NVDA says.

    scripts/nvda_check.py [BINARY] [--pdf testdata/outline-labels.pdf] [--keep DIR]

WHY THIS EXISTS. The live regions, field names and page names tpdf gives a
screen reader are checked by their roles and text in the webview, and that
cannot tell whether anything is spoken. On 2026-11-15 NVDA 2026.2 with the
installed 26.11.8 said nothing when *Extract pages* asked for its range,
nothing of the preview under the field, and "Page 8 of 8" for the page the
counter showed as `8 / 8 (App-B)`, with every gate green
(`docs/TRAPS.md`, *A live region built together with its text is not
announced, and the palette's preview was one*). This runs that walk and reads
NVDA's own speech log.

WHAT IT DOES. Copies the fixture to a fresh path (tpdf reopens a known path at
the page it was left on, and the checks start on page 1), starts NVDA with a
config of its own and the speech logged (`--log-level=12`, a `Speaking [...]`
line per utterance), opens the copy in BINARY, and presses keys with
`SendInput`, marking the time of each step. Then it attributes each utterance
to the step it fell in and checks:

  open          "Page 1 of 8, printed as i"
  palette       "Run a command"
  question      "Extract pages: Pages, e.g. 1-3,5"
  preview       "Extract 2 pages · printed as 1–2"            (typed `3-4`)
  preview more  "Extract 3 pages · printed as 1–2, App-A"     (typed `,7`)
  page turn     "Page 2 of 8, printed as ii"                  (Page Down in the field)
  cancel        nothing naming *Extract* after the palette is left
  printed typed "Printed as ii: type 2"                       (typed `ii`)
  extracted     "Wrote 2 pages to extracted.pdf."             (`3-4`, saved)
  report        a redaction that is not verified: the verdict, each group and
                each finding, once each as it is announced
  read through  the same, and each button of the message, once each as NVDA
                reads the window from the top (Ctrl+Home, then Down)

The extraction is written to the scratch folder, and that file must exist.
The document itself is never written; its digest is compared before and after.

NVDA KEEPS SOME KEYS, which is why this presses what it presses: in browse mode
a letter is quick navigation and Page Down moves NVDA's own cursor, and in focus
mode the first Escape returns NVDA to browse mode and is not passed on. The
palette's field puts NVDA in focus mode, so every key here is pressed there, and
the cancel presses Escape until the field has lost the focus. Read *Driving NVDA
from a script* in `docs/TRAPS.md` before changing a step: three early results
that read as tpdf defects were the driver's.

WHAT IT NEEDS. Windows, NVDA installed in `C:\\Program Files\\NVDA` (`winget
install NVAccess.NVDA`), no NVDA and no tpdf already running, an unlocked desktop
session, and tpdf in English. Run in the desktop session: over SSH use
`scripts/run_on_windows.py --nvda`, which builds the checks binary on the
Windows build machine and runs this there. The expected sentences are tpdf's
English text and NVDA's English role names.

EXIT. 0 every check heard, 1 a check failed, 2 it could not run (a missing
NVDA, fixture or window, or a focus that left tpdf). The whole speech log is kept
when `--keep` names a folder, and is otherwise in a temporary one that is
removed.
"""

from __future__ import annotations

import argparse
import ctypes
import ctypes.wintypes as w
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NVDA = Path(r"C:\Program Files\NVDA\nvda.exe")
DEFAULT_BINARY = ROOT / "src-tauri" / "target" / "release" / "tpdf.exe"
DEFAULT_PDF = ROOT / "testdata" / "outline-labels.pdf"
# What the walk extracts pages 3-4 to, in the scratch folder.
EXTRACTED = "extracted.pdf"
# The report walk: `make_redact_pages_pdf.py`'s word that survives in a form both
# pages draw, so the redacted copy comes back not verified, with five reasons in two groups.
REPORT_PDF = ROOT / "testdata" / "redact-pages.pdf"
REPORT_WORD = "MIKE-4400"
REDACTED = "redacted.pdf"
# The file each walk writes, by the walk's `--only` name.
WRITES = {"extract": EXTRACTED, "report": REDACTED}
# The verdict, each group and each finding, by words that name only that one.
REPORT = (
    "Redaction not verified.",
    "Treat it as unredacted until you have checked it.",
    "Still in the file",
    "MIKE-4400 is still in the file",
    "Pictures and drawings to review",
    "page 1: object 5 is a reusable block",
    "page 2: object 2 is a reusable block",
    "page 1: the removed area could not be shown unreadable",
    "page 2: the removed area could not be shown unreadable",
    "An image-only copy removes everything inside the marked regions.",
)
# The find bar's switches, whose text is only a sign: `Aa`, `|ab|`, `.*`, `[ab]`.
FIND_SWITCHES = ("Match case", "Whole words", "Regular expression", "Search the selection")
# What stands below the message in the window: the tab strip's last button.
REPORT_END = "Open PDFs in new tabs"
# What the message bar offers beside it.
REPORT_ACTIONS = ("Open saved copy", "Technical details", "Create image-only copy", "Dismiss")

# No welcome dialog, no question about usage statistics, no update check: each
# of those is a window that takes the focus from tpdf. The silence synthesizer,
# because what is logged is what NVDA decided to say, not what a speaker played.
NVDA_INI = """schemaVersion = 11
[general]
\tshowWelcomeDialogAtStartup = False
\tlanguage = en
[update]
\tautoCheck = False
\taskedAllowUsageStats = True
\tallowUsageStats = False
[speech]
\tsynth = silence
"""


@dataclass
class Step:
    """A step: what was done at `at`, and what must or must not be heard after it."""

    name: str
    at: float
    expect: list[str] = field(default_factory=list)
    forbid: list[str] = field(default_factory=list)
    # Heard exactly once in the step, however the reader split it into utterances.
    once: tuple[str, ...] = ()


# --- Keys --------------------------------------------------------------------------------

user32 = ctypes.WinDLL("user32", use_last_error=True) if sys.platform == "win32" else None
ULONG_PTR = ctypes.c_size_t


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", w.WORD),
        ("wScan", w.WORD),
        ("dwFlags", w.DWORD),
        ("time", w.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", w.LONG),
        ("dy", w.LONG),
        ("mouseData", w.DWORD),
        ("dwFlags", w.DWORD),
        ("time", w.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class _INPUTUNION(ctypes.Union):
    _fields_ = [("ki", KEYBDINPUT), ("mi", MOUSEINPUT)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", w.DWORD), ("u", _INPUTUNION)]


KEYUP, UNICODE, EXTENDED = 0x2, 0x4, 0x1
VK = {
    "ctrl": 0x11,
    "alt": 0x12,
    "enter": 0x0D,
    "esc": 0x1B,
    "pgdn": 0x22,
    "home": 0x24,
    "down": 0x28,
    "f": 0x46,
    "a": 0x41,
    "k": 0x4B,
    "f4": 0x73,
}
# Extended keys; sent without the flag Page Down is the keypad's 3.
EXTENDED_KEYS = {0x22, 0x24, 0x28}


def send(vk: int = 0, scan: int = 0, flags: int = 0) -> None:
    item = INPUT(type=1)
    item.u.ki = KEYBDINPUT(vk, scan, flags | (EXTENDED if vk in EXTENDED_KEYS else 0), 0, 0)
    user32.SendInput(1, ctypes.byref(item), ctypes.sizeof(INPUT))
    time.sleep(0.03)


def press(*names: str) -> None:
    codes = [VK[name] for name in names]
    for code in codes:
        send(code)
    for code in reversed(codes):
        send(code, flags=KEYUP)


def type_text(text: str) -> None:
    for char in text:
        send(scan=ord(char), flags=UNICODE)
        send(scan=ord(char), flags=UNICODE | KEYUP)
        time.sleep(0.08)


def foreground_title() -> str:
    buffer = ctypes.create_unicode_buffer(256)
    user32.GetWindowTextW(user32.GetForegroundWindow(), buffer, 256)
    return buffer.value


FOCUS_PS = r"""Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$e = [System.Windows.Automation.AutomationElement]::FocusedElement
if ($e) { "$($e.Current.ControlType.ProgrammaticName)|$($e.Current.Name)" } else { "none|" }
"""


def focused() -> str:
    """The focused element as UI Automation sees it: `ControlType.Edit|Run a command`."""
    got = subprocess.run(
        ["powershell", "-NoProfile", "-Command", FOCUS_PS],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    return got.stdout.strip()


class Lost(Exception):
    """The focus left tpdf, so the keys that follow would go elsewhere."""


def ensure_front() -> None:
    title = foreground_title()
    if not title.startswith("tpdf"):
        raise Lost(f"the foreground window is {title!r}, not tpdf")


# --- The speech log ------------------------------------------------------------------------

SPOKEN_HEAD = re.compile(r"^IO - speech\.speech\.speak \((\d\d):(\d\d):(\d\d)\.(\d+)\)")
# The commands in a speech sequence, `LangChangeCommand ('en')` and the like,
# whose arguments are not speech.
COMMAND = re.compile(r"\w+Command\s*\((?:[^()]|\([^()]*\))*\)")
QUOTED = re.compile(r"'((?:[^'\\]|\\.)*)'|\"((?:[^\"\\]|\\.)*)\"")


def utterances(log: str, day: datetime) -> list[tuple[float, str]]:
    """Each `Speaking [...]` of the log as its time and its words, in order."""
    lines = log.splitlines()
    said: list[tuple[float, str]] = []
    for index, line in enumerate(lines[:-1]):
        head = SPOKEN_HEAD.match(line)
        if not head or not lines[index + 1].startswith("Speaking ["):
            continue
        hour, minute, second, fraction = head.groups()
        stamp = day.replace(
            hour=int(hour),
            minute=int(minute),
            second=int(second),
            microsecond=int(fraction.ljust(6, "0")[:6]),
        ).timestamp()
        body = COMMAND.sub("", lines[index + 1][len("Speaking [") :])
        words = [single or double for single, double in QUOTED.findall(body)]
        text = " ".join(word.replace("\\n", " ").strip() for word in words).strip()
        if text:
            said.append((stamp, text))
    return said


def judge(steps: list[Step], said: list[tuple[float, str]], end: float) -> list[str]:
    """The failures: an expected sentence not heard in its step, a forbidden one heard."""
    failures: list[str] = []
    for index, step in enumerate(steps):
        until = steps[index + 1].at if index + 1 < len(steps) else end
        heard = [text for at, text in said if step.at <= at < until]
        for wanted in step.expect:
            if any(wanted in text for text in heard):
                print(f"[OK]   {step.name}: heard {wanted!r}")
            else:
                failures.append(f"{step.name}: {wanted!r} not heard; heard {heard[-6:]!r}")
        for unwanted in step.forbid:
            spoken = [text for text in heard if unwanted in text]
            if spoken:
                failures.append(
                    f"{step.name}: {unwanted!r} heard after it should be gone: {spoken!r}"
                )
            else:
                print(f"[OK]   {step.name}: nothing naming {unwanted!r}")
        # Joined, because a reader breaks a long paragraph where it likes.
        whole = " ".join(" ".join(heard).split())
        for wanted in step.once:
            times = whole.count(wanted)
            if times == 1:
                print(f"[OK]   {step.name}: heard {wanted!r} once")
            else:
                failures.append(f"{step.name}: {wanted!r} heard {times} times, not once")
    return failures


# --- The run -----------------------------------------------------------------------------


def running(image: str) -> bool:
    got = subprocess.run(
        ["tasklist", "/FI", f"IMAGENAME eq {image}", "/NH"],
        capture_output=True,
        text=True,
        check=False,
    )
    return image.lower() in got.stdout.lower()


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def heard_since(log: Path, at: float) -> list[tuple[float, str]]:
    """What the log holds from `at` on; nothing while NVDA has not made it."""
    if not log.is_file():
        return []
    said = utterances(log.read_text(encoding="utf-8", errors="replace"), datetime.now())
    return [(when, text) for when, text in said if when >= at]


def wait_heard(log: Path, step: Step, wanted: str, limit: float) -> None:
    deadline = time.monotonic() + limit
    while time.monotonic() < deadline:
        if any(wanted in text for _, text in heard_since(log, step.at)):
            return
        time.sleep(0.5)
    raise Lost(f"NVDA did not announce {wanted!r} within {limit:.0f} seconds")


def open_document(
    steps: list[Step], name: str, page: str, binary: Path, pdf: Path, scratch: Path, log: Path
) -> subprocess.Popen[bytes]:
    """Starts tpdf on `pdf`, in front, and waits until NVDA has said `page`."""
    opening = Step(name, time.time(), expect=[page])
    steps.append(opening)
    app = subprocess.Popen(
        [str(binary), str(pdf)],
        env={**os.environ, "TPDF_SESSION_FILE": str(scratch / f"session-{len(steps)}.json")},
    )
    try:
        # A scheduled task can leave focus on Start. Give the app time to open
        # on its own, then raise only this process on an idle desktop.
        from desktop_quiet import wait_until_quiet
        from mark_check import raise_window

        ready = time.monotonic() + 5
        while not foreground_title().startswith("tpdf") and time.monotonic() < ready:
            time.sleep(0.1)
        if not foreground_title().startswith("tpdf"):
            reason = wait_until_quiet()
            if reason:
                raise Lost(reason)
            print("[INFO] Raising the test window for NVDA")
            raise_window(user32, app.pid)
            ensure_front()
        # A foreground window can still be loading. Sending the palette shortcut
        # then loses it, and the subsequent Enter can open the page's text editor.
        wait_heard(log, opening, page, 45)
        ensure_front()
    except BaseException:
        app.kill()
        raise
    return app


def close_app(app: subprocess.Popen[bytes]) -> None:
    ensure_front()
    press("alt", "f4")
    try:
        app.wait(timeout=8)
    except subprocess.TimeoutExpired:
        app.kill()


def run_command(words: str) -> None:
    """Runs the command the palette puts first for `words`."""
    ensure_front()
    press("ctrl", "k")
    time.sleep(2)
    type_text(words)
    time.sleep(2)
    ensure_front()
    press("enter")


def report_walk(steps: list[Step], binary: Path, scratch: Path, log: Path) -> float:
    """Redacts a copy that comes back not verified, and hears its report twice:
    once as the announcement, once by having NVDA read the window from the top."""
    pdf = scratch / f"report-{os.getpid()}-{int(time.time())}.pdf"
    shutil.copyfile(REPORT_PDF, pdf)
    app = open_document(steps, "open report", "Page 1 of 2", binary, pdf, scratch, log)
    try:
        steps.append(Step("mark", time.time()))
        press("ctrl", "f")
        time.sleep(2)
        type_text(REPORT_WORD)
        time.sleep(3)
        run_command("redact every search result")
        time.sleep(3)
        run_command("redact and save as")
        time.sleep(4)
        title = foreground_title()
        if not title.startswith("Redact and save as"):
            raise Lost(f"the foreground window is {title!r}, not the redaction's save dialog")
        type_text(str(scratch / REDACTED))
        time.sleep(1)
        # The announcement is one alert, so each part of it is heard once.
        report = Step("report", time.time(), once=REPORT)
        steps.append(report)
        press("enter")
        wait_heard(log, report, REPORT[0], 30)
        time.sleep(5)
        ensure_front()
        # The find field has the focus, so the first Escape is NVDA's own and goes to
        # browse mode. Then the top, and down through every line of the window.
        press("esc")
        time.sleep(1)
        press("ctrl", "home")
        time.sleep(2)
        steps.append(
            Step("read through", time.time(), once=FIND_SWITCHES + REPORT + REPORT_ACTIONS)
        )
        # A line at a time: with the silence synthesizer say all (Insert+Down)
        # stops after about ten lines. The tab strip follows the message.
        for _ in range(150):
            press("down")
            time.sleep(0.2)
            if any(REPORT_END in text for _, text in heard_since(log, steps[-1].at)):
                break
        else:
            raise Lost(f"150 lines down, and NVDA has not come to {REPORT_END!r}")
        ensure_front()
        end = time.time()
        close_app(app)
        return end
    finally:
        if app.poll() is None:
            app.kill()


def walk(
    binary: Path, pdf: Path, scratch: Path, only: str | None = None
) -> tuple[list[Step], float, Path]:
    """Runs NVDA and tpdf through the steps. Returns the steps, the end time and the log."""
    config = scratch / "nvda-config"
    config.mkdir()
    (config / "nvda.ini").write_text(NVDA_INI, encoding="utf-8")
    log = scratch / "nvda.log"
    # Through `start`, which is ShellExecute: the installed nvda.exe has
    # uiAccess, and CreateProcess refuses it with WinError 740.
    subprocess.run(
        [
            "cmd",
            "/c",
            "start",
            "",
            str(NVDA),
            "-m",
            f"--config-path={config}",
            f"--log-file={log}",
            "--log-level=12",
        ],
        check=True,
    )
    steps: list[Step] = []
    app: subprocess.Popen[bytes] | None = None
    try:
        time.sleep(10)
        if not running("nvda.exe"):
            raise Lost("NVDA did not start")
        if only == "report":
            return steps, report_walk(steps, binary, scratch, log), log
        app = open_document(steps, "open", "Page 1 of 8, printed as i", binary, pdf, scratch, log)

        steps.append(Step("palette", time.time(), expect=["Run a command"]))
        press("ctrl", "k")
        time.sleep(2)
        type_text("extract pages")
        time.sleep(2)
        ensure_front()
        steps.append(Step("question", time.time(), expect=["Extract pages: Pages, e.g. 1-3,5"]))
        press("enter")
        time.sleep(2.5)
        if "Edit|" not in focused():
            raise Lost(f"after Enter the focus is {focused()!r}, not the palette's field")

        steps.append(Step("preview", time.time(), expect=["Extract 2 pages · printed as 1–2"]))
        type_text("3-4")
        time.sleep(3)
        steps.append(
            Step("preview more", time.time(), expect=["Extract 3 pages · printed as 1–2, App-A"])
        )
        type_text(",7")
        time.sleep(3)
        ensure_front()
        steps.append(Step("page turn", time.time(), expect=["Page 2 of 8, printed as ii"]))
        press("pgdn")
        time.sleep(3)

        # Escape until the field has lost the focus: NVDA keeps the first, and
        # the palette leaves its question one level at a time.
        for _ in range(4):
            ensure_front()
            press("esc")
            time.sleep(1.5)
            if "Edit|" not in focused():
                break
        else:
            raise Lost("four presses of Escape did not leave the palette")
        steps.append(Step("cancel", time.time(), forbid=["Extract"]))
        time.sleep(4)

        # The palette again, so its speech is this step's and not the cancel's.
        steps.append(Step("reopen", time.time()))
        ensure_front()
        press("ctrl", "k")
        time.sleep(2)
        type_text("extract pages")
        time.sleep(2)
        ensure_front()
        press("enter")
        time.sleep(2.5)
        if "Edit|" not in focused():
            raise Lost(f"after Enter the focus is {focused()!r}, not the palette's field")
        steps.append(Step("printed typed", time.time(), expect=["Printed as ii: type 2"]))
        type_text("ii")
        time.sleep(3)
        press("ctrl", "a")
        type_text("3-4")
        time.sleep(2)
        steps.append(Step("save dialog", time.time()))
        press("enter")
        time.sleep(4)
        title = foreground_title()
        if not title.startswith("Extract pages"):
            raise Lost(f"after Enter the foreground window is {title!r}, not the save dialog")
        # The name field holds the suggested name, selected; a full path replaces it.
        type_text(str(scratch / EXTRACTED))
        time.sleep(1)
        steps.append(Step("extracted", time.time(), expect=[f"Wrote 2 pages to {EXTRACTED}."]))
        press("enter")
        time.sleep(6)
        ensure_front()
        steps.append(Step("closing", time.time()))
        close_app(app)
        end = time.time()
        if only is None:
            end = report_walk(steps, binary, scratch, log)
        return steps, end, log
    finally:
        if app is not None and app.poll() is None:
            app.kill()
        subprocess.run(["cmd", "/c", "start", "", str(NVDA), "-q"], check=False)
        time.sleep(4)


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("binary", nargs="?", type=Path, default=DEFAULT_BINARY)
    parser.add_argument(
        "--pdf",
        type=Path,
        default=DEFAULT_PDF,
        help="a document labelled i, ii, 1-4, App-A, App-B (the fixture)",
    )
    parser.add_argument("--keep", type=Path, help="keep the speech log and the copy in this folder")
    parser.add_argument(
        "--only", choices=("extract", "report"), help="one of the two walks; both when left out"
    )
    args = parser.parse_args()

    if sys.platform != "win32":
        print("[FAIL] NVDA runs on Windows only")
        return 2
    for path, what in (
        (NVDA, "NVDA (winget install NVAccess.NVDA)"),
        (args.binary, "the tpdf binary"),
        (args.pdf, "the fixture (scripts/ci_fixtures.py makes the testdata)"),
        (REPORT_PDF, "the report's fixture (scripts/ci_fixtures.py makes the testdata)"),
    ):
        if not path.is_file():
            print(f"[FAIL] {what} is not at {path}")
            return 2
    for image in ("nvda.exe", args.binary.name):
        if running(image):
            print(
                f"[FAIL] {image} is already running; quit it first, or its speech and "
                "its window are not this run's"
            )
            return 2

    scratch = Path(tempfile.mkdtemp(prefix="tpdf-nvda-"))
    try:
        # A path tpdf has never seen, so it opens on page 1.
        pdf = scratch / f"labels-{os.getpid()}-{int(time.time())}.pdf"
        shutil.copyfile(args.pdf, pdf)
        before = digest(pdf)
        try:
            steps, end, log = walk(args.binary.resolve(), pdf, scratch, args.only)
        except Lost as lost:
            print(f"[FAIL] the walk stopped: {lost}")
            return 2
        if not log.is_file():
            print("[FAIL] NVDA wrote no log, so nothing was heard")
            return 2
        said = utterances(log.read_text(encoding="utf-8", errors="replace"), datetime.now())
        if not said:
            print("[FAIL] the log holds no speech at level 12")
            return 2
        failures = judge(steps, said, end)
        if digest(pdf) != before:
            failures.append("the document changed on disk, and the walk only extracts from it")
        written = [name for walk, name in WRITES.items() if args.only in (None, walk)]
        failures += [f"no {name} was written" for name in written if not (scratch / name).is_file()]
        kept = f", the log kept in {args.keep / log.name}" if args.keep else ""
        print(f"[..]   {len(said)} utterances{kept}")
        for failure in failures:
            print(f"[FAIL] {failure}")
        checks = sum(len(step.expect) + len(step.forbid) + len(step.once) for step in steps)
        checks += 1 + len(written)
        if failures:
            print(f"[FAIL] {len(failures)} of {checks} checks failed")
            return 1
        print(f"[OK] all {checks} checks heard as expected")
        return 0
    finally:
        if args.keep:
            args.keep.mkdir(parents=True, exist_ok=True)
            for item in scratch.iterdir():
                if item.is_file():
                    shutil.copy2(item, args.keep / item.name)
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
