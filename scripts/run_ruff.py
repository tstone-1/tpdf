#!/usr/bin/env python3
"""Runs the pinned Ruff over every Python file in the tree: the `ruff` gate.

    python3 scripts/run_ruff.py            # check: lint, then format --check
    python3 scripts/run_ruff.py --write    # apply the safe fixes and the formatter
    python3 scripts/run_ruff.py --self-test

WHY A SCRIPT AND NOT `ruff check .` IN THE GATE LIST. Two releases of a
formatter disagree about layout, so "is this file formatted" has an answer only
for one version. The version is the `ruff==` line of `scripts/fixture-tools.txt`,
the file a gates job installs from, and this script refuses any other: a newer
ruff on a developer's PATH would otherwise reformat files the runner then calls
unformatted, or pass a rule the runner fails.

WHERE THE PINNED RUFF COMES FROM, in order:

  1. the interpreter running this script, when `python -m ruff` there is the
     pinned version. That is a runner, which installed the requirements file.
  2. `uv tool run ruff@<pin>`, when `uv` is on PATH. That is a developer's
     machine, where the system Python refuses a `pip install`.

Neither is a failure with the command that fixes it, never a skip: a gate that
passes because its tool is missing has checked nothing.

Both halves always run, so one run reports a lint finding and an unformatted
file together. The configuration is `ruff.toml` at the repository root.

THE EXECUTABLE BIT, READ FROM GIT. Ruff's EXE001 and EXE002 compare a shebang
with the file system's executable bit, and NTFS has none, so on Windows both
rules are silent. `scripts/sync_checkout.py` went in from Windows as 100644
with a shebang, and only the three POSIX CI jobs failed (26.12.2). This script
therefore also compares each tracked `.py` file's shebang with the mode git
records, which is what a POSIX checkout gets, on every platform.
"""

import argparse
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PIN_FILE = ROOT / "scripts" / "fixture-tools.txt"


def pinned(text: str) -> str:
    """Returns the version of the one `ruff==` line, or raises ValueError."""
    found = re.findall(r"^ruff==(\S+)$", text, flags=re.MULTILINE)
    if len(found) != 1:
        raise ValueError(f"expected one 'ruff==<version>' line, found {len(found)}")
    return found[0]


def version_of(output: str) -> str:
    """Returns the version in `ruff --version` output ('ruff 0.17.6'), or ''."""
    match = re.fullmatch(r"ruff (\S+)", output.strip())
    return match.group(1) if match else ""


def ruff(pin: str) -> "list[str] | None":
    """Returns the argv prefix that runs ruff at `pin`, or None."""
    module = [sys.executable, "-m", "ruff"]
    probe = subprocess.run([*module, "--version"], capture_output=True, text=True, check=False)
    if probe.returncode == 0 and version_of(probe.stdout) == pin:
        return module
    uv = shutil.which("uv")
    if uv:
        return [uv, "tool", "run", f"ruff@{pin}"]
    return None


def mode_findings(entries: "list[tuple[str, str, bytes]]") -> "list[str]":
    """Returns a line per (git mode, path, first two bytes) whose shebang and mode disagree."""
    found = []
    for mode, path, head in entries:
        shebang = head == b"#!"
        if shebang and mode != "100755":
            found.append(
                f"{path}: has a shebang but git records {mode}; run git update-index --chmod=+x {path}"
            )
        elif not shebang and mode == "100755":
            found.append(
                f"{path}: git records 100755 but it has no shebang; run git update-index --chmod=-x {path}"
            )
    return found


def tracked_modes() -> "list[tuple[str, str, bytes]]":
    """Returns (git mode, path, first two bytes) for every tracked `.py` file on disk."""
    listing = subprocess.run(
        ["git", "ls-files", "-s", "-z", "--", "*.py"],
        cwd=ROOT,
        capture_output=True,
        check=True,
    ).stdout.decode("utf-8")
    entries = []
    for record in filter(None, listing.split("\0")):
        meta, path = record.split("\t", 1)
        file = ROOT / path
        if file.is_file():
            with file.open("rb") as handle:
                entries.append((meta.split()[0], path, handle.read(2)))
    return entries


def self_test() -> int:
    """Proves the parsers and the mode check refuse what they must."""
    wrong = []
    if mode_findings([("100755", "a.py", b"#!"), ("100644", "b.py", b'""')]):
        wrong.append("a mode that matches its shebang is reported")
    if len(mode_findings([("100644", "a.py", b"#!")])) != 1:
        wrong.append("a shebang without the executable bit is accepted")
    if len(mode_findings([("100755", "a.py", b"im")])) != 1:
        wrong.append("the executable bit without a shebang is accepted")
    if pinned("a==1\nruff==0.17.6\nb==2\n") != "0.17.6":
        wrong.append("a pinned version is not read")
    for text, why in (
        ("a==1\n", "a file with no ruff line"),
        ("ruff==1\nruff==2\n", "a file with two ruff lines"),
        ("# ruff==1\n", "a ruff line inside a comment"),
        ("ruff>=1\n", "a range instead of a pin"),
    ):
        try:
            pinned(text)
        except ValueError:
            continue
        wrong.append(f"{why} is accepted")
    if version_of("ruff 0.17.6\n") != "0.17.6":
        wrong.append("ruff's version line is not read")
    if version_of("No module named ruff") != "":
        wrong.append("an error message is read as a version")
    for line in wrong:
        print(f"[FAIL] self-test: {line}")
    if not wrong:
        print("[OK] self-test passed", flush=True)
    return 1 if wrong else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--write", action="store_true", help="apply fixes and the formatter")
    parser.add_argument("--self-test", action="store_true", help="test this script's parsers")
    args = parser.parse_args()
    # The gate runs it too: a parser that reads a range as a pin is otherwise
    # found only by whoever asks for the self-test.
    broken = self_test()
    if broken or args.self_test:
        return broken

    try:
        pin = pinned(PIN_FILE.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        print(f"[FAIL] {PIN_FILE.relative_to(ROOT)}: {error}")
        return 1
    prefix = ruff(pin)
    if prefix is None:
        print(
            f"[FAIL] ruff {pin} is not available: `{Path(sys.executable).name} -m ruff` is absent "
            "or another version, and `uv` is not on PATH.\n"
            f"       Install uv, or run: python -m pip install -r {PIN_FILE.relative_to(ROOT)}"
        )
        return 1

    if args.write:
        steps = [["check", "--fix"], ["format"]]
    else:
        steps = [["check"], ["format", "--check"]]
    entries = tracked_modes()
    if not entries:
        print("[FAIL] git ls-files listed no tracked .py file, so the mode check covered nothing")
        return 1
    modes = mode_findings(entries)
    for line in modes:
        print(f"[FAIL] {line}")
    failed = False
    for step in steps:
        done = subprocess.run([*prefix, *step, str(ROOT)], cwd=ROOT, check=False)
        failed = failed or done.returncode != 0
    if failed and not args.write:
        print("\n[FAIL] `python3 scripts/run_ruff.py --write` formats and applies the safe fixes")
    return 1 if failed or modes else 0


if __name__ == "__main__":
    sys.exit(main())
