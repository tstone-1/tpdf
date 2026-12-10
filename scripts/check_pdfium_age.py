#!/usr/bin/env python3
"""Says when the pinned PDFium has fallen behind the one Chrome ships.

    scripts/check_pdfium_age.py            # asks the network
    scripts/check_pdfium_age.py --self-test
    scripts/check_pdfium_age.py --output FILE          # and says what to build
    scripts/check_pdfium_age.py --repin VERSION COMMIT # writes the two pins

WHY THIS EXISTS. PDFium has no releases of its own. Chrome cuts a branch of it
for each milestone, `chromium/<number>`, and merges fixes for that milestone
into the branch afterwards. On 2026-10-10 the pin was `chromium/8066`, Chrome
stable had been on 8078 for some days, and a fix in the rasterizer this build
compiles in had been merged into 8078 the day before. Nothing here said so; it
was found by somebody asking.

WHAT IT ASKS, and both are questions about the world, not about the commit:

  1. Is Chrome stable on a later branch than the pinned one? chromiumdash
     answers with a version, whose third number is the branch.
  2. Has the pinned branch gained commits since the pin? Its head, read from
     PDFium's repository, is then not the pinned commit. A commit merged into
     a branch Chrome already ships is how a security fix arrives.

Either is exit 1, with what to build. The pin is read from
`scripts/pdfium_build.json`, which is what the build uses.

  3. Does the application ship that pin? `TAG` in `scripts/fetch_pdfium.py`
     names the engine release the app bundles, and it moves after the build
     pin: BUILD.md's order is build pin, candidate, published archives, then
     `TAG`. Until 2026-11-06 nothing compared the two, so between the first
     step and the last this check was green while the app still shipped the
     old engine, and a release could be published from that window. A `TAG`
     that is not the build pin is exit 1 with nothing to build.

NOT A GATE, for the reason `audit.yml` gives for itself: the answer changes
when upstream moves and not when the code does, and `gates.py` has to pass
offline. `audit.yml` runs it weekly and on a push.

WHAT IT PROPOSES. When the pin is behind, `--output` appends `version=` and
`pdfium=` to the named file: the head of Chrome stable's branch as build 1 of
that branch, or the new head of the pinned branch as its next build. `audit.yml`
gives the two to `pdfium.yml`, which writes them with `--repin` into its own
checkout and builds a candidate, and opens an issue. Nothing here changes the
pin of the repository; `BUILD.md` has what a person does with the candidate.
`--pins` reads another file than the repository's, which is how `audit.yml`
rehearses the whole path against a pin that is known to be behind.

WHAT THE ANSWER MEANS. Exit 0 only when both questions were answered and
neither found anything. A source that does not answer, or answers in a shape
this does not read, is exit 2 and never 0: a check that could not ask has not
found the pin current.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PINS = ROOT / "scripts" / "pdfium_build.json"
FETCH = ROOT / "scripts" / "fetch_pdfium.py"
STABLE = "https://chromiumdash.appspot.com/fetch_releases?channel=Stable&platform=Windows&num=1"
HEAD = "https://pdfium.googlesource.com/pdfium/+/refs/heads/chromium/{branch}?format=JSON"


class Unanswered(Exception):
    """A source did not answer, or not in a shape this reads."""


def pinned(text: str) -> tuple[int, str]:
    """The branch and the commit `pdfium_build.json` names."""
    try:
        pins = json.loads(text)
    except ValueError as error:
        raise Unanswered(f"{PINS.name} contains invalid JSON") from error
    if not isinstance(pins, dict):
        raise Unanswered(f"{PINS.name} must contain an object")
    branch = re.fullmatch(r"(\d+)-tpdf\.\d+", str(pins.get("version", "")))
    commit = str(pins.get("pdfium", ""))
    if not branch or not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise Unanswered(f"{PINS.name} names no <branch>-tpdf.<n> version and 40-digit commit")
    return int(branch[1]), commit


def shipped(text: str) -> str:
    """The version `fetch_pdfium.py`'s `TAG` names, without its `pdfium-` prefix."""
    tags = re.findall(r'^TAG = "pdfium-(\d+-tpdf\.\d+)"$', text, re.MULTILINE)
    if len(tags) != 1:
        raise Unanswered(
            f'{FETCH.name} has {len(tags)} lines TAG = "pdfium-<branch>-tpdf.<n>", not one'
        )
    return tags[0]


def unshipped(version: str, tag: str) -> list[str]:
    """A sentence when the app ships another engine than the build pin names."""
    if version == tag:
        return []
    return [
        (
            f"The build pin is {version}, but the app ships pdfium-{tag} ({FETCH.name} TAG). "
            "Publish the candidate's archives and move TAG and PINS there."
        )
    ]


def stable_branch(text: str) -> tuple[int, str]:
    """Chrome stable's branch and its version, from chromiumdash's answer."""
    try:
        version = str(json.loads(text)[0]["version"])
    except (ValueError, LookupError, TypeError) as error:
        raise Unanswered(f"chromiumdash's answer has no version in it: {error!r}") from error
    parts = version.split(".")
    if len(parts) != 4 or not all(part.isdigit() for part in parts):
        raise Unanswered(f"chromiumdash's version {version!r} is not four numbers")
    return int(parts[2]), version


def branch_head(text: str) -> str:
    """The commit a branch ends at, from gitiles' answer."""
    # Gitiles puts `)]}'` in front of its JSON, against a page that includes it.
    body = text.partition("\n")[2] if text.startswith(")]}'") else text
    try:
        commit = str(json.loads(body)["commit"])
    except (ValueError, LookupError, TypeError) as error:
        raise Unanswered(f"PDFium's repository named no commit: {error!r}") from error
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise Unanswered(f"PDFium's repository named {commit!r}, which is not a commit")
    return commit


def findings(pin: tuple[int, str], stable: tuple[int, str], head: str) -> list[str]:
    """What is behind, as sentences; empty when nothing is."""
    branch, commit = pin
    found = []
    if stable[0] > branch:
        found.append(
            f"Chrome stable is {stable[1]}, on chromium/{stable[0]}; the pin is chromium/{branch}. "
            f"Build the head of chromium/{stable[0]}."
        )
    if head != commit:
        found.append(
            f"chromium/{branch} now ends at {head[:12]}; the pin is {commit[:12]}. "
            "What was merged since is what Chrome took for that milestone."
        )
    return found


def proposal(
    version: str, pin: tuple[int, str], stable: tuple[int, str], head: str, stable_head: str | None
) -> tuple[str, str] | None:
    """The version and commit to build next, or None when the pin is current.

    `stable_head` is the head of Chrome stable's branch, asked for only when
    that branch is later than the pinned one.
    """
    branch, commit = pin
    if stable[0] > branch:
        if stable_head is None:
            raise Unanswered(f"the head of chromium/{stable[0]} was not asked for")
        return f"{stable[0]}-tpdf.1", stable_head
    if head != commit:
        build = int(version.rpartition(".")[2])
        return f"{branch}-tpdf.{build + 1}", head
    return None


def counted(text: str) -> dict[str, int]:
    """`platform=count,...`, as `check_pdfium_builder.py` writes it, as a mapping."""
    counts = {}
    for item in text.split(","):
        found = re.fullmatch(r"([a-z0-9]+-[a-z0-9]+)=([1-9]\d*)", item)
        if not found or found[1] in counts:
            raise Unanswered(f"{text!r} is not platform=count,... with each platform once")
        counts[found[1]] = int(found[2])
    return counts


def repinned(
    text: str,
    version: str,
    commit: str,
    builder: str | None = None,
    text_tests: str | None = None,
) -> str:
    """`pdfium_build.json` with its version and commit replaced, and its builder
    and upstream text test counts when they are given; nothing else."""
    if not re.fullmatch(r"\d+-tpdf\.\d+", version) or not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise Unanswered(
            f"{version!r} and {commit!r} are not a <branch>-tpdf.<n> version and a 40-digit commit"
        )
    if builder is not None and not re.fullmatch(r"[0-9a-f]{40}", builder):
        raise Unanswered(f"{builder!r} is not a 40-digit builder commit")
    pinned(text)
    values = [("version", version), ("pdfium", commit)]
    if builder is not None:
        values.append(("builder", builder))
    for key, value in values:
        text, count = re.subn(rf'("{key}":\s*")[^"]*(")', rf"\g<1>{value}\g<2>", text)
        if count != 1:
            raise Unanswered(f"{PINS.name} has {count} lines for {key!r}")
    if text_tests is not None:
        block = json.dumps(counted(text_tests), indent=2).replace("\n", "\n  ")
        text, count = re.subn(
            r'("upstream_text_tests":\s*)\{[^{}]*\}', lambda found: found[1] + block, text
        )
        if count != 1:
            raise Unanswered(f"{PINS.name} has {count} upstream_text_tests objects")
    return text


def ask(url: str) -> str:
    try:
        with urllib.request.urlopen(url, timeout=30) as answer:
            return answer.read().decode("utf-8")
    except (urllib.error.URLError, TimeoutError, UnicodeDecodeError) as error:
        raise Unanswered(f"{url} did not answer: {error}") from error


def self_test() -> int:
    """The reading and the rule, on answers written out here."""
    commit, later = "a" * 40, "b" * 40
    pins = json.dumps({"version": "8078-tpdf.1", "pdfium": commit})
    dash = json.dumps([{"version": "156.0.8078.12"}])
    cases = [
        ("the pin is read", pinned(pins) == (8078, commit)),
        ("chromiumdash's branch is read", stable_branch(dash) == (8078, "156.0.8078.12")),
        (
            "gitiles' head is read past its prefix",
            branch_head(")]}'\n" + json.dumps({"commit": later})) == later,
        ),
        (
            "a current pin finds nothing",
            findings((8078, commit), (8078, "156.0.8078.12"), commit) == [],
        ),
        (
            "a pin ahead of stable finds nothing",
            findings((8086, commit), (8078, "156.0.8078.12"), commit) == [],
        ),
        (
            "a later stable branch is found",
            len(findings((8066, commit), (8078, "156.0.8078.12"), commit)) == 1,
        ),
        (
            "a branch that moved is found",
            len(findings((8078, commit), (8078, "156.0.8078.12"), later)) == 1,
        ),
        (
            "both are found together",
            len(findings((8066, commit), (8078, "156.0.8078.12"), later)) == 2,
        ),
    ]
    old = (8066, commit)
    stable = (8078, "156.0.8078.12")
    cases += [
        (
            "a later stable branch proposes its head as build 1",
            proposal("8066-tpdf.3", old, stable, commit, later) == ("8078-tpdf.1", later),
        ),
        (
            "a branch that moved proposes its next build",
            proposal("8078-tpdf.1", (8078, commit), stable, later, None) == ("8078-tpdf.2", later),
        ),
        (
            "a current pin proposes nothing",
            proposal("8078-tpdf.1", (8078, commit), stable, commit, None) is None,
        ),
        (
            "the shipped TAG is read",
            shipped('x = 1\nTAG = "pdfium-8103-tpdf.1"\n') == "8103-tpdf.1",
        ),
        (
            "a shipped TAG equal to the build pin finds nothing",
            unshipped("8103-tpdf.1", "8103-tpdf.1") == [],
        ),
        (
            "a shipped TAG behind the build pin is found",
            len(unshipped("8127-tpdf.1", "8103-tpdf.1")) == 1,
        ),
        (
            "a shipped TAG of another build of the branch is found",
            len(unshipped("8127-tpdf.2", "8127-tpdf.1")) == 1,
        ),
        (
            "the repository's own TAG is read",
            re.fullmatch(r"\d+-tpdf\.\d+", shipped(FETCH.read_text(encoding="utf-8"))) is not None,
        ),
        (
            "a repin changes the two pins and keeps the rest",
            json.loads(
                repinned(
                    json.dumps(
                        {"version": "8066-tpdf.1", "pdfium": commit, "builder": "x"}, indent=2
                    ),
                    "8078-tpdf.1",
                    later,
                )
            )
            == {"version": "8078-tpdf.1", "pdfium": later, "builder": "x"},
        ),
        (
            "a repin with a builder and counts writes those too",
            json.loads(
                repinned(
                    json.dumps(
                        {
                            "version": "8066-tpdf.1",
                            "pdfium": commit,
                            "builder": commit,
                            "upstream_text_tests": {"mac-arm64": 64, "win-x64": 63},
                            "font_url": "y",
                        },
                        indent=2,
                    ),
                    "8078-tpdf.1",
                    later,
                    later,
                    "mac-arm64=68,win-x64=67",
                )
            )
            == {
                "version": "8078-tpdf.1",
                "pdfium": later,
                "builder": later,
                "upstream_text_tests": {"mac-arm64": 68, "win-x64": 67},
                "font_url": "y",
            },
        ),
        ("counts are read", counted("a-b=1,c-d=22") == {"a-b": 1, "c-d": 22}),
    ]
    for name, text, reader in (
        (
            "a repin to a branch name is refused",
            pins,
            lambda text: repinned(text, "8078-tpdf.1", "main"),
        ),
        (
            "a repin to a version with no build is refused",
            pins,
            lambda text: repinned(text, "8078", later),
        ),
        (
            "a repin to a builder that is not a commit is refused",
            pins,
            lambda text: repinned(text, "8078-tpdf.1", later, "main"),
        ),
        (
            "a repin with counts into a pin that has none is refused",
            pins,
            lambda text: repinned(text, "8078-tpdf.1", later, None, "mac-arm64=68"),
        ),
        ("counts naming a platform twice are not read", "a-b=1,a-b=2", counted),
        ("a count of zero is not read", "a-b=0", counted),
        ("counts with a space are not read", "a-b=1, c-d=2", counted),
        ("invalid pin JSON is not read", "{", pinned),
        ("a non-object pin is not read", "[]", pinned),
        ("a Gitiles prefix without a body is not read", ")]}'", branch_head),
        (
            "a pin with no branch is not read",
            json.dumps({"version": "latest", "pdfium": commit}),
            pinned,
        ),
        ("an empty chromiumdash answer is not read", "[]", stable_branch),
        (
            "a version of three numbers is not read",
            json.dumps([{"version": "156.0.8078"}]),
            stable_branch,
        ),
        ("a page that is not JSON is not read", "<html>", branch_head),
        ("a head that is not a commit is not read", json.dumps({"commit": "main"}), branch_head),
        ("a file with no TAG is not read", "TAGS = 1\n", shipped),
        (
            "a file with two TAGs is not read",
            'TAG = "pdfium-1-tpdf.1"\nTAG = "pdfium-2-tpdf.1"\n',
            shipped,
        ),
        ("an indented TAG is not read", '    TAG = "pdfium-1-tpdf.1"\n', shipped),
    ):
        try:
            reader(text)
            cases.append((name, False))
        except Unanswered:
            cases.append((name, True))
    for name, ok in cases:
        print(f"[{'OK' if ok else 'FAIL'}] {name}")
    return 0 if all(ok for _, ok in cases) else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument(
        "--self-test", action="store_true", help="check the reading and the rule, offline"
    )
    parser.add_argument(
        "--pins", type=Path, default=PINS, help="read or write this file, not the repository's"
    )
    parser.add_argument(
        "--output", type=Path, help="append version= and pdfium= of what to build to this file"
    )
    parser.add_argument(
        "--repin", nargs=2, metavar=("VERSION", "COMMIT"), help="write these two pins and stop"
    )
    parser.add_argument("--builder", help="with --repin: write this builder commit too")
    parser.add_argument(
        "--text-tests", help="with --repin: write these counts too, as platform=count,..."
    )
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if (args.builder or args.text_tests) and not args.repin:
        parser.error("--builder and --text-tests are written only with --repin")
    try:
        text = args.pins.read_text(encoding="utf-8")
        if args.repin:
            builder, tests = args.builder or None, args.text_tests or None
            args.pins.write_text(
                repinned(text, args.repin[0], args.repin[1], builder, tests),
                encoding="utf-8",
                newline="",
            )
            print(f"[OK] {args.pins.name} now names {args.repin[0]} at {args.repin[1][:12]}")
            if builder:
                print(f"     with builder {builder[:12]}")
            if tests:
                print(f"     with upstream text tests {tests}")
            return 0
        pin = pinned(text)
        stable = stable_branch(ask(STABLE))
        head = branch_head(ask(HEAD.format(branch=pin[0])))
        stable_head = (
            branch_head(ask(HEAD.format(branch=stable[0]))) if stable[0] > pin[0] else None
        )
        version = str(json.loads(text)["version"])
        build = proposal(version, pin, stable, head, stable_head)
        tag = shipped(FETCH.read_text(encoding="utf-8"))
    except (Unanswered, OSError) as error:
        print(f"[FAIL] could not ask, so the pin is not known to be current: {error}")
        return 2
    found = findings(pin, stable, head) + unshipped(version, tag)
    for line in found:
        print(f"[FAIL] {line}")
    if build and args.output:
        with args.output.open("a", encoding="utf-8") as out:
            out.write(f"version={build[0]}\npdfium={build[1]}\n")
    if build:
        print(f"       To build: {build[0]} at {build[1]}")
    if found:
        print("       BUILD.md has how an engine is built, published and pinned.")
        return 1
    print(
        f"[OK] the pin is the head of chromium/{pin[0]} ({pin[1][:12]}), and Chrome stable is {stable[1]}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
