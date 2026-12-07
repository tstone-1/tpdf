#!/usr/bin/env python3
"""Refuses a workflow step naming a fixture the runner cannot produce.

Every `testdata/*.pdf` a workflow step passes to a probe has to be a file that
`scripts/ci_fixtures.py` writes. A runner starts from a fresh checkout, and
`testdata/` is gitignored and empty --- so a step naming anything else is a step
that has never once run, on any machine, and it fails on the *first* run rather
than after a regression.

WHY THIS EXISTS. On 2026-08-29 four steps landed across the two workflows, all
passing `testdata/text-base14.pdf` to a probe. `ci_fixtures.py` deliberately does
not generate that file --- it comes from `make_text_pdf.py`, which embeds a
*system* font that differs per runner, and the exclusion is written out in that
file under a heading announcing itself. Both CI legs went red on the first push
that carried them, and the release workflow's copies would have blocked a tag
outright, which is the more expensive half: a release run that fails publishes
nothing at all.

What made it survive is not subtle and is worth naming, because it is the part a
check can fix. The commits carrying those steps sat unpushed for a day, so **no
run existed to be red**, and a workflow file is the one kind of source in this
repository that no local gate exercises: `scripts/gates.py` never reads a
workflow's `run:` lines, and `check_workflow_parity.py` compares the two files
against *each other*, so four identical wrong paths are perfect parity. Both
checks were green throughout. This is the third workflow-shaped defect the trap
index records, and all three have the same shape --- a claim about a workflow
that only a workflow run could refute.

WHAT IS CHECKED, in both directions and neither on its own:

  * every `testdata/<name>.pdf` appearing in a `run:` line of either workflow is
    a fixture `ci_fixtures.py` generates. That is the direction the defect went.
  * `ci_fixtures.py`'s own generated list is non-empty, which is the emptiness
    control: a regex that matched nothing there would make every path above
    "missing" and the check would fail loudly, while a regex that matched
    nothing in the *workflows* would pass silently and say nothing. The loud
    direction needs no control; the quiet one does, so the count of paths found
    in the workflows is asserted as well.

WHAT IS NOT CHECKED: whether the probe is the right one for that fixture, or
whether it passes on it. That is what the run is for. This answers only the
question a run cannot answer cheaply --- whether the file can exist at all.
"""

from __future__ import annotations

import importlib.machinery
import importlib.util
import re
import shlex
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOWS = [
    ROOT / ".github" / "workflows" / "ci.yml",
    ROOT / ".github" / "workflows" / "release.yml",
]
FIXTURES = ROOT / "scripts" / "ci_fixtures.py"

# `testdata/<name>.pdf`, in either slash direction: a workflow is read on both
# platforms and a step written with a backslash would otherwise be invisible.
PATH = re.compile(r"testdata[/\\]([A-Za-z0-9._-]+)\.pdf")


def generated() -> dict[str, set[str]]:
    """Stems in each generator table, read from the actual production module."""
    spec = importlib.util.spec_from_file_location("ci_fixtures", FIXTURES)
    # A `.py` path always gets a SourceFileLoader; testing for it rather than for
    # None is what shows the checker that `exec_module` is there.
    if spec is None or not isinstance(spec.loader, importlib.machinery.SourceFileLoader):
        raise SystemExit(f"[FAIL] {FIXTURES} could not be loaded as a module")
    module = importlib.util.module_from_spec(spec)
    try:
        spec.loader.exec_module(module)
    except Exception as why:  # noqa: BLE001 -- reported, never a traceback
        # A traceback is the one verdict shape that names no check, so the run
        # that found the defect would report a stack and the reader learn
        # nothing.
        raise SystemExit(f"[FAIL] could not read {FIXTURES.name}: {why!r}")
    return {
        table: {stem for artifact, _ in getattr(module, table) for stem in PATH.findall(artifact)}
        for table in ("FIXTURES", "SIGNED", "HOSTILE")
    }


def wanted(path: Path, groups: dict[str, set[str]]):
    """Yield every application fixture with its job's available outputs at that step."""
    available: set[str] = set()

    def uses(command: str, number: int):
        command = command.strip()
        if not command or command.startswith("#"):
            return
        match = re.fullmatch(
            r"(?:python3?|py)(?: -u)? scripts/ci_fixtures\.py(?:\s+(.*))?", command
        )
        if match:
            flags = shlex.split(match[1] or "", comments=True)
            if "--check" not in flags:
                available.update(groups["FIXTURES"])
                for flag, table in (("--signed", "SIGNED"), ("--hostile", "HOSTILE")):
                    if flag in flags:
                        available.update(groups[table])
        for stem in PATH.findall(command):
            yield number, stem, stem in available

    lines = path.read_text(encoding="utf-8").splitlines()
    number = 0
    while number < len(lines):
        line = lines[number]
        number += 1
        stripped = line.lstrip()
        if re.match(r"^  [\w-]+:\s*$", line):
            available.clear()
        if not (stripped.startswith(("run:", "- run:"))):
            continue
        yield from uses(stripped.split("run:", 1)[1], number)
        # **A `run:` line is not a `run:` step, and reading only the line is how
        # this check went blind.** A step with more than one command is written
        # `run: |`, and every command in it then sits on a *following* line that
        # starts with neither `run:` nor `- run:`. Scanning line-starts alone
        # therefore sees the one-line steps and nothing else --- and the
        # emptiness control below cannot notice, because it asks whether the
        # count is zero and the one-line steps keep it at six. Measured
        # 2026-09-02: a bogus `testdata/no-such-fixture.pdf` planted inside the
        # block at `ci.yml:154` was reported `[OK] all 6 workflow fixture
        # path(s)`, exit 0.
        #
        # So consume the block: `|`, `>` and their chomping and keep indicators
        # open one, and it runs until the first non-blank line indented no
        # deeper than the `run` key itself.
        after = stripped.split("run:", 1)[1].strip()
        if not after or after[0] not in "|>":
            continue
        key = len(line) - len(line.lstrip())
        if stripped.startswith("- run:"):
            key = line.index("run:")
        while number < len(lines):
            body = lines[number]
            if body.strip() and (len(body) - len(body.lstrip())) <= key:
                break
            number += 1
            yield from uses(body, number)


def main() -> int:
    have = generated()
    if not all(have.values()):
        print(
            "[FAIL] scripts/ci_fixtures.py names no testdata fixture at all --- "
            "the pattern this check reads it with has stopped matching, so every "
            "workflow path below would read as missing"
        )
        return 1

    problems = 0
    asked = 0
    for workflow in WORKFLOWS:
        for number, stem, available in wanted(workflow, have):
            asked += 1
            if available:
                continue
            problems += 1
            print(
                f"[FAIL] {workflow.relative_to(ROOT)}:{number} runs against "
                f"testdata/{stem}.pdf, which scripts/ci_fixtures.py does not "
                f"generate in this job before this step; this "
                f"step cannot ever have run"
            )

    if not asked:
        # The quiet direction, and the one that needs saying out loud: a `run:`
        # matcher that stopped matching would report no problems and look
        # exactly like a clean tree.
        print(
            "[FAIL] no workflow step names a testdata fixture at all --- either "
            "the probe steps were removed, or the `run:` matcher here has "
            "drifted and this check is inspecting nothing"
        )
        return 1

    if problems:
        return 1

    print(
        f"[OK]   all {asked} workflow fixture path(s) name one of the "
        f"{len(set.union(*have.values()))} fixtures a runner generates"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
