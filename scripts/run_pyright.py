#!/usr/bin/env python3
"""Type-checks the Python files with Pyright, once for each platform: the `pyright` gate.

    python3 scripts/run_pyright.py
    python3 scripts/run_pyright.py --self-test

WHY ONCE FOR EACH PLATFORM. Pyright reads `sys.platform` tests and checks only
the branch of the platform it is told it runs on. One run on a Mac therefore
never reads the Windows branch of a harness, and the gates on one machine say
nothing about the code the other two runners execute. Three runs read all of
it from any machine.

A FILE FOR ONE PLATFORM. A script that only ever runs on Windows calls
`ctypes.WinError` without a test round it, and that is an error on the other
two. `ONLY` names such a file with its platform, and the other runs' findings
in it are dropped. A file that runs on several platforms tests `sys.platform`
instead, in the form Pyright narrows on: `sys.platform == "win32"`.

THIRD-PARTY IMPORTS. The fixture generators import pypdf, fontTools, pyHanko
and others that are present only where fixtures are generated. Which of them
the checking interpreter happens to have would decide what Pyright can see, so
a runner with pyHanko installed and a developer's machine without it would
report different findings. Every run therefore points Pyright at a new, empty
virtual environment: no third-party package resolves anywhere, and what comes
from one is unknown to the checker. `THIRD_PARTY` names the packages whose
unresolved import is expected. Any other unresolved import is a finding, which
is what catches a misspelt neighbour.

Both tables are held in both directions: an entry that matches nothing fails
the gate, so neither can keep a name whose reason has gone.

The configuration is `pyrightconfig.json`; Pyright itself is the npm package
`package-lock.json` pins, run through `npm run pyright`.
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

#: The values of `--pythonplatform`, one run each.
PLATFORMS = ("Darwin", "Windows", "Linux")

#: Files that run on one platform only, and are checked only as that one.
ONLY: dict[str, str] = {
    "api/python/test_linux_signing.py": "Linux",
    "scripts/explorer_check.py": "Windows",
    "scripts/installed_check.py": "Windows",
    "scripts/mac_check_app.py": "Darwin",
    "scripts/nvda_check.py": "Windows",
    "scripts/update_check.py": "Windows",
    "scripts/update_edit_check.py": "Windows",
    "scripts/webview_env_check.py": "Windows",
    "scripts/webview_lost_check.py": "Windows",
    "scripts/win_modules.py": "Windows",
    "scripts/win_worker_exit.py": "Windows",
}

#: Top-level packages that are not installed where the gates run.
THIRD_PARTY = frozenset(
    {
        "PIL",
        "arabic_reshaper",
        "asn1crypto",
        "cryptography",
        "fontTools",
        "matplotlib",
        "pdfminer",
        "pdfplumber",
        "pikepdf",
        "pypdf",
        "pypdfium2",
        "pyhanko",
        "pyhanko_certvalidator",
        "reportlab",
        "websocket",
    }
)

Finding = tuple[str, int, str, str]


def unresolved(diagnostic: dict) -> str:
    """Returns the top-level package of an unresolved import, or ''."""
    if diagnostic.get("rule") != "reportMissingImports":
        return ""
    parts = diagnostic["message"].split('"')
    return parts[1].split(".")[0] if len(parts) > 2 else ""


def findings(
    report: dict, platform: str, only: dict[str, str], third_party: frozenset[str]
) -> tuple[list[Finding], set[str], set[str]]:
    """Returns one run's errors that count, and which table entries it met.

    A finding is (file, line, rule, first line of the message). The two sets
    are the `only` files and the `third_party` packages this run saw, for the
    check that no entry is stale.
    """
    kept: list[Finding] = []
    files: set[str] = set()
    packages: set[str] = set()
    for diagnostic in report["generalDiagnostics"]:
        if diagnostic["severity"] != "error":
            continue
        path = Path(diagnostic["file"])
        name = path.relative_to(ROOT).as_posix() if path.is_absolute() else path.as_posix()
        if name in only:
            files.add(name)
            if only[name] != platform:
                continue
        package = unresolved(diagnostic)
        if package in third_party:
            packages.add(package)
            continue
        line = diagnostic["range"]["start"]["line"] + 1
        message = diagnostic["message"].splitlines()[0]
        kept.append((name, line, diagnostic.get("rule", ""), message))
    return kept, files, packages


def self_test() -> int:
    """Proves the filter drops what the tables name and nothing else."""

    def error(file: str, rule: str, message: str) -> dict:
        return {
            "file": str(ROOT / file),
            "severity": "error",
            "rule": rule,
            "message": message,
            "range": {"start": {"line": 4}},
        }

    report = {
        "generalDiagnostics": [
            error("scripts/a.py", "reportMissingImports", 'Import "pypdf.generic" could not be'),
            error("scripts/a.py", "reportMissingImports", 'Import "tabs_chek" could not be'),
            error("scripts/win.py", "reportAttributeAccessIssue", '"WinError" is not known'),
            error("scripts/a.py", "reportOptionalMemberAccess", '"x" is not known\n  detail'),
            {**error("scripts/a.py", "reportX", "only a warning"), "severity": "warning"},
        ]
    }
    only = {"scripts/win.py": "Windows"}
    third = frozenset({"pypdf"})
    mac, mac_files, mac_packages = findings(report, "Darwin", only, third)
    win, _, _ = findings(report, "Windows", only, third)
    wrong = []
    if [f[3] for f in mac] != ['Import "tabs_chek" could not be', '"x" is not known']:
        wrong.append(f"the Mac run keeps {[f[3] for f in mac]}")
    if mac and mac[0][1] != 5:
        wrong.append("a line number is not counted from 1")
    if ("scripts/win.py", 5, "reportAttributeAccessIssue", '"WinError" is not known') not in win:
        wrong.append("a Windows file's finding is dropped from the Windows run")
    if mac_files != {"scripts/win.py"} or mac_packages != {"pypdf"}:
        wrong.append("a table entry that was met is not recorded")
    if len(findings(report, "Darwin", {}, frozenset())[0]) != 4:
        wrong.append("with empty tables an error is dropped")
    for line in wrong:
        print(f"[FAIL] self-test: {line}")
    if not wrong:
        print("[OK] self-test passed", flush=True)
    return 1 if wrong else 0


def run(platform: str, interpreter: Path) -> dict | None:
    """Runs Pyright as `platform` and returns its report, or None."""
    npm = shutil.which("npm") or "npm"
    done = subprocess.run(
        [
            npm,
            "run",
            "--silent",
            "pyright",
            "--",
            "--pythonplatform",
            platform,
            "--pythonpath",
            str(interpreter),
            "--outputjson",
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    # 0 is no error and 1 is errors found; anything else is Pyright failing.
    if done.returncode not in (0, 1):
        print(f"[FAIL] pyright as {platform} exited {done.returncode}:\n{done.stderr.strip()}")
        return None
    try:
        return json.loads(done.stdout)
    except json.JSONDecodeError:
        print(f"[FAIL] pyright as {platform} printed no report:\n{done.stdout[:400]}")
        return None


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--self-test", action="store_true", help="test this script's filter")
    args = parser.parse_args()
    broken = self_test()
    if broken or args.self_test:
        return broken

    missing = sorted(name for name in ONLY if not (ROOT / name).is_file())
    for name in missing:
        print(f"[FAIL] ONLY names {name}, which is not a file")
    failed = bool(missing)

    met_files: set[str] = set()
    met_packages: set[str] = set()
    where: dict[Finding, list[str]] = {}
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([sys.executable, "-m", "venv", "--without-pip", folder], check=True)
        bin_folder = "Scripts" if sys.platform == "win32" else "bin"
        interpreter = Path(folder) / bin_folder / "python"
        for platform in PLATFORMS:
            report = run(platform, interpreter)
            if report is None:
                return 1
            analyzed = report["summary"]["filesAnalyzed"]
            if not analyzed:
                print(f"[FAIL] pyright as {platform} analyzed no file")
                return 1
            kept, files, packages = findings(report, platform, ONLY, THIRD_PARTY)
            met_files |= files
            met_packages |= packages
            # A set first: Pyright reports one line twice when two of its
            # checks agree about it.
            for finding in sorted(set(kept)):
                where.setdefault(finding, []).append(platform)
            print(f"[INFO] as {platform}: {analyzed} files, {len(kept)} finding(s)", flush=True)

    for (name, line, rule, message), platforms in sorted(where.items()):
        seen = "" if len(platforms) == len(PLATFORMS) else f" (as {', '.join(platforms)})"
        print(f"{name}:{line}: {message} [{rule}]{seen}")
    failed = failed or bool(where)

    # A file in ONLY with no finding on another platform needs no entry, and a
    # package nothing imports any more needs none either.
    for name in sorted(set(ONLY) - met_files - set(missing)):
        print(f"[FAIL] ONLY names {name}, which has no finding as another platform")
        failed = True
    for package in sorted(THIRD_PARTY - met_packages):
        print(f"[FAIL] THIRD_PARTY names {package}, which no file imports")
        failed = True

    if failed:
        print(f"\n[FAIL] {len(where)} finding(s)")
        return 1
    print("[OK] no finding as any of " + ", ".join(PLATFORMS))
    return 0


if __name__ == "__main__":
    sys.exit(main())
