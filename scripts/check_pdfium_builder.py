#!/usr/bin/env python3
"""Says which builder and which test counts a PDFium candidate needs.

    scripts/check_pdfium_builder.py --self-test
    scripts/check_pdfium_builder.py --version V --pdfium COMMIT [--pins FILE] [--output FILE]

WHY THIS EXISTS. `audit.yml` proposes a new PDFium version and commit when the
pin falls behind, and `pdfium.yml` builds that candidate. Until 2026-12-10 the
candidate kept every other pin, among them the builder (`bblanchon/pdfium-binaries`,
whose patches and licence collector the build uses) and the upstream text test
counts. Both belong to the old branch. Three branch moves in a row failed for that:
8103 on `mac/build.patch`, 8127 in the builder's licence step, 8195 on
`public_headers.patch`, each after the runners had synced the source, and 8195
would have failed next on its four new text tests, after the full compile. The
first and the last of these cost seconds to see in advance; this script sees them.

WHAT IT DOES. It fetches the proposed PDFium commit, the pinned one, and the
revision of Chromium's `build` tree that the proposed DEPS names, and then:

  1. Tries the builder's newest commit, then the pinned builder, with
     `git apply --check` for every patch `build_pdfium.py` applies, on every
     platform. The first builder whose patches all apply is proposed. The
     newest is tried first because the supplier follows PDFium's tree: 8127's
     licence step failed with a builder whose patches still applied, and only
     a newer builder knew the new paths. A builder no patch accepts is exit 1.
  2. Counts the `FPDFTextEmbedderTest` cases in both commits and proposes the
     pinned counts moved by the difference, on every platform alike. A test
     upstream disables on one platform changes that platform's count without
     changing the source count; the build then says what it ran.

With `--output`, it appends `builder=` and `text_tests=` to that file (the
second as `platform=count,...`), which `audit.yml` hands to `pdfium.yml`.
Nothing here changes the pin of the repository.

WHAT THE ANSWER MEANS. Exit 0 with a proposal; exit 1 when no builder applies;
exit 2 when a source did not answer or answered in a shape this does not read,
and then nothing is written to `--output`, so the candidate keeps the pinned
builder and the issue says the check did not answer.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

from build_pdfium import BUILD_PATCHES, PLATFORM_BUILD_PATCHES, SOURCE_PATCHES

ROOT = Path(__file__).resolve().parent.parent
PINS = ROOT / "scripts" / "pdfium_build.json"
PDFIUM_GIT = "https://pdfium.googlesource.com/pdfium"
BUILD_GIT = "https://chromium.googlesource.com/chromium/src/build.git"
BUILDER_GIT = "https://github.com/bblanchon/pdfium-binaries.git"
TEXT_TESTS = "fpdfsdk/fpdf_text_embeddertest.cpp"
COMMIT = re.compile(r"[0-9a-f]{40}")


class Unanswered(Exception):
    """A source did not answer, or not in a shape this reads."""


def build_revision(deps: str) -> str:
    """The revision of Chromium's `build` tree that a PDFium DEPS file names."""
    found = re.findall(r"""^\s*'build_revision':\s*'([0-9a-f]{40})',\s*$""", deps, re.MULTILINE)
    if len(found) != 1:
        raise Unanswered(f"DEPS names 'build_revision' {len(found)} times, not once")
    return found[0]


def text_test_cases(source: str) -> int:
    """How many `FPDFTextEmbedderTest` cases a test source defines."""
    count = len(re.findall(r"\bTEST_F\(\s*FPDFTextEmbedderTest\s*,", source))
    if count == 0:
        raise Unanswered(f"{TEXT_TESTS} defines no FPDFTextEmbedderTest case")
    return count


def moved_counts(pinned: object, old_cases: int, new_cases: int) -> dict[str, int]:
    """The pinned per-platform counts, each moved by the change in cases."""
    if not isinstance(pinned, dict) or not pinned:
        raise Unanswered("the pin names no upstream_text_tests")
    moved = {}
    for platform, count in pinned.items():
        if not isinstance(count, int) or count + new_cases - old_cases <= 0:
            raise Unanswered(f"the pinned count {count!r} for {platform} cannot be moved")
        moved[platform] = count + new_cases - old_cases
    return moved


def encoded(counts: dict[str, int]) -> str:
    """`platform=count,...`, the form `pdfium.yml` takes as one input."""
    return ",".join(f"{platform}={count}" for platform, count in counts.items())


def chosen(candidates: list[str], failures) -> tuple[str | None, dict[str, list[str]]]:
    """The first candidate builder none of whose patches fail, with what failed.

    `failures(builder)` returns the patches that did not apply at that builder.
    """
    report = {}
    for builder in dict.fromkeys(candidates):
        failed = failures(builder)
        report[builder] = failed
        if not failed:
            return builder, report
    return None, report


def patches() -> list[tuple[str, str]]:
    """Every patch any platform applies, with `source` or `build` for its tree."""
    found = [(name, "source") for name in SOURCE_PATCHES]
    found += [(name, "build") for name in BUILD_PATCHES]
    found += [(name, "build") for name in sorted(PLATFORM_BUILD_PATCHES.values())]
    return found


def git(*args: str, cwd: Path, check: bool = True) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(
        ["git", *args],
        check=False,
        cwd=cwd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=1800,
    )
    if check and result.returncode != 0:
        raise Unanswered(f"git {' '.join(args[:2])} failed: {result.stderr.strip()[:300]}")
    return result


def fetched(url: str, commit: str, directory: Path) -> Path:
    """`directory`, a repository holding `commit` of `url` checked out."""
    directory.mkdir(parents=True, exist_ok=True)
    git("init", "-q", cwd=directory)
    git("fetch", "-q", "--depth", "1", url, commit, cwd=directory)
    git("checkout", "-q", "--detach", commit, cwd=directory)
    return directory


def self_test() -> int:
    """The reading and the choice, on inputs written out here."""
    deps = "vars = {\n  'build_revision': '" + "c" * 40 + "',\n  'other_revision': 'x',\n}\n"
    tests = "TEST_F(FPDFTextEmbedderTest, A) {}\nTEST_F(FPDFTextEmbedderTest,\n       B) {}\n"
    tests += "TEST_F(FPDFTextEmbedderTestOther, C) {}\nTEST_F(OtherTest, D) {}\n"
    pinned = {"mac-arm64": 64, "win-x64": 63}
    fails = {"new": [], "old": ["public_headers.patch"]}
    names = [name for name, _ in patches()]
    cases = [
        ("DEPS's build revision is read", build_revision(deps) == "c" * 40),
        (
            "a case split over two lines is counted, other fixtures are not",
            text_test_cases(tests) == 2,
        ),
        (
            "four new cases move every platform by four",
            moved_counts(pinned, 64, 68) == {"mac-arm64": 68, "win-x64": 67},
        ),
        ("an unchanged source keeps the pinned counts", moved_counts(pinned, 64, 64) == pinned),
        ("counts are written as one input", encoded({"a": 1, "b": 2}) == "a=1,b=2"),
        (
            "the newest builder is taken when its patches apply",
            chosen(["new", "old"], lambda b: fails[b])[0] == "new",
        ),
        (
            "the pinned builder is taken when only its patches apply",
            chosen(["new", "old"], lambda b: [] if b == "old" else ["mac/build.patch"])
            == ("old", {"new": ["mac/build.patch"], "old": []}),
        ),
        (
            "no builder is taken when every one has a patch that fails",
            chosen(["old"], lambda b: fails[b]) == (None, {"old": ["public_headers.patch"]}),
        ),
        (
            "a builder named twice is tried once",
            len(chosen(["old", "old"], lambda b: fails[b])[1]) == 1,
        ),
        (
            "every patch the build applies is checked",
            set(names)
            == set(SOURCE_PATCHES) | set(BUILD_PATCHES) | set(PLATFORM_BUILD_PATCHES.values()),
        ),
    ]
    refusals: list[tuple[str, Callable[[], object]]] = [
        ("a DEPS without a build revision is not read", lambda: build_revision("vars = {}\n")),
        ("a DEPS naming it twice is not read", lambda: build_revision(deps + deps)),
        (
            "a test file without the fixture is not read",
            lambda: text_test_cases("TEST_F(OtherTest, A) {}\n"),
        ),
        ("a pin with no counts is not moved", lambda: moved_counts({}, 1, 2)),
        ("a count moved below one is refused", lambda: moved_counts({"a": 1}, 5, 1)),
        ("a count that is not a number is refused", lambda: moved_counts({"a": "64"}, 1, 1)),
    ]
    for name, reader in refusals:
        try:
            reader()
            cases.append((name, False))
        except Unanswered:
            cases.append((name, True))
    for name, ok in cases:
        print(f"[{'OK' if ok else 'FAIL'}] {name}")
    return 0 if all(ok for _, ok in cases) else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("--self-test", action="store_true", help="check the reading, offline")
    parser.add_argument(
        "--pins", type=Path, default=PINS, help="read this file, not the repository's"
    )
    parser.add_argument("--version", help="the proposed <branch>-tpdf.<n>")
    parser.add_argument("--pdfium", help="the proposed PDFium commit, 40 digits")
    parser.add_argument("--output", type=Path, help="append builder= and text_tests= to this file")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not (
        args.version
        and re.fullmatch(r"\d+-tpdf\.\d+", args.version)
        and args.pdfium
        and COMMIT.fullmatch(args.pdfium)
    ):
        parser.error("--version <branch>-tpdf.<n> and --pdfium <40-digit commit> are needed")
    try:
        pins = json.loads(args.pins.read_text(encoding="utf-8"))
        old, builder = str(pins.get("pdfium", "")), str(pins.get("builder", ""))
        if not (COMMIT.fullmatch(old) and COMMIT.fullmatch(builder)):
            raise Unanswered(f"{args.pins.name} names no 40-digit pdfium and builder commits")
        with tempfile.TemporaryDirectory(prefix="pdfium-builder-") as scratch:
            work = Path(scratch)
            source = fetched(PDFIUM_GIT, args.pdfium, work / "pdfium")
            new_cases = text_test_cases((source / TEXT_TESTS).read_text(encoding="utf-8"))
            git("fetch", "-q", "--depth", "1", PDFIUM_GIT, old, cwd=source)
            old_cases = text_test_cases(git("show", f"{old}:{TEXT_TESTS}", cwd=source).stdout)
            revision = build_revision((source / "DEPS").read_text(encoding="utf-8"))
            build = fetched(BUILD_GIT, revision, work / "build")
            supplier = work / "builder"
            git("clone", "-q", BUILDER_GIT, str(supplier), cwd=work)
            newest = git("rev-parse", "HEAD", cwd=supplier).stdout.strip()

            def failures(candidate: str) -> list[str]:
                git("checkout", "-q", "--detach", candidate, cwd=supplier)
                failed = []
                for name, tree in patches():
                    patch = supplier / "patches" / name
                    if not patch.is_file():
                        failed.append(f"{name} (missing)")
                        continue
                    checkout = source if tree == "source" else build
                    if git("apply", "--check", str(patch), cwd=checkout, check=False).returncode:
                        failed.append(name)
                return failed

            picked, report = chosen([newest, builder], failures)
        counts = moved_counts(pins.get("upstream_text_tests"), old_cases, new_cases)
    except (Unanswered, OSError, ValueError, subprocess.TimeoutExpired) as error:
        print(f"[FAIL] could not check the builder for {args.version}: {error}")
        return 2
    for candidate, failed in report.items():
        role = "newest" if candidate == newest else "pinned"
        verdict = "every patch applies" if not failed else "does not apply: " + ", ".join(failed)
        print(f"       builder {candidate[:12]} ({role}): {verdict}")
    print(f"       text tests: {old_cases} cases at {old[:12]}, {new_cases} at {args.pdfium[:12]}")
    if picked is None:
        print(f"[FAIL] no builder applies its patches to {args.version} at {args.pdfium[:12]}")
        return 1
    if args.output:
        with args.output.open("a", encoding="utf-8") as out:
            out.write(f"builder={picked}\ntext_tests={encoded(counts)}\n")
    print(f"[OK] build {args.version} with builder {picked[:12]} and text tests {encoded(counts)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
