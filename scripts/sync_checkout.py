#!/usr/bin/env python3
"""Brings what a checkout installs or generates up to date with its commit.

`git pull` moves the tracked files and nothing else. Four things a build or a
gate run needs are gitignored and only change when someone runs a command:

- `node_modules`, from `package-lock.json` (`npm ci`);
- `vendor/pdfium`, from the pin in `fetch_pdfium.py`;
- `vendor/tessdata`, from `fetch_tessdata.py`, on Linux only: there the bundle
  names it as a resource and Tauri's build script refuses to build without it;
- the fixtures `ci_fixtures.py --signed --hostile` writes into `testdata/`.

A pull that changes one of these leaves the tree behind, and the gates then fail
in ways that look like defects in the code. On 2026-12-09 a fast-forward of 15
commits failed five: `format` and `deadcode` because Prettier and Pyright had
been added to `package.json`, `pyright` for the same reason, `pdfium` on a new
pin, and `hosted` on two new fixtures.

Each step is checked first and run only when its check fails, so running this
after every pull costs a few seconds when nothing moved. `--check` changes
nothing and exits 1 when any step is behind; the `checkout` gate runs it.

Usage:
    scripts/sync_checkout.py          # bring every step up to date
    scripts/sync_checkout.py --check  # report only
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPTS = ROOT / "scripts"


def packages_behind() -> str | None:
    """Why `node_modules` does not match `package-lock.json`, or None if it does.

    Read from npm's own record of what it installed, `node_modules/.package-lock.json`,
    rather than by asking npm: `npm ls` takes seconds and reports extraneous
    packages too. An optional package may be absent, because the lockfile lists
    every platform's binaries and only this one's are installed.
    """
    lock_path = ROOT / "package-lock.json"
    installed_path = ROOT / "node_modules" / ".package-lock.json"
    if not installed_path.is_file():
        return "node_modules has no record of an install"
    wanted = json.loads(lock_path.read_text(encoding="utf-8")).get("packages", {})
    have = json.loads(installed_path.read_text(encoding="utf-8")).get("packages", {})
    for key, entry in wanted.items():
        if not key or entry.get("optional"):
            continue
        got = have.get(key)
        if got is None:
            return f"{key} is not installed"
        if got.get("version") != entry.get("version"):
            return f"{key} is {got.get('version')}, the lockfile wants {entry.get('version')}"
    return None


def quiet(argv: list[str]) -> bool:
    """Runs a check command with its output kept back; True when it exits 0."""
    done = subprocess.run(argv, cwd=ROOT, capture_output=True, check=False)
    return done.returncode == 0


def python(script: str, *args: str) -> list[str]:
    return [sys.executable, str(SCRIPTS / script), *args]


def npm() -> str:
    found = shutil.which("npm")
    if not found:
        raise SystemExit("[FAIL] npm is not on PATH")
    return found


def uv() -> str:
    found = shutil.which("uv")
    if not found:
        raise SystemExit("[FAIL] uv is not on PATH; the fixtures need it (BUILD.md)")
    return found


@dataclass(frozen=True)
class Step:
    """One gitignored thing: how to tell it is current, and how to make it so."""

    name: str
    #: None when current, else the reason it is not.
    behind: Callable[[], str | None]
    fix: Callable[[], list[str]]


def check_command(argv: list[str], reason: str) -> Callable[[], str | None]:
    return lambda: None if quiet(argv) else reason


FIXTURE_FLAGS = ("--signed", "--hostile")

STEPS = [
    Step("packages", packages_behind, lambda: [npm(), "ci"]),
    Step(
        "pdfium",
        check_command(python("fetch_pdfium.py", "--check"), "not the pinned build"),
        lambda: python("fetch_pdfium.py"),
    ),
    *(
        [
            Step(
                "tessdata",
                check_command(python("fetch_tessdata.py", "--check"), "not the pinned data"),
                lambda: python("fetch_tessdata.py"),
            )
        ]
        if sys.platform.startswith("linux")
        else []
    ),
    Step(
        "fixtures",
        check_command(
            python("ci_fixtures.py", "--check", *FIXTURE_FLAGS),
            "a fixture CI generates is missing",
        ),
        # Through uv, because the signed fixtures need pyHanko and the Python
        # that runs this script may have none (BUILD.md, *A scratch copy*).
        lambda: [
            uv(),
            "run",
            "--no-project",
            "--with-requirements",
            str(SCRIPTS / "fixture-tools.txt"),
            "python",
            "-u",
            str(SCRIPTS / "ci_fixtures.py"),
            *FIXTURE_FLAGS,
        ],
    ),
]


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n", 1)[0])
    parser.add_argument("--check", action="store_true", help="report only; change nothing")
    args = parser.parse_args()

    failed = 0
    for step in STEPS:
        reason = step.behind()
        if reason is None:
            print(f"[OK]    {step.name}", flush=True)
            continue
        if args.check:
            print(f"[STALE] {step.name}: {reason}", flush=True)
            failed += 1
            continue
        argv = step.fix()
        print(f"[..]    {step.name}: {reason}; running {Path(argv[0]).name} ...", flush=True)
        code = subprocess.run(argv, cwd=ROOT, check=False).returncode
        # Checked again rather than trusting the exit code: a fix that exits 0
        # and leaves the step behind is the case this script exists to catch.
        after = step.behind()
        if code == 0 and after is None:
            print(f"[OK]    {step.name}: brought up to date", flush=True)
        else:
            still = f"; still {after}" if after else ""
            print(f"[FAIL]  {step.name}: exit {code}{still}", flush=True)
            failed += 1

    if failed and args.check:
        print("\nRun scripts/sync_checkout.py to bring these up to date.")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
