#!/usr/bin/env python3
"""Asserts the two workflows' `gates` jobs run the same steps.

`ci.yml` and `release.yml` each carry a job named `gates`, and they must be the
same job: CI's is what says a commit is good, and the release one is what stops
a tag on a broken commit producing artifacts. If the release copy is weaker,
every ordinary push is checked harder than the thing that actually ships.

They drifted exactly that way. `release.yml`'s gates job was written from
`ci.yml` and the copy lost the fixture-generation step, so a unit test needing
`rotated.pdf` failed on both release runners while passing in CI and locally ---
found on 2026-08-03 by the first tag this repository ever pushed, which is a
late and expensive place to find it.

`AGENTS.md` already states the rule this breaks: a release checklist that
restates a gating command quietly loses a `--locked` and then tests something
weaker. The comments in both files said so at the time and did not prevent it,
because a comment is not a thing that can go red. This is, and that is the whole
point of writing it as a script rather than a third warning.

WHAT IS COMPARED, and why it is the sequence rather than the text: the ordered
list of what each step *executes* --- every `uses:` with its pinned SHA and every
`run:` body, whitespace-normalised, with its condition and failure policy. Step `name:`s are not compared, since two
identical commands under different labels are still the same job, and the labels
are prose. Order is compared because these steps are a sequence with real
dependencies: fetching PDFium after running the gates would pass a set
comparison and fail every time.

WHAT IS NOT COMPARED: anything outside the `gates` job. The `release` job has no
counterpart in `ci.yml` by design, and the matrix and triggers are deliberately
different --- CI runs on `pull_request` with no secrets, and that difference is
the fork threat model rather than drift.

THE SECOND INVARIANT, added 2026-08-22: what authority a gates job holds while
it runs third-party code. Parity is blind to it by construction --- it compares
what the steps *execute*, not the `permissions:` or the `with:` blocks around
them --- and an outside review found the gap in the direction that costs most.
`release.yml` declared `contents: write` at workflow level, every job inherited
it, and the gates job then checked out with the default credential-persisting
checkout and `pip install`ed unpinned pyhanko from PyPI *before* running any
gate. So the newest release of a third-party package executed with a token that
can write to this repository.

Three properties close it, and each one has to hold in both files because the
whole point of the parity script is that these two jobs are one job:

  1. the `gates` job declares `permissions: contents: read` of its own, or the
     whole workflow does;
  2. its checkout sets `persist-credentials: false` --- asserted for EVERY
     checkout in both files, see below;
  3. its Python install names a pinned requirements file rather than package
     names, so what runs is decided by a committed file rather than by PyPI at
     the moment the job starts.

THE THIRD INVARIANT, added 2026-08-31: property 2 above, over every
`actions/checkout` step in both files rather than only the `gates` jobs'. It was
written for the job an outside review had just found, and it stopped at that job
--- so the rule covered the two `gates` jobs and no other checkout in either
file. `release.yml`'s `release` job holds the six APPLE_* secrets and the updater
signing key, inherits the workflow's `contents: write`, and runs `npm ci` --- so
a locked dependency's install script ran beside a pushable token, and nothing
here could go red about it. The job with the most to lose was the one the check
did not reach.

Property 2 is now asserted once, file-wide, and no longer a second time inside
`authority()` for the `gates` job alone. Two mechanisms enforcing one rule make
a mutation of either survive with a correct-looking excuse, and `docs/TRAPS.md`
records what that costs; the file-wide rule contains the job-scoped one, so the
job-scoped one is the copy that goes.

Usage: scripts/check_workflow_parity.py
"""

from __future__ import annotations

import pathlib
import re
import sys

from publish_release import PACKAGE_STEP

#: Repository root, taken from this file rather than the working directory.
ROOT = pathlib.Path(__file__).resolve().parent.parent

#: The two workflows and the job that must agree between them.
WORKFLOWS = (".github/workflows/ci.yml", ".github/workflows/release.yml")
JOB = "gates"


def job_block(text: str, job: str) -> list[str]:
    """Returns the lines of one job, from its key to the next job's.

    Jobs sit at two-space indent under `jobs:`, so the block ends at the next
    line indented exactly that far. Written by hand rather than with a YAML
    parser because the gates themselves must run on a bare interpreter, and
    PyYAML is not a dependency of this repository.
    """
    lines = text.splitlines()
    start = None
    for i, line in enumerate(lines):
        if line == f"  {job}:":
            start = i + 1
            break
    if start is None:
        return []
    end = len(lines)
    for i in range(start, len(lines)):
        if re.match(r"^  \S", lines[i]):
            end = i
            break
    return lines[start:end]


def steps(block: list[str]) -> list[str]:
    """Compare command and execution policy within the same workflow step."""
    starts = [i for i, line in enumerate(block) if line.startswith("      - ")]
    out = []
    for start, stop in zip(starts, [*starts[1:], len(block)]):
        step = block[start:stop]
        # Normalize a key on the list marker to the same indent as its siblings.
        step[0] = "        " + step[0][8:]
        policy = []
        for i, line in enumerate(step):
            match = re.match(r"^        (if|continue-on-error): *(.*)", line)
            if match:
                value = match[2].strip()
                if value in ("|", ">", ">-", "|-"):
                    body = []
                    for part in step[i + 1 :]:
                        if part.strip() and not part.startswith("          "):
                            break
                        body.append(part.strip())
                    value = " ".join(body).strip()
                policy.append(f"{match[1]}={value}")
        for command in commands(step):
            out.append(" ".join([command, *sorted(policy)]))
    return out


def commands(block: list[str]) -> list[str]:
    """Extracts what each step executes, in order.

    A step is either `uses:` (an action, compared with its pinned SHA) or `run:`
    (a command, possibly a `|` block). Comments and `name:`/`with:`/`env:` are
    skipped --- see the module docstring for why names are not compared.
    """
    out: list[str] = []
    i = 0
    while i < len(block):
        line = block[i]
        uses = re.match(r"^\s*(?:- )?uses:\s*(\S+)", line)
        if uses:
            out.append(f"uses {uses.group(1)}")
            i += 1
            continue
        run = re.match(r"^(\s*)(?:- )?run:\s*(.*)$", line)
        if run:
            indent, first = run.group(1), run.group(2).strip()
            if first in ("|", ">"):
                # A block scalar: take every line indented past the `run:` key.
                body: list[str] = []
                i += 1
                while i < len(block) and (
                    not block[i].strip() or len(block[i]) - len(block[i].lstrip()) > len(indent)
                ):
                    if block[i].strip():
                        body.append(block[i].strip())
                    i += 1
                out.append("run " + " ; ".join(body))
                continue
            out.append("run " + " ".join(first.split()))
            i += 1
            continue
        i += 1
    return out


#: The requirements file the fixture-tool install has to name.
PINNED_TOOLS = "scripts/fixture-tools.txt"

#: The start of a checkout step, and the line that has to sit inside it. The
#: second is matched as a YAML key rather than as a substring, so a comment
#: *discussing* the setting cannot satisfy the check -- the comments beside
#: every one of these steps do exactly that discussing.
CHECKOUT = re.compile(r"^(\s*)- uses:\s*actions/checkout@")
NO_CREDENTIALS = re.compile(r"^\s*persist-credentials:\s*false\s*$")


def checkouts(text: str) -> list[tuple[int, bool]]:
    """Every `actions/checkout` step in one workflow, and whether it is safe.

    Returns the step's line number and whether its own block sets
    `persist-credentials: false`. A step runs from its `- uses:` line to the
    next line indented no further, which is the next step, the next key, or the
    next job --- hand-parsed for `job_block`'s reason.
    """
    lines = text.splitlines()
    out: list[tuple[int, bool]] = []
    for i, line in enumerate(lines):
        opener = CHECKOUT.match(line)
        if not opener:
            continue
        indent = len(opener.group(1))
        safe = False
        for j in range(i + 1, len(lines)):
            following = lines[j]
            if not following.strip():
                continue
            if len(following) - len(following.lstrip()) <= indent:
                break
            if NO_CREDENTIALS.match(following):
                safe = True
        out.append((i + 1, safe))
    return out


def credentials(workflow: str, whole: str) -> list[str]:
    """Which checkouts in one workflow leave a pushable token behind.

    Every one of them, not only the `gates` job's --- see the module docstring
    for the job this rule did not used to reach and what it holds.
    """
    wrong: list[str] = []
    steps_found = checkouts(whole)
    for number, safe in steps_found:
        if safe:
            continue
        wrong.append(
            f"{workflow}:{number}: this checkout leaves the workflow's token in "
            f"`.git/config`, where every later step -- including any dependency's "
            f"install script -- can read it. Add 'persist-credentials: false'; "
            f"nothing in either workflow does a git operation beyond the checkout"
        )
    if not steps_found:
        # An empty scan reads exactly like a clean one. If the pattern above
        # ever stops matching, this check has to say so rather than certify a
        # file it never looked at.
        wrong.append(
            f"{workflow}: no actions/checkout step found at all -- this check scanned nothing"
        )
    return wrong


def authority(workflow: str, block: list[str], whole: str) -> list[str]:
    """What is wrong with one `gates` job's authority, or nothing.

    See the module docstring for the three properties and what went wrong
    without them. Each is checked against the text of the job rather than a
    parsed document, for `job_block`'s reason: these gates run on a bare
    interpreter and PyYAML is not a dependency here.
    """
    wrong: list[str] = []

    # 1. Read-only, declared either on this job or on the workflow. Job level
    #    wins where both exist -- what must not happen is
    #    inheriting `contents: write` because nothing said otherwise.
    def permissions(lines, indent):
        prefix = " " * indent
        for i, line in enumerate(lines):
            key = re.fullmatch(prefix + r"permissions:\s*([^#]*?)(?:\s*#.*)?", line)
            if not key:
                continue
            value = key[1].strip()
            if value.startswith("{") and value.endswith("}"):
                entries = value[1:-1].split(",")
            elif value:
                return value == "read-all"
            else:
                entries = []
                for entry in lines[i + 1 :]:
                    if not entry.strip() or entry.lstrip().startswith("#"):
                        continue
                    if not entry.startswith(prefix + "  "):
                        break
                    entries.append(entry)
            grants = {}
            for entry in entries:
                name, _, access = entry.partition("#")[0].partition(":")
                grants[name.strip()] = access.strip()
            return grants.get("contents") == "read" and all(
                v in ("read", "none") for v in grants.values()
            )
        return None

    if any(
        re.match(r"^    continue-on-error:", line) and line.partition(":")[2].strip() != "false"
        for line in block
    ):
        wrong.append(f"{workflow}: the gates job must fail when a gate fails")

    effective = permissions(block, 4)
    if effective is None:
        effective = permissions(whole.splitlines(), 0)
    if not effective:
        wrong.append(
            f"{workflow}: the '{JOB}' job can write to the repository -- it installs and runs "
            f"third-party code before the gates, so give it 'permissions:\\n  contents: read'"
        )

    # 2. The checkout must not leave a pushable credential in `.git/config`.
    #    Checked by `credentials()` over the whole file rather than here, so
    #    that the rule reaches the `release` job as well. One mechanism, not
    #    two; the docstring has why the job-scoped copy was removed.

    # 3. Whatever Python it installs comes from a committed file. Matched on the
    #    file name rather than on the absence of package names, so a second
    #    install step added later has to opt in rather than being missed.
    # Over what the steps *execute*, not over the block's text: the comments
    # above the install step discuss `pip install` at length, and a scan of raw
    # lines reported them as unpinned installs.
    installs = [line for line in steps(block) if "pip install" in line]
    for line in installs:
        if PINNED_TOOLS not in line:
            wrong.append(
                f"{workflow}: the '{JOB}' job installs Python packages without pinning them "
                f"({line.strip()[:70]}) -- install '-r {PINNED_TOOLS}' instead"
            )
    if not installs:
        # An empty scan reads exactly like a clean one, which is the failure
        # this repository writes traps about. If the install step is ever
        # removed the check has to say so rather than pass in silence.
        wrong.append(f"{workflow}: the '{JOB}' job has no pip install -- this check found nothing")
    return wrong


def other_workflows() -> list[str]:
    """Every workflow file the parity pair does not already cover.

    THE FOURTH INVARIANT, added 2026-09-26: property 2 over every workflow in
    the directory, not only the two this script compares. `audit.yml`,
    `pdfium.yml` and the workflow that built signing samples then all set the flag, and nothing
    checked that they did --- a rule written for two named files covers two
    named files, and the next workflow is written by copying one of the others.
    Globbed rather than listed, so a new file is covered the day it lands.
    """
    directory = ROOT / ".github" / "workflows"
    named = {ROOT / workflow for workflow in WORKFLOWS}
    return sorted(
        str(path.relative_to(ROOT))
        for pattern in ("*.yml", "*.yaml")
        for path in directory.glob(pattern)
        if path not in named
    )


def job_names(text: str) -> list[str]:
    """The keys under `jobs:`, in file order."""
    after = text.split("\njobs:\n", 1)
    if len(after) != 2:
        return []
    return re.findall(r"(?m)^  ([A-Za-z0-9_-]+):\s*$", after[1])


PINS = ("SSIGN_REV", "SSIGN_BUILD", "SSIGN_SHA256")
SIGNING = (".github/workflows/release.yml", ".github/workflows/sign-rehearsal.yml")
# What a job that holds a secret may bring in only beside a digest comparison.
FETCHES = (
    ("restores a cache", r"uses:\s*actions/cache(/restore)?@"),
    ("fetches a release file", r"releases/download/"),
)


def restored_caches() -> tuple[list[str], int]:
    """A job that holds a secret restores no cache it cannot check.

    THE FIFTH INVARIANT, added 2026-10-09. A cache is written by whatever runs
    in a job, under a key that job chooses, and a run on a tag restores caches
    saved on `main`. `ci.yml` and `pdfium.yml` run third-party code on `main`
    with a read-only token, which is enough to save a cache. The release job
    restored two: the Rust build cache, before the build that holds the Apple,
    updater and Certum secrets, and the built signing client, which is handed
    the Certum login. An independent read-only review found it; every earlier
    invariant here looks at tokens and none at caches.

    Two rules, over every workflow file. A job that names a secret other than
    `GITHUB_TOKEN`, or an `environment:`, must not use `Swatinem/rust-cache`,
    whose contents nothing can check. And if it uses `actions/cache`, or
    fetches a file of a release by its address (`releases/download/`, since
    2026-10-11, when the signing client moved from a cache to a release), the
    job must compare a digest of what arrived: it has to read the pin
    `SSIGN_SHA256` and call `Get-FileHash`. That is a statement about the text
    of the job and not about what the step does with the answer; the review
    of that step is the reader's.

    Third, the two workflows that build the signing client carry the same
    pins, because the copy a release restores is the one the rehearsal saved.

    Returns the findings and how many secret-holding jobs were looked at; the
    caller refuses a count of zero, since a scan that found no such job would
    pass every rule.
    """
    wrong: list[str] = []
    looked = 0
    directory = ROOT / ".github" / "workflows"
    for path in sorted(list(directory.glob("*.yml")) + list(directory.glob("*.yaml"))):
        text = path.read_text(encoding="utf-8")
        name = str(path.relative_to(ROOT))
        for job in job_names(text):
            block = "\n".join(
                line for line in job_block(text, job) if not line.lstrip().startswith("#")
            )
            secrets = set(re.findall(r"secrets\.([A-Za-z0-9_]+)", block)) - {"GITHUB_TOKEN"}
            if not secrets and not re.search(r"(?m)^    environment:", block):
                continue
            looked += 1
            if "Swatinem/rust-cache" in block:
                wrong.append(f"{name}: job '{job}' holds a secret and restores a Rust build cache")
            fetched = [what for what, pattern in FETCHES if re.search(pattern, block)]
            if fetched and not ("SSIGN_SHA256" in block and "Get-FileHash" in block):
                wrong.append(
                    f"{name}: job '{job}' holds a secret and {' and '.join(fetched)} "
                    "without comparing a recorded digest"
                )
    pins: dict[str, list[str]] = {}
    for workflow in SIGNING:
        text = (ROOT / workflow).read_text(encoding="utf-8")
        for pin in PINS:
            values = re.findall(rf"(?m)^\s+{pin}:\s*(\S+)\s*$", text)
            if len(values) != 1:
                wrong.append(f"{workflow}: expected one {pin}, found {len(values)}")
            pins.setdefault(pin, []).extend(values)
    for pin, values in pins.items():
        if len(set(values)) > 1:
            wrong.append(f"{pin} differs between {' and '.join(SIGNING)}: {values}")
    return wrong, looked


def packaged_api(text: str) -> list[str]:
    """The release-only gate must execute on both platforms and fail the job.

    This intentionally recognises one simple, unconditional step. Conditional
    execution or shell wrappers need an explicit review of this assertion.
    """
    block = "\n".join(job_block(text, "release"))
    parts = re.split(r"(?m)^      - ", block)[1:]
    command = (
        "python scripts/check_packaged_api.py --bundle-dir "
        '"${{ matrix.bundle-dir }}" --updater --report scratch/packaged-api.json'
    )
    found = [
        part for part in parts if re.search(r"(?m)^        run: " + re.escape(command) + r"$", part)
    ]
    if len(found) != 1:
        return ["release: expected one unconditional packaged CLI/API check"]
    if not found[0].startswith(f"name: {PACKAGE_STEP}\n"):
        return ["release: packaged CLI/API step name differs from the publication guard"]
    if re.search(r"(?m)^        (if|continue-on-error):", found[0]):
        return ["release: packaged CLI/API check must run unconditionally and fail the job"]
    # A job-level continue-on-error defeats an otherwise strict step.
    if re.search(r"(?m)^    continue-on-error:", block):
        return ["release: continue-on-error would bypass packaged CLI/API failures"]
    return []


def leg_counts() -> list[str]:
    """Every "N true" test of a CI run must ask for as many legs as CI has.

    `release.yml` skips its gates, and `pypi.yml` agrees to publish, only when a
    `ci.yml` run on the commit has N green `Gates (...)` jobs, written into each
    as the literal `"N true"`. Ubuntu made the matrix three on 2026-10-14 and
    both literals still said 2 the next day: the publish could never pass, and
    every release ran the gates it meant to skip. Nothing failed, because a
    test that never matches reads like a run that was never green.
    """
    ci = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
    block = "\n".join(job_block(ci, JOB))
    matrix = re.search(r"^\s*platform:\s*\[([^\]]*)\]", block, re.MULTILINE)
    if not matrix:
        return ["ci.yml's gates job has no `platform: [...]` matrix -- cannot count its legs"]
    legs = len([p for p in matrix.group(1).split(",") if p.strip()])
    wrong, seen = [], 0
    for path in sorted((ROOT / ".github/workflows").glob("*.yml")):
        for number in re.findall(r'"(\d+) true"', path.read_text(encoding="utf-8")):
            seen += 1
            if int(number) != legs:
                wrong.append(
                    f'{path.name} asks for "{number} true" but ci.yml has {legs} gate legs'
                )
    if not seen:
        wrong.append('no workflow tests a CI run\'s legs ("N true") -- the scan found nothing')
    return wrong


#: The line that names a PDFium candidate's issue. `audit.yml`'s `pdfium-bump`
#: opens the issue under it and `pdfium.yml`'s `report` finds the issue by it,
#: so the two copies must be one line: a report that looks for another title
#: finds no issue, says so in its log, and is green.
ISSUE_TITLE = 'title="PDFium: build $VERSION at ${PDFIUM:0:12}"'


def issue_titles() -> list[str]:
    """`ISSUE_TITLE` exactly once in each of the two workflows."""
    wrong = []
    for name in ("audit.yml", "pdfium.yml"):
        lines = (ROOT / ".github/workflows" / name).read_text(encoding="utf-8").splitlines()
        titles = [
            ISSUE_TITLE,
            'if [ "$REHEARSE" = true ]; then title="Rehearsal, nothing to do: $title"; fi',
        ]
        for title in titles:
            count = sum(line.strip() == title for line in lines)
            if count != 1:
                wrong.append(
                    f"{name} builds the candidate issue's title {count} times as `{title}`, not once"
                )
    return wrong


def candidate_inputs() -> list[str]:
    """`audit.yml` starts `pdfium.yml` with every input that one declares.

    An input the start leaves out is empty in the build, and the build then
    uses the pin for it. Until 2026-12-10 the start passed only the version and
    the commit, so every candidate kept the old branch's builder and text test
    counts, and three branch moves failed on that. A new input added to
    `pdfium.yml` and not passed here would bring the same defect back quietly.
    """
    workflows = ROOT / ".github/workflows"
    lines = (workflows / "pdfium.yml").read_text(encoding="utf-8").splitlines()
    try:
        start = lines.index("    inputs:")
    except ValueError:
        return ["pdfium.yml declares no workflow_dispatch inputs -- the scan found nothing"]
    declared = set()
    for line in lines[start + 1 :]:
        if line.strip() and not line.startswith("      "):
            break
        found = re.fullmatch(r" {6}([a-z_]+):", line)
        if found:
            declared.add(found[1])
    audit = (workflows / "audit.yml").read_text(encoding="utf-8").replace("\\\n", " ")
    starts = [line for line in audit.splitlines() if "gh workflow run pdfium.yml" in line]
    if len(starts) != 1:
        return [f"audit.yml starts pdfium.yml {len(starts)} times, not once"]
    passed = set(re.findall(r"-f ([a-z_]+)=", starts[0]))
    if not declared or not passed:
        return ["pdfium.yml's inputs or audit.yml's -f arguments were not found"]
    wrong = []
    if declared - passed:
        wrong.append(
            f"audit.yml starts pdfium.yml without {sorted(declared - passed)}, which the build "
            "then takes from the old pin"
        )
    if passed - declared:
        wrong.append(
            f"audit.yml passes {sorted(passed - declared)}, which pdfium.yml does not declare"
        )
    return wrong


def main() -> int:
    """Compares the two jobs and reports the first difference."""
    found: dict[str, list[str]] = {}
    checked_out = 0
    counted = leg_counts() + issue_titles() + candidate_inputs()
    if counted:
        for line in counted:
            print(f"[FAIL] {line}")
        return 1
    cache_findings, secret_jobs = restored_caches()
    if not secret_jobs:
        print("[FAIL] no job holding a secret was found -- the cache scan found nothing")
        return 1
    if cache_findings:
        for line in cache_findings:
            print(f"[FAIL] {line}")
        return 1
    others = other_workflows()
    for workflow in others:
        leaks = credentials(workflow, (ROOT / workflow).read_text(encoding="utf-8"))
        if leaks:
            for line in leaks:
                print(f"[FAIL] {line}")
            return 1
        checked_out += len(checkouts((ROOT / workflow).read_text(encoding="utf-8")))
    for workflow in WORKFLOWS:
        path = ROOT / workflow
        if not path.exists():
            print(f"[FAIL] {workflow} does not exist")
            return 1
        whole = path.read_text(encoding="utf-8")
        leaks = credentials(workflow, whole)
        if leaks:
            for line in leaks:
                print(f"[FAIL] {line}")
            return 1
        checked_out += len(checkouts(whole))
        block = job_block(path.read_text(encoding="utf-8"), JOB)
        if not block:
            # A job that cannot be located reads exactly like two jobs that
            # agree, since both step lists would then be empty.
            print(f"[FAIL] {workflow} has no job named '{JOB}'")
            return 1
        found[workflow] = steps(block)
        if not found[workflow]:
            print(f"[FAIL] {workflow}'s '{JOB}' job has no steps -- the scan found nothing")
            return 1
        wrong = authority(workflow, block, path.read_text(encoding="utf-8"))
        if workflow.endswith("/release.yml"):
            wrong.extend(packaged_api(whole))
        if wrong:
            for line in wrong:
                print(f"[FAIL] {line}")
            return 1

    left, right = (found[w] for w in WORKFLOWS)
    if left == right:
        print(f"[OK]   both '{JOB}' jobs run the same {len(left)} steps, in the same order")
        print(f"[OK]   both read-only, both installing {PINNED_TOOLS}")
        print("[OK]   audit.yml and pdfium.yml name a PDFium candidate's issue with the same line")
        print("[OK]   audit.yml starts pdfium.yml with every input pdfium.yml declares")
        print(
            f"[OK]   none of the {secret_jobs} jobs that hold a secret restores an unchecked cache, "
            "and the signing client's pins agree"
        )
        print(
            f"[OK]   all {checked_out} checkout(s) across {len(WORKFLOWS) + len(others)} "
            f"workflows persist no credential"
        )
        return 0

    print(f"[FAIL] the '{JOB}' jobs have drifted")
    for i in range(max(len(left), len(right))):
        a = left[i] if i < len(left) else "(absent)"
        b = right[i] if i < len(right) else "(absent)"
        marker = "  " if a == b else "->"
        print(f"{marker} {i + 1:2}. {WORKFLOWS[0]}: {a[:100]}")
        print(f"{marker}     {WORKFLOWS[1]}: {b[:100]}")
        if a != b:
            # Both lines above are cut at 100 characters, and two long steps
            # that differ further in print the same there: until 2026-10-10
            # that is what a changed `brew install` line looked like.
            at = next((n for n, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            start = max(0, at - 40)
            print(f"->     they part at character {at}:")
            print(f"->       {WORKFLOWS[0]}: ...{a[start : at + 60]}")
            print(f"->       {WORKFLOWS[1]}: ...{b[start : at + 60]}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
