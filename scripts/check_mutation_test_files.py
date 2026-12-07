#!/usr/bin/env python3
"""Refuses a front-end mutation that cannot go red, before anything is mutated.

SINCE 2026-10-04 `TEST_FILES` is every suite on disk that `UNMUTATED` does not
name, so the omission this was written for can no longer be made by forgetting
an edit. What is left for it: a mutation naming a test in an excluded suite, a
suite vitest collects nothing from, a suite that runs with no mutation aimed at
it, and the tables being empty. The account below is of the list as it was.

WHY THIS EXISTS. `mutate_frontend.py` runs `vitest` over `TEST_FILES`, a
hand-kept list, and every mutation names a test that must go red. A suite absent
from that list still resolves as a name on disk -- it simply never runs -- so a
mutation aimed at it can only report SURVIVED, which reads as a gap in the tests
rather than a mistake in the harness. The harness therefore refuses to start when
a mutation names a test its own control run did not see, and that guard has
worked: twelve times between 2026-08-17 and 2026-08-23 the list was forgotten,
twelve times the refusal is what said so, and no mutation has ever reported a
false SURVIVED for this reason.

What the guard cannot do is answer early. It runs after a full control pass, so
each catch costs a run that had already started, and on 2026-08-23 that was seven
mutations refused while a release was being cut. This asks the same question in
about six seconds, against the same source of names, before a byte is edited.

WHAT IS CHECKED, both directions:

  1. Every mutation's `expect` names a test defined in a file `TEST_FILES` runs.
     Same rule as the harness -- `expect` is a substring of a resolved
     `describe > test` name -- and the names come from vitest's own collection
     rather than from a regex over the sources, so there is no second parser to
     drift. That matters: a name built in a loop (`... at ${turns} turns`) is not
     a literal anywhere on disk, and a static scan reports three false failures.

  2. Every test file vitest collects is either in `TEST_FILES` or in `UNMUTATED`
     with a reason. A suite that is neither is invisible: nothing runs it and
     nothing says so. Since `TEST_FILES` is derived from the same glob as
     vitest's `include`, the set difference alone can only fire when the two
     globs part; the half that can fail on an ordinary day is 3.

  3. Every suite in `TEST_FILES` has at least one mutation whose `expect`
     matches a test in it. Being listed only means the suite RUNS under
     mutation; a listed suite no row names is run on every mutation and can
     never be the one that goes red, so it is in neither table in the sense
     that matters. The remedy is a row aimed at its module, or an `UNMUTATED`
     entry saying why none is. The count this gate prints is this measurement,
     not the length of `TEST_FILES`.

WHAT IS REFUSED rather than reported, because each of these reads exactly like a
clean run: a collection that came back empty, an empty `MUTATIONS` or
`TEST_FILES`, a `TEST_FILES` entry vitest did not collect (it names a file that
runs nothing -- which is what a clobbered or renamed suite looks like), the same
file in both tables, and the same file listed twice in `TEST_FILES`.

An `UNMUTATED` entry naming a file vitest did not collect is a `[WARN]`, not a
failure, following the exemption tables in `check_webview_sinks.py` and
`check_viewer_wiring.py`: an allowlist entry naming something that no longer
exists is how an allowlist rots into a blanket permission, and it has to be
visible without being fatal.

WHAT IS NOT CHECKED. Whether a mutation is aimed at the *right* test, whether the
assertion it expects is any good, and anything at all about `mutate_rust.py` or
`mutate_viewer.py` -- those have their own name guards and their own runners.

⚠ `vitest list --json` takes an OPTIONAL PATH. `--json <file>` writes there
instead of to stdout, so a positional argument after it is a destination, never a
filter: `vitest list --json src/lib/text.test.ts` silently overwrites that test
file with the listing. It cost a tracked file here on 2026-08-24 (recovered from
git, which was the only witness). Collect everything and filter in Python, which
is what this does, and never put a path after `--json`.

Usage: scripts/check_mutation_test_files.py
"""

from __future__ import annotations

import importlib.machinery
import importlib.util
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

#: The harness whose two tables this gate reads.
HARNESS = "scripts/mutate_frontend.py"

#: The most lines one harness file may hold.
#:
#: On 2026-10-15 `mutate_rust.py` was 19,419 lines, `mutate_frontend.py` 10,910
#: and `viewercheck.ts` 11,541, each growing at about the product's rate, and the
#: codebase review that day named their weight as a strategic risk: a file that
#: size is read by search, never as a whole, and a row or a phase that has gone
#: wrong is found by nobody reading past it. They were split that day, the rows
#: into `scripts/mutation_rows/` and the phases into `src/lib/viewercheck/`, and
#: the largest file afterwards was 2,524 lines. 3,000 leaves room for a few
#: reviews' worth of rows and makes the next split a step, not a project: a part
#: past it is cut in two, as `mutation_rows/*/__init__.py` says.
HARNESS_CEILING = 3_000

#: What the ceiling covers: the mutation harnesses, their rows, and the window
#: check with its phases and its sibling checks. The open check's phases moved
#: into `src/lib/opencheck/` on 2026-12-06, before a reformat would have taken
#: `opencheck.ts` past the ceiling.
HARNESS_FILES = (
    "scripts/mutate_*.py",
    "scripts/mutation_rows/**/*.py",
    "src/lib/*check.ts",
    "src/lib/viewercheck/*.ts",
    "src/lib/opencheck/*.ts",
)


def too_large(ceiling: int = HARNESS_CEILING) -> tuple[list[str], int, list[str]]:
    """Harness files over `ceiling` lines, how many were measured, and the
    patterns that matched nothing.

    Per pattern and not in total: a pattern gone stale (a folder renamed) still
    leaves the others' files, so a total above some floor cannot see it.
    """
    over, measured, empty = [], 0, []
    for pattern in HARNESS_FILES:
        paths = sorted(ROOT.glob(pattern))
        if not paths:
            empty.append(pattern)
        for path in paths:
            measured += 1
            lines = path.read_text(encoding="utf-8").count("\n")
            if lines > ceiling:
                over.append(
                    f"{path.relative_to(ROOT).as_posix()} is {lines:,} lines, over {ceiling:,}"
                )
    return over, measured, empty


def load(path: str):
    """The module, imported for its tables alone."""
    name = pathlib.Path(path).stem
    spec = importlib.util.spec_from_file_location(name, ROOT / path)
    # A `.py` path always gets a SourceFileLoader; testing for it rather than for
    # None is what shows the checker that `exec_module` is there.
    if spec is None or not isinstance(spec.loader, importlib.machinery.SourceFileLoader):
        raise SystemExit(f"[FAIL] cannot import {path}")
    module = importlib.util.module_from_spec(spec)
    # Registered before exec, for the reason `check_mutation_anchors.py` records:
    # `@dataclass` resolves its own module through `sys.modules`.
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def collect(npx: str) -> dict[str, list[str]]:
    """Every test vitest can see, mapped from repo-relative file to test names.

    Runtime collection evaluates test declarations without running test bodies.
    Vitest 5 defaults to static parsing, which leaves parameterized names
    unexpanded and misses tests declared in loops. Request runtime collection
    explicitly. No path after `--json` -- see the warning above.
    """
    done = subprocess.run(
        [npx, "vitest", "list", "--staticParse=false", "--json"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=300,
        check=False,
    )
    if done.returncode != 0:
        print(f"[FAIL] vitest list exited {done.returncode}")
        print((done.stderr or done.stdout)[-2000:])
        raise SystemExit(1)
    try:
        rows = json.loads(done.stdout)
    except json.JSONDecodeError:
        # A banner, a transform error, or an empty stdout. Each is a broken
        # instrument and none of them may pass as "nothing to report".
        print("[FAIL] vitest list did not return JSON on stdout")
        print((done.stdout or done.stderr)[-2000:])
        raise SystemExit(1)
    found: dict[str, list[str]] = {}
    for row in rows:
        where = pathlib.Path(row["file"]).resolve()
        try:
            rel = where.relative_to(ROOT).as_posix()
        except ValueError:
            rel = where.as_posix()
        found.setdefault(rel, []).append(row["name"])
    return found


def main() -> int:
    """Compares the harness's two tables with what vitest can actually run."""
    over, measured, empty = too_large()
    # The emptiness control: a pattern that matched nothing passes the ceiling
    # exactly like a tree of small files.
    if empty:
        for pattern in empty:
            print(f"[FAIL] the harness ceiling's pattern {pattern} found nothing")
        return 1
    if over:
        for line in over:
            print(f"[FAIL] {line}; split it (HARNESS_CEILING in {pathlib.Path(__file__).name})")
        return 1
    print(f"[OK]   {measured} harness files, none over {HARNESS_CEILING:,} lines")
    harness = load(HARNESS)
    listed: list[str] = list(getattr(harness, "TEST_FILES", []))
    excluded: dict[str, str] = dict(getattr(harness, "UNMUTATED", {}))
    mutations = list(getattr(harness, "MUTATIONS", []))

    problems: list[str] = []
    warnings: list[str] = []

    # Refusals first: an empty table answers every question below with silence.
    if not listed:
        problems.append(f"{HARNESS}: TEST_FILES is empty")
    if not mutations:
        problems.append(f"{HARNESS}: MUTATIONS is empty")
    if problems:
        for line in problems:
            print(f"[FAIL] {line}")
        return 1

    for name in sorted({f for f in listed if listed.count(f) > 1}):
        problems.append(f"TEST_FILES lists {name} twice")
    both = sorted(set(listed) & set(excluded))
    for name in both:
        problems.append(f"{name} is in TEST_FILES and UNMUTATED at once")

    collected = collect(harness.npx())
    if not collected:
        print("[FAIL] vitest collected no tests at all")
        return 1

    for name in sorted(set(listed) - set(collected)):
        problems.append(
            f"TEST_FILES names {name}, which vitest collected no test from -- "
            "every mutation expecting one of its tests would report SURVIVED"
        )
    for name in sorted(set(excluded) - set(collected)):
        warnings.append(f"UNMUTATED names {name}, which vitest did not collect")
    for name in sorted(set(collected) - set(listed) - set(excluded)):
        problems.append(
            f"{name} is neither in TEST_FILES nor excluded in UNMUTATED -- "
            "nothing runs it under mutation and nothing says so"
        )

    runnable = [n for f, names in collected.items() if f in set(listed) for n in names]
    for mutation in mutations:
        if not any(mutation.expect in name for name in runnable):
            problems.append(
                f"{mutation.name}: no test TEST_FILES runs is named "
                f"{mutation.expect!r} -- it cannot go red, so it would report SURVIVED"
            )

    aimed = aimed_at(mutations, {f: collected.get(f, []) for f in listed})
    for name in sorted(set(listed) - aimed):
        problems.append(
            f"{name} is in TEST_FILES and no mutation's expect names a test in it -- "
            "add a row aimed at its module, or move it to UNMUTATED with the reason"
        )

    for line in warnings:
        print(f"[WARN] {line}")
    for line in problems:
        print(f"[FAIL] {line}")
    if problems:
        return 1

    # No separate emptiness control for `aimed`: a matcher that matched nothing
    # leaves every listed suite unaimed, and the check above names each one.
    print(
        f"[OK]   {len(mutations)} mutations name tests in {len(aimed)} of the "
        f"{len(collected)} suites vitest sees; the other {len(excluded)} are "
        "excluded with a reason"
    )
    return 0


def aimed_at(mutations: list, suites: dict[str, list[str]]) -> set[str]:
    """The suites at least one mutation's `expect` names a test in.

    The harness's rule, a substring of a resolved test name. A row whose
    `expect` matches tests in two suites counts for both, because the harness
    runs every file whenever the narrow run finds nothing red, so either can be
    the one that goes red.
    """
    expects = {m.expect for m in mutations}
    return {
        suite
        for suite, names in suites.items()
        if any(expect in name for name in names for expect in expects)
    }


if __name__ == "__main__":
    raise SystemExit(main())
