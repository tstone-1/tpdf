#!/usr/bin/env python3
"""Break each gate's subject on purpose, and require the gate to notice.

`scripts/gates.py` runs seventeen gates whose implementation is a Python script.
Every one of them was proved able to fail on the day it was written, by hand, and
until 2026-09-02 **nothing re-proved any of them afterwards**: no test file named
one, and neither `mutate_rust.py` nor `mutate_frontend.py` carried a mutation
aimed at one --- both mention `check_*` only in prose. A gate is a check, and this
repository's whole position on checks is that one which has never been shown to
fail is indistinguishable from one that keeps passing.

That is not a hypothetical here. `check_workflow_fixtures.py` scanned lines whose
stripped form starts with `run:`, which is the first line of a `run: |` step and
none of the commands inside it, so every fixture path written in the ordinary
multi-command style was invisible to the gate written to catch exactly that
mistake. It had been half-blind since the day it was written and every run of it
was green. `docs/TRAPS.md` has the entry.

WHAT A MUTATION HERE IS. Not an edit to the checker --- an edit to the checker's
**subject**: the workflow, the trap index, the toolchain pin, the source file.
Planting the defect a gate exists to catch and requiring the gate to go red is the
only thing that establishes it can. Breaking the checker instead would answer a
different and much weaker question, because a checker with its matcher removed
reports a clean tree, which is the failure rather than the proof.

WHY EVERY ROW CARRIES `says`. A gate that goes red for the wrong reason passes an
exit-code test exactly as well as one that caught the plant. Each mutation
therefore names a string that must appear in the gate's output, and the harness
refuses a red whose message does not contain it. This is the same rule as
`docs/TRAPS.md`'s *a generic `raises(Exception)` cannot fail for the right
reason*.

WHY SOME ROWS EXPECT GREEN. A gate that reads too much passes the obvious
mutation just as well as one that reads correctly. The block-scalar fix is the
worked example: "scan everything after a `run:`" catches a bogus path in the block
and is wrong, and the mutation that separates it from the correct walk is a
*dedented* line that must **not** be read. Such a row asserts green plus a `says`
carrying the count, because a green run on its own is also what a gate that
stopped looking produces.

WHAT IS COVERED: sixteen of the seventeen Python-backed gates (fifteen of sixteen on
2026-09-02; `untracked` joined on 2026-09-28, covered from its first day).
The exception is `bundleshare`, and the reason is measured rather than assumed.
It needs two things this harness does not do. Its subject is the *built* bundle,
so a mutation would have to run `npm run build` between the edit and the gate ---
each row here runs one gate and nothing else. And the obvious edit does not work:
a 200,000-character exported constant added to `viewercheck.ts` left the family at
151,362 units, unchanged, because Vite tree-shakes an export nothing imports. A
row that reaches it has to grow code that is actually *reached*. Stated this
precisely so the next attempt starts from the second problem rather than the
first, and because a harness that covers most of its population and says nothing
about the rest is the shape this repository keeps finding.

WHAT IT FOUND ON ITS FIRST TWO RUNS. `fetch_pdfium.py --check` printed `TAG` and
never compared it against the installed tree, so it answered `[OK] pdfium
chromium/9999 ... verified` for a tree stamped 7881. And two rows survived as
*variants rather than gaps* --- a doc comment planted at line 1, which is the one
position `check_doc_comments.py` exempts, and a renamed workflow step, which
`check_workflow_parity.py` deliberately ignores because it compares what steps
execute. Both were re-aimed rather than used to strengthen a gate that was right.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
from dataclasses import dataclass
from datetime import date
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import live_output

ROOT = Path(__file__).resolve().parent.parent
GATES = ROOT / "scripts" / "gates.py"

#: A date that has not happened, assembled rather than written down.
#:
#: `scripts/check_dates.py` scans every tracked file for a date later than
#: today, and this file is tracked. So the `dates` mutation below cannot carry
#: its own future date as a literal --- doing so put next year's date into the tree
#: and the gate reported it, correctly, which made the harness's control refuse
#: to run. Same year and day, one year on, so it is in the future whenever this
#: is read and matches nothing when the file is at rest.
AHEAD = f"{date.today().year + 1}-{date.today():%m-%d}"


@dataclass(frozen=True)
class Mutation:
    """One edit to a gate's subject, and what the gate must then say."""

    name: str
    #: The gate in `scripts/gates.py`, run with `--gate`. Exactly one, so a red
    #: cannot come from a neighbour that happens to read the same file.
    gate: str
    #: The file to edit, relative to the repository root.
    path: str
    before: str
    after: str
    #: True when the gate must reject the mutated tree. False for an over-reach
    #: control, where the gate must stay green.
    red: bool
    #: A substring the gate's output must contain, whichever way `red` goes.
    #: Never optional: an exit code alone cannot say the gate failed for the
    #: reason the mutation planted, and a bare green cannot say it looked.
    says: str
    #: Environment to set for the gate's own process, for a gate whose subject
    #: is the environment rather than a file. `check_toolchain.py` is the one:
    #: what it exists to catch is `RUSTUP_TOOLCHAIN` silently overriding the
    #: pin, and there is no edit to any tracked file that produces that.
    #:
    #: A row with `env` set carries no anchor --- `path`, `before` and `after`
    #: are empty --- and `check_mutation_anchors.py` skips it on that condition,
    #: guarded so the skip cannot smuggle through an unanchored file mutation.
    env: dict[str, str] | None = None


#: The `run: |` step in `ci.yml` whose interior these mutations plant into. The
#: `run:` key sits at eight columns, so a line at ten is inside the block and
#: one at eight is not --- which is the whole of the distinction the last of the
#: three tests.
CI_BLOCK = "          openssl version\n"


def _workflow_paths() -> int:
    """How many fixture paths the `fixtures` gate counts on this tree.

    Asked of the gate and not written here: the two rows that read the count
    said 6 and 7 until 2026-10-10, when the tree had 10, and both had been
    reporting SURVIVED since the first step that named another fixture.
    """
    import re
    import subprocess

    said = subprocess.run(
        [sys.executable, str(ROOT / "scripts" / "check_workflow_fixtures.py")],
        capture_output=True,
        text=True,
        check=False,
    ).stdout
    found = re.search(r"all (\d+) workflow fixture path\(s\)", said)
    if not found:
        raise SystemExit(
            "[FAIL] check_workflow_fixtures.py is not green, so its count cannot be read"
        )
    return int(found[1])


WORKFLOW_PATHS = _workflow_paths()
RUST_MINIMUM = tomllib.loads((ROOT / "src-tauri/Cargo.toml").read_text(encoding="utf-8"))[
    "package"
]["rust-version"]

#: The table-of-contents bullet in `docs/TRAPS.md` the two `traps` rows edit.
#: Written out here because both name it and the trailing newline is part of the
#: anchor --- deleting the line is one of the two mutations.
BULLET = "- A `run:` line is not a `run:` step, and the emptiness control could not tell the difference\n"

#: The one `FIXTURES` entry every workflow probe step runs against. Written out
#: here so the row below can comment it out with one anchor and no ambiguity.
ENTRY = '    ("testdata/text-wide.pdf", ["testdata/make_wide_pdf.py", "testdata"]),'

MUTATIONS = [
    Mutation(
        "fixturebytes: trim legitimate zero payload bytes",
        "fixturebytes",
        "testdata/make_incremental_pdf.py",
        "rewritten = to_indefinite(blob, padded=True)",
        "rewritten = to_indefinite(blob.rstrip(bytes([0])))",
        red=True,
        says="test_every_final_byte_survives_reserved_padding",
    ),
    Mutation(
        "fixturebytes: accept nonzero padding",
        "fixturebytes",
        "testdata/make_incremental_pdf.py",
        "not padded or any(der[consumed:])",
        "not padded",
        red=True,
        says="test_outer_lengths_preserve_zero_payload_and_reject_nonzero_padding",
    ),
    # --- the fixture gate, and the blindness that started this file ----------
    Mutation(
        "fixtures: name an ungeneratable fixture inside a `run: |` block",
        "fixtures",
        ".github/workflows/ci.yml",
        CI_BLOCK,
        CI_BLOCK + "            ./probe testdata/no-such-fixture.pdf\n",
        red=True,
        says="testdata/no-such-fixture.pdf",
    ),
    Mutation(
        # Green, and the count is the point: one more says the planted line was
        # *read*. Without this row the one above is satisfied by a gate that
        # rejects the whole file for some unrelated reason.
        "fixtures: a real fixture inside the block must be read, not merely tolerated",
        "fixtures",
        ".github/workflows/ci.yml",
        CI_BLOCK,
        CI_BLOCK + "            ./probe testdata/comments.pdf\n",
        red=False,
        says=f"all {WORKFLOW_PATHS + 1} workflow fixture path(s)",
    ),
    Mutation(
        # The over-reach control. Eight columns is the `run:` key's own indent,
        # so the block has ended and this line is not a command in it. A gate
        # that simply scanned to the end of the file would go red here.
        "fixtures: a line dedented out of the block must not be read",
        "fixtures",
        ".github/workflows/ci.yml",
        " --key p256\n",
        " --key p256\n        ./dedented testdata/no-such-fixture.pdf\n",
        red=False,
        says=f"all {WORKFLOW_PATHS} workflow fixture path(s)",
    ),
    Mutation(
        # The generated list read from the module's tables rather than from its
        # text. Commenting an entry out stops `ci_fixtures.py` writing that
        # file, and six workflow steps run against it -- so the gate must go red
        # naming it. Read as text, the commented line still matches the path
        # pattern, the fixture reads as generated, and this row reports
        # SURVIVED: prose about a fixture and a fixture were the same thing to
        # this gate, on a checker whose other half already scans what executes.
        "fixtures: a fixture the table no longer generates, still named in prose",
        "fixtures",
        "scripts/ci_fixtures.py",
        ENTRY,
        "    # " + ENTRY.strip(),
        red=True,
        says="testdata/text-wide.pdf",
    ),
    Mutation(
        "fixtures: the signing probes need a producer with signed fixtures enabled",
        "fixtures",
        ".github/workflows/ci.yml",
        "scripts/ci_fixtures.py --signed --hostile",
        "scripts/ci_fixtures.py --hostile",
        red=True,
        says="testdata/incr-signed.pdf",
    ),
    # --- the trap index, in both directions ----------------------------------
    # **Both rows aimed at `AGENTS.md` until 2026-09-06**, which is where the
    # index lived. It is now a table of contents at the top of `docs/TRAPS.md`,
    # so the diff runs inside one file and these anchors moved with it. An
    # anchor left behind is invisible in `git status` and only speaks when the
    # harness reaches the row, which is why the `anchors` gate exists.
    Mutation(
        "traps: an entry in docs/TRAPS.md that nothing in the index points at",
        "traps",
        "docs/TRAPS.md",
        BULLET,
        "",
        red=True,
        says="run:",
    ),
    Mutation(
        "traps: an index bullet naming an entry that does not exist",
        "traps",
        "docs/TRAPS.md",
        BULLET,
        "- A trap entry nobody ever wrote, which docs/TRAPS.md cannot possibly hold\n",
        red=True,
        says="A trap entry nobody ever wrote",
    ),
    # --- a date that has not happened yet ------------------------------------
    Mutation(
        # **The date is computed, never written.** A literal future date here is
        # a future date in a tracked file, which is precisely what `check_dates`
        # scans for --- so the row that tests the gate becomes a defect the gate
        # reports, and the harness's control refuses to start. Written as a
        # literal first, and it turned `dates` red on a clean tree.
        #
        # This is the trap about a scanner reading its own exemption table,
        # arriving through a mutation table rather than an allowlist. The fix is
        # to keep the string out of the file: `AHEAD` is built at import.
        "dates: a stamp in the future, which is how 70 of them shipped at once",
        "dates",
        "docs/TRAPS.md",
        "Measured 2026-09-02 by planting",
        f"Measured {AHEAD} by planting",
        red=True,
        says=AHEAD,
    ),
    # --- the toolchain pin ---------------------------------------------------
    # --- the toolchain pin, and the mutation that could not have worked -------
    #
    # **Editing the channel does not test this gate, and trying it installs a
    # toolchain.** The obvious mutation --- change the pin to a version that is
    # not running --- was written first and reported SURVIVED. It had to: rustup
    # *selects* rustc from `rust-toolchain.toml`, so with the file changed to
    # 1.70.0 the gate printed `pinned=1.70.0  rustc=1.70.0` and passed
    # correctly. The comparison is between the pin and a thing the pin decides,
    # which is this repository's *a writer and its own reader agree* arriving in
    # a gate. It also downloaded and installed a complete 1.70.0 toolchain as a
    # side effect, which had to be uninstalled afterwards --- a mutation with a
    # 300 MB footprint outside the repository is its own reason to check what a
    # row actually perturbs before adding it.
    #
    # What the gate does claim is narrower and worth reading exactly: that the
    # rustc *running* is the pinned one. The only thing that makes those differ
    # is `RUSTUP_TOOLCHAIN`, which is why the mutation is environmental. Nightly
    # rather than a version string because it is already installed here for
    # `cargo fuzz`, so this row downloads nothing.
    Mutation(
        "toolchain: RUSTUP_TOOLCHAIN set, which overrides the pin silently",
        "toolchain",
        "",
        "",
        "",
        red=True,
        says="RUSTUP_TOOLCHAIN=nightly",
        env={"RUSTUP_TOOLCHAIN": "nightly"},
    ),
    Mutation(
        "toolchain: Cargo macOS deployment target drifts from Tauri",
        "toolchain",
        ".cargo/config.toml",
        'MACOSX_DEPLOYMENT_TARGET = "13.0"',
        'MACOSX_DEPLOYMENT_TARGET = "11.0"',
        red=True,
        says="Cargo and Tauri macOS deployment targets must match",
    ),
    Mutation(
        "toolchain: Tauri macOS deployment target drifts from Cargo",
        "toolchain",
        "src-tauri/tauri.conf.json",
        '"minimumSystemVersion": "13.0"',
        '"minimumSystemVersion": null',
        red=True,
        says="Cargo and Tauri macOS deployment targets must match",
    ),
    # Below what the locked dependencies declare, as the line was until 2026-12-29.
    Mutation(
        "toolchain: a minimum Rust the locked dependencies refuse",
        "toolchain",
        "src-tauri/Cargo.toml",
        f'rust-version = "{RUST_MINIMUM}"',
        'rust-version = "1.86"',
        red=True,
        says="src-tauri/Cargo.toml says Rust 1.86, but ",
    ),
    # --- the PDFium pin, and the second thing this harness found --------------
    #
    # `--check` printed `TAG` and never compared it against the tree. On
    # 2026-09-02 this row reported SURVIVED with the gate answering
    # `[OK] pdfium chromium/9999 mac-arm64 verified` for an install stamped
    # 7881. The archive digest below it was doing the real work and still is, so
    # nothing was unverified --- what was wrong is that the gate's own output
    # named a version nothing had checked, and the docstring's rule that TAG and
    # PINS move together had nothing enforcing it. `check()` now compares
    # `VERSION.txt`.
    Mutation(
        "pdfium: a TAG the installed tree was not built from",
        "pdfium",
        "scripts/fetch_pdfium.py",
        'TAG = "pdfium-8195-tpdf.2"',
        'TAG = "chromium/9999"',
        red=True,
        says="chromium/9999",
    ),
    # --- a doc comment bound to nothing ---------------------------------------
    Mutation(
        # Two `/** */` blocks in a row: JSDoc binds only the second, silently,
        # and the first documents nothing. The gate's founding scan found 31.
        #
        # **Aimed mid-file on purpose.** Written first against the block at line
        # 1, it reported SURVIVED --- correctly: the module header is the gate's
        # one structural exception, because a file's own header is followed by
        # the first declaration's doc comment in every well-formed module here.
        # A mutation aimed at the single position a rule exempts is the trap
        # about a mutation aimed at code no fixture reaches.
        "docs: a doc comment with another doc comment under it",
        "docs",
        "src/lib/a11y.ts",
        "export function elementFor(tag: string | null): string {",
        "/**\n * An orphan: the block below binds, and this one renders nowhere.\n */\n/**\n * Re-declared for the mutation.\n */\nexport function elementFor(tag: string | null): string {",
        red=True,
        says="a11y.ts",
    ),
    # --- a markup sink in the frontend ----------------------------------------
    Mutation(
        # `docs/THREAT-MODEL.md` T8: no markup-parsing sink anywhere in the
        # frontend, because document text reaches these modules.
        "sinks: an innerHTML assignment in a frontend module",
        "sinks",
        "src/lib/a11y.ts",
        "/**\n * What a screen reader finds when it reaches the document.",
        "const planted = document.body;\nplanted.innerHTML = 'x';\n/**\n * What a screen reader finds when it reaches the document.",
        red=True,
        says="innerHTML",
    ),
    # --- the sink scan reading a call that a formatter wrapped -----------------
    # Each of these is caught by the gate's own self-test and not by the tree:
    # the tree keeps its calls in one layout, and a scan that reads one line at
    # a time passes it whenever no call there happens to be wrapped. The planted
    # files in `SELF_TESTS` hold the wrapped layout whatever the tree's is.
    Mutation(
        "sinks: a call read one line at a time again",
        "sinks",
        "scripts/check_webview_sinks.py",
        '        found.append(re.sub(r"\\s+", " ", text[at : close + 1]))',
        "        found.append(text[at:stop])",
        red=True,
        says="a call wrapped after its `(` with a literal name is not computed",
    ),
    Mutation(
        "sinks: a space after a call's `(` read as a computed name",
        "sinks",
        "scripts/check_webview_sinks.py",
        """re.compile(r"\\.setAttribute\\((?!\\s*[\\"'])""",
        """re.compile(r"\\.setAttribute\\(\\s*(?![\\"'])""",
        red=True,
        says="a space after the `(` is not a computed name",
    ),
    Mutation(
        "sinks: an exemption reaching only the line a wrapped call starts on",
        "sinks",
        "scripts/check_webview_sinks.py",
        "covering = {number: range(number - 1, reaches[number] + 1) for number in flagged}",
        "covering = {number: range(number - 1, number + 1) for number in flagged}",
        red=True,
        says="a marker on a wrapped call's last line exempts that call",
    ),
    Mutation(
        "sinks: an exemption reaching past a wrapped call's last line",
        "sinks",
        "scripts/check_webview_sinks.py",
        "covering = {number: range(number - 1, reaches[number] + 1) for number in flagged}",
        "covering = {number: range(number - 1, reaches[number] + 2) for number in flagged}",
        red=True,
        says="a marker past a call's last line exempts nothing",
    ),
    Mutation(
        "sinks: a call ended at a bracket inside a string",
        "sinks",
        "scripts/check_webview_sinks.py",
        """        if c in "\\"'`":""",
        "        if False:",
        red=True,
        says="a bracket inside a string does not end the call",
    ),
    # --- the two workflows drifting apart -------------------------------------
    Mutation(
        # The founding defect: `release.yml`'s gates job was copied from
        # `ci.yml` and dropped a step, so the release gate was weaker than the
        # gate it exists to satisfy.
        # **A `run:` body, not a step name.** Written first as a rename, it
        # reported SURVIVED --- correctly, because the check compares what the
        # steps *execute* and says so: two step names describing one command are
        # prose. What it exists to catch is the two jobs doing different work.
        "workflows: the gates job running a different command in release.yml",
        "workflows",
        ".github/workflows/release.yml",
        "            brew install qpdf\n",
        "            brew install qpdf --without-the-parity\n",
        red=True,
        says="qpdf",
    ),
    Mutation(
        # The copy of the signing client a release fetches is the one the
        # rehearsal built and proved, so the two workflows have to name the
        # same commit, release and digest.
        "workflows: the signing client pinned to another commit in release.yml",
        "workflows",
        ".github/workflows/release.yml",
        "      SSIGN_REV: 5fd4daf22155b19b645aef3dd467f3c4c9e440b3\n",
        "      SSIGN_REV: 0000000000000000000000000000000000000000\n",
        red=True,
        says="SSIGN_REV differs",
    ),
    Mutation(
        # Both literals said 2 for a day after Ubuntu made CI three legs, so
        # the PyPI publish could never pass and nothing went red.
        "workflows: the publish asking for fewer CI legs than ci.yml has",
        "workflows",
        ".github/workflows/pypi.yml",
        'if [ "$gates" = "4 true" ]; then',
        'if [ "$gates" = "3 true" ]; then',
        red=True,
        says='pypi.yml asks for "3 true"',
    ),
    Mutation(
        "workflows: the release skip asking for more CI legs than ci.yml has",
        "workflows",
        ".github/workflows/release.yml",
        'if [ "$gates" = "4 true" ]; then',
        'if [ "$gates" = "5 true" ]; then',
        red=True,
        says='release.yml asks for "5 true"',
    ),
    # --- the platform set: no arm written as "not these platforms" ------------
    Mutation(
        # The shape that made Linux take an "unsupported platform" stub for
        # installed fonts, "Show in folder" and `tpdf path` without anyone deciding.
        "platforms: a catch-all arm in place of the Linux one",
        "platforms",
        "src-tauri/src/cli/path.rs",
        '/// `PATH`, and until 2026-10-15 this said the macOS sentence there.\n#[cfg(target_os = "linux")]\n',
        '/// `PATH`, and until 2026-10-15 this said the macOS sentence there.\n#[cfg(not(any(target_os = "macos", windows)))]\n',
        red=True,
        says="cli/path.rs",
    ),
    Mutation(
        "platforms: a Linux difference the code marks and the README drops",
        "platforms",
        "README.md",
        " <!-- linux-difference: signing -->",
        "",
        red=True,
        says="signing",
    ),
    # --- an anchor aimed at nothing -------------------------------------------
    Mutation(
        # The gate that guards the other three harnesses. A drifted anchor is
        # invisible in `git status` and the harness only notices when it reaches
        # that row, which is an hour in.
        "anchors: a mutation anchor that no longer occurs in the file it names",
        "anchors",
        "scripts/mutate_python.py",
        'CI_BLOCK = "          openssl version\\n"',
        'CI_BLOCK = "          openssl no-such-command\\n"',
        red=True,
        says="anchor occurs",
    ),
    # --- the rule the front-end anchors are matched by ------------------------
    # `anchors` runs `mutation_anchor.py`'s self-test before counting anything,
    # because a rule degraded in any of these ways still counts every anchor of
    # today's tree once: the tree holds each one byte for byte, so the table
    # alone cannot tell a whitespace-tolerant rule from an exact one, or one
    # that sees a second match from one that stops at the first.
    Mutation(
        "anchors: the anchor rule matches exactly, ignoring nothing",
        "anchors",
        "scripts/mutation_anchor.py",
        "return _tolerant(source, anchor) if tolerant else _exact(source, anchor)",
        "return _exact(source, anchor)",
        red=True,
        says="a rewrapped call is found",
    ),
    Mutation(
        "anchors: the anchor rule takes the first of several matches",
        "anchors",
        "scripts/mutation_anchor.py",
        "    if len(found) != 1:\n",
        "    if not found:\n",
        red=True,
        says="an anchor that is there twice",
    ),
    Mutation(
        "anchors: the anchor rule counts matches without overlap",
        "anchors",
        "scripts/mutation_anchor.py",
        "at = flat.find(needle, at + 1)",
        "at = flat.find(needle, at + len(needle))",
        red=True,
        says="matches are counted overlapping",
    ),
    Mutation(
        "anchors: the anchor rule skips a no-break space",
        "anchors",
        "scripts/mutation_anchor.py",
        'WHITESPACE = " \\t\\r\\n"',
        'WHITESPACE = " \\t\\r\\n\\u00a0"',
        red=True,
        says="a no-break space is not whitespace",
    ),
    Mutation(
        "anchors: the anchor rule drops the anchor's own leading whitespace",
        "anchors",
        "scripts/mutation_anchor.py",
        "spans.append((start - len(before), end + len(after)))",
        "spans.append((start, end + len(after)))",
        red=True,
        says="replaces as str.replace did",
    ),
    # --- the list that answers "how many ways can the webview cause a write" --
    Mutation(
        # `docs/THREAT-MODEL.md` §3's marker is the claim, and the row's count
        # follows it. It was wrong three times in two weeks, always
        # under-claiming, before the gate existed.
        "writers: a writing command missing from the threat model's list",
        "writers",
        "docs/THREAT-MODEL.md",
        "<!-- writers: save_copy save_document extract_pages split_document merge_documents print_document print_prepare redact_copy redact_document redact_raster_copy ocr_copy protect_copy images_to_pdf compress_copy compress_estimate add_text_copy sign_document sign_resume add_validation_data region_save attachment_save graphic_save -->",
        "<!-- writers: save_copy save_document extract_pages split_document merge_documents print_document print_prepare redact_document redact_raster_copy ocr_copy protect_copy images_to_pdf compress_copy compress_estimate add_text_copy sign_document sign_resume add_validation_data region_save attachment_save graphic_save -->",
        red=True,
        says="redact_copy",
    ),
    Mutation(
        # A terminal writer the gate does not know about: the command that
        # reaches only it drops out of the set, and the list then names a
        # command that "reaches no writer". Added with `write_signed`, the tenth.
        "writers: forget the terminal writer signing reaches",
        "writers",
        "scripts/check_writers.py",
        '    "write_signed",\n]',
        "]",
        red=True,
        says="sign_document",
    ),
    # --- a command the window harness neither drives nor excuses --------------
    Mutation(
        # Two commands shipped unclassified on 2026-08-29 because the harness
        # asserting this needs a screen and is run by hand.
        "classified: a registered command in neither probes nor undriven",
        "classified",
        "src/lib/viewercheck/commands.ts",
        # **Two lines, because the id alone occurs twice**: once where the
        # harness registers the command and once in the probe that drives it.
        # The probe is the half that classifies, so the anchor carries the
        # `from:` line under it to name that one.
        '      id: "view.fitWidth",\n      from: () => viewer.setFit("page"),',
        '      id: "view.fitWidthUnclassified",\n      from: () => viewer.setFit("page"),',
        red=True,
        says="view.fitWidth",
    ),
    # --- a callback the component declares and App.svelte never supplies ------
    Mutation(
        # The founding defect: the box shipped inert with three layers of tests
        # green, because nothing looks at the object literal that joins them.
        "wiring: an optional callback dropped from App.svelte's literal",
        "wiring",
        "src/App.svelte",
        "      onMarkRemove: (mark, sweep) => removeNamed(mark, sweep),\n",
        "",
        red=True,
        says="onMarkRemove",
    ),
    # --- the wiring gate finding its blocks by brackets ------------------------
    # Caught by the gate's self-test, which holds a literal in both layouts:
    # the tree in front of the gate is only ever in one of them.
    Mutation(
        "wiring: a block's opener matched with its spacing",
        "wiring",
        "scripts/check_viewer_wiring.py",
        'found = list(re.finditer(lead + r"\\s*".join(tokens), code))',
        "found = list(re.finditer(lead + re.escape(opener), code))",
        red=True,
        says="a literal wrapped by a formatter was not found",
    ),
    Mutation(
        "wiring: keys read at every depth of a block",
        "wiring",
        "scripts/check_viewer_wiring.py",
        'if depth != 1 or c not in "{,;\\n":',
        'if depth < 1 or c not in "{,;\\n":',
        red=True,
        says="an interface's own members read as",
    ),
    Mutation(
        "wiring: an opener that occurs twice taken as one block",
        "wiring",
        "scripts/check_viewer_wiring.py",
        '    if len(found) != 1:\n        raise ValueError(f"`{opener}` occurs',
        '    if not found:\n        raise ValueError(f"`{opener}` occurs',
        red=True,
        says="a marker that occurs twice was taken as one block",
    ),
    # --- the views gate's slot table ------------------------------------------
    Mutation(
        # The emptiness control, fired from the subject: a table with no entry
        # in it must read as a broken scan and never as nothing to check.
        "views: the liveSlots table emptied",
        "views",
        "src/App.svelte",
        "  const liveSlots: Slots<LiveDocument> = {\n",
        "  const liveSlots: Slots<LiveDocument> = {};\n  const liveSlotsUnread = {\n",
        red=True,
        says="no slots found in the liveSlots table -- the scan is broken",
    ),
    Mutation(
        # Caught by the self-test's wrapped table, for the reason the wiring
        # rows above give.
        "views: the slot table read one line at a time again",
        "views",
        "scripts/check_view_after_await.py",
        "    names = []\n    depth = 0\n",
        '    return re.findall(r"^\\s+([A-Za-z_]\\w*): \\{ get:", code[brace:end], re.M)\n    names = []\n    depth = 0\n',
        red=True,
        says="a table wrapped over several lines reads as",
    ),
    # --- a corpus with no stated purpose -------------------------------------
    Mutation(
        # The gate is a set difference between `testdata/*.pdf` and this list,
        # so dropping an entry is the same question from the other side as
        # adding an unclassified fixture --- and it needs no PDF written.
        "corpora: a window corpus with no stated purpose",
        "corpora",
        "scripts/viewer_sweep.py",
        '    ("outline-simple", "the only fixture with an ordinary outline"),\n',
        "",
        red=True,
        says="outline-simple",
    ),
    # --- a vitest suite nobody mutates and nobody excused --------------------
    Mutation(
        # Twelve seconds here against a control pass in the front-end harness,
        # which is the whole reason this gate exists.
        # **The list emptied, since 2026-10-10.** This row emptied `UNMUTATED`
        # until then, which went red while `TEST_FILES` was kept by hand. Since
        # 2026-10-04 that list is every suite on disk `UNMUTATED` does not
        # name, so emptying the exclusions runs more and is rightly green, and
        # the row reported SURVIVED. What the gate still refuses is a harness
        # that runs nothing.
        "mutations: a harness whose list of suites is empty",
        "mutations",
        "scripts/mutate_frontend.py",
        "TEST_FILES = sorted(",
        "TEST_FILES = [] and sorted(",
        red=True,
        says="TEST_FILES is empty",
    ),
    Mutation(
        # The ceiling on one harness file, at a value the tree already passes:
        # five row parts sit between 2,500 and 3,000 lines.
        "mutations: a harness ceiling the row parts are already over",
        "mutations",
        "scripts/check_mutation_test_files.py",
        "HARNESS_CEILING = 3_000",
        "HARNESS_CEILING = 2_500",
        red=True,
        says="over 2,500",
    ),
    Mutation(
        # The emptiness control: patterns that find nothing must not pass.
        "mutations: a harness ceiling that measures no file",
        "mutations",
        "scripts/check_mutation_test_files.py",
        '    "scripts/mutation_rows/**/*.py",\n',
        '    "scripts/no_such_folder/**/*.py",\n',
        red=True,
        says="found nothing",
    ),
    # --- the notices file going stale ----------------------------------------
    Mutation(
        # A hand-maintained notices file is wrong the first time a dependency
        # changes and nothing says so, which is why this is generated.
        "notices: a THIRD-PARTY-NOTICES.md that no longer matches the tree",
        "notices",
        "THIRD-PARTY-NOTICES.md",
        "# Third-party notices\n",
        "# Third-party notices, edited by hand so the file is now stale\n",
        red=True,
        says="THIRD-PARTY-NOTICES.md",
    ),
    # --- the population, not the defect --------------------------------------
    #
    # Every other row here plants a defect in a file the gate already reads, so
    # none of them can see a gate whose *population* shrank to nothing. This one
    # asks the other question, and it found `check_dates.py` answering
    # `[OK] no date ahead of 2026-09-02 in 0 tracked text files` and exiting 0 ---
    # the count printed honestly and asserted by nothing.
    #
    # `GIT_INDEX_FILE` at a path that does not exist makes `git ls-files` print
    # nothing and exit 0, which is the case the error branch cannot catch: git
    # succeeded. No fixture and no temporary repository, so it is portable.
    Mutation(
        "dates: a tracked-file listing that succeeds and is empty",
        "dates",
        "",
        "",
        "",
        red=True,
        says="listed no file at all",
        env={"GIT_INDEX_FILE": "/tmp/tpdf-no-such-index"},
    ),
    # The same empty index, aimed at `untracked`: with no index, every file in
    # the tree is untracked, which is the defect the gate exists to report. No
    # file is created, so a killed run leaves nothing behind.
    Mutation(
        "untracked: every file on disk untracked",
        "untracked",
        "",
        "",
        "",
        red=True,
        says="untracked file(s) that are not ignored",
        env={"GIT_INDEX_FILE": "/tmp/tpdf-no-such-index"},
    ),
    # --- the emptiness controls, fired ----------------------------------------
    #
    # A sweep on 2026-09-02 found that fifteen of the sixteen gates already carry
    # an `if not <population>` refusal --- `check_dates.py` was the exception and
    # the row above closes it. Reading them is not evidence that they fire, and
    # this repository's whole position is that a control never shown to fire is
    # indistinguishable from one that keeps passing.
    #
    # These rows point a gate's population **root** at a directory that holds
    # nothing. That is a perturbation of the checker rather than of its subject,
    # which every other row here avoids on purpose --- and it is the right
    # instrument for exactly this question, because the real tree cannot be
    # emptied and "what does this answer when the scan returns nothing" is the
    # claim under test. Each names the control's own words in `says`, so a red
    # for any other reason is not accepted.
    Mutation(
        "docs: the frontend scan pointed at nothing",
        "docs",
        "scripts/check_doc_comments.py",
        'SRC = ROOT / "src"',
        'SRC = ROOT / "no-such-directory"',
        red=True,
        says="no .ts or .svelte files",
    ),
    Mutation(
        "docs: the Rust scan pointed at nothing",
        "docs",
        "scripts/check_doc_comments.py",
        'RUST = ROOT / "src-tauri" / "src"',
        'RUST = ROOT / "no-such-directory"',
        red=True,
        says="no .rs files",
    ),
    Mutation(
        "sinks: the frontend roots pointed at nothing",
        "sinks",
        "scripts/check_webview_sinks.py",
        'ROOTS = [ROOT / "src"]',
        'ROOTS = [ROOT / "no-such-directory"]',
        red=True,
        says="no `setAttribute(` call found anywhere in the frontend",
    ),
    Mutation(
        "classified: the command registry pointed at nothing",
        "classified",
        "scripts/check_classified.py",
        'REGISTRY = ROOT / "src" / "lib" / "appcommands.ts"',
        'REGISTRY = ROOT / "docs" / "TRAPS.md"',
        red=True,
        says="no command ids found",
    ),
    Mutation(
        # The message this names has changed twice, and `says` is the whole
        # reason that mattered rather than passing unnoticed: a red for the
        # wrong reason satisfies an exit-code test exactly as well as a red for
        # the planted one, so a `says` of "[FAIL]" would have accepted either.
        #
        # While the index lived in `AGENTS.md` the index-versus-corpus set
        # difference fired first, one message per bullet, and the entries guard
        # never spoke. Both populations now come out of the file this points at,
        # so pointing it at `LICENSE` empties both and the emptiness control is
        # what prints --- which is the refusal this row was always about.
        "traps: the trap corpus pointed at a file with no entries in it",
        "traps",
        "scripts/check_trap_index.py",
        'TRAPS = ROOT / "docs" / "TRAPS.md"',
        'TRAPS = ROOT / "LICENSE"',
        red=True,
        says="entries found in LICENSE",
    ),
    Mutation(
        # Any answer of the launch check counting as `current` is the defect
        # this gate exists for: a failed or stalled check would then be
        # started again until a later run passed over it.
        "updatelog: a failed launch check earns a second start",
        "updatelog",
        "scripts/update_log.py",
        'return bool(launches) and launches[-1].rstrip().endswith(": current")',
        "return bool(launches)",
        red=True,
        says="test_a_failed_or_stalled_launch_check_is_a_finding",
    ),
    Mutation(
        # A pass on the second start reported like a pass on the first is the
        # defect the first-launch result exists for: the miss a reader would
        # have had disappears from the run's last line.
        "updatelog: a second start reads as a first-launch pass",
        "updatelog",
        "scripts/update_log.py",
        "        if self.second_offer is None:\n",
        "        if True:\n",
        red=True,
        says="test_a_pass_on_the_second_start_is_reported_as_a_first_launch_miss",
    ),
    Mutation(
        # One attempt is what a reset connection broke in the Windows engine
        # build of 2026-12-20.
        "pdfiumbuild: an interrupted download is not asked for again",
        "pdfiumbuild",
        "scripts/fetch_file.py",
        "ATTEMPTS = 3",
        "ATTEMPTS = 1",
        red=True,
        says="test_a_reset_in_the_middle_starts_again_from_an_empty_file",
    ),
    # --- the ruff gate ---------------------------------------------------------
    # One row for each half, lint and format, since a run that stopped after
    # the first would keep the gate green for the second. Then the two things
    # `ruff.toml` leaves out of the formatter: the mutation tables must still
    # be linted, and a table's own layout must not be called unformatted.
    Mutation(
        "ruff: an import nothing uses",
        "ruff",
        "scripts/run_ruff.py",
        "import argparse\nimport re\n",
        "import argparse\nimport json\nimport re\n",
        red=True,
        says="F401",
    ),
    Mutation(
        "ruff: a line the formatter writes differently",
        "ruff",
        "scripts/run_ruff.py",
        'PIN_FILE = ROOT / "scripts" / "fixture-tools.txt"',
        'PIN_FILE = ROOT / "scripts"  /  "fixture-tools.txt"',
        red=True,
        says="1 file would be reformatted",
    ),
    Mutation(
        "ruff: an import nothing uses in a mutation table",
        "ruff",
        "scripts/mutation_rows/rust/r06_signing.py",
        "from .base import Mutation\n",
        "import json\n\nfrom .base import Mutation\n",
        red=True,
        says="F401",
    ),
    Mutation(
        # Green: the tables are excluded from the formatter, so a layout it
        # would rewrite there is not a finding.
        "ruff: a mutation table is not held to the formatter's layout",
        "ruff",
        "scripts/mutation_rows/rust/r06_signing.py",
        "ROWS: list[Mutation] = []",
        "ROWS: list[Mutation]  =  []",
        red=False,
        says="files already formatted",
    ),
    Mutation(
        "ruff: a version range read as a pin",
        "ruff",
        "scripts/run_ruff.py",
        'r"^ruff==(\\S+)$"',
        'r"^ruff[=>]=(\\S+)$"',
        red=True,
        says="a range instead of a pin is accepted",
    ),
    # The mode check reads git's recorded mode, so it fires on Windows, where
    # Ruff's EXE001 cannot see an executable bit. The text is the check's own,
    # so on a POSIX host, where EXE001 fires too, a dropped call still fails.
    Mutation(
        "ruff: a shebang on a file git records as not executable",
        "ruff",
        "scripts/check_worktree.py",
        '"""Verify the remote runner\'s reusable checkout before replacing its tracked files."""',
        '#!/usr/bin/env python3\n"""Verify the remote runner\'s reusable checkout before replacing its tracked files."""',
        red=True,
        says="scripts/check_worktree.py: has a shebang but git records 100644",
    ),
    # --- the packages gate ------------------------------------------------------
    # Without minisign on PATH, publish_release.py downloaded every package and
    # then died in subprocess with a bare FileNotFoundError (2026-12-09). The
    # guard names the tool before the first GitHub call.
    Mutation(
        "packages: the publish helper no longer asks for minisign first",
        "packages",
        "scripts/publish_release.py",
        'if not rehearsal and shutil.which("minisign") is None:',
        "if False:",
        red=True,
        says="mode='no-minisign'",
    ),
    # --- the pyright gate -------------------------------------------------------
    # The runner is its own subject here: it is one of the files Pyright reads,
    # and an edit to it changes no other gate's result.
    Mutation(
        "pyright: a value of the wrong type",
        "pyright",
        "scripts/run_pyright.py",
        "ROOT = Path(__file__).resolve().parent.parent",
        "ROOT: int = Path(__file__).resolve().parent.parent",
        red=True,
        says="[reportAssignmentType]",
    ),
    Mutation(
        # What the three runs are for: an error in the Windows branch, found
        # on whichever machine runs the gate. Planted in a script the gates
        # never execute: until 2026-12-09 it was in `run_pyright.py`, whose
        # Windows branch runs on Windows, so there the runner crashed on the
        # error before Pyright could report it, and the row failed on Windows.
        "pyright: an error only the Windows branch holds",
        "pyright",
        "scripts/screenshots.py",
        '    if sys.platform == "win32":\n        return windows_window_of(pid, deadline)\n',
        '    if sys.platform == "win32":\n        return windows_window_of(pid, deadline).nothing()\n',
        red=True,
        says="[reportAttributeAccessIssue] (as Windows)",
    ),
    Mutation(
        "pyright: a misspelt neighbour is not taken for a third-party package",
        "pyright",
        # Not the runner: an import it cannot resolve stops it before it reads anything.
        "scripts/run_ruff.py",
        "import argparse\nimport re\n",
        "import argparse\nimport tabs_chek\nimport re\n",
        red=True,
        says='Import "tabs_chek" could not be resolved',
    ),
    Mutation(
        "pyright: a third-party package nothing imports stays in the table",
        "pyright",
        "scripts/run_pyright.py",
        '        "websocket",\n',
        '        "websocket",\n        "zzz_nothing",\n',
        red=True,
        says="THIRD_PARTY names zzz_nothing, which no file imports",
    ),
    Mutation(
        "pyright: a file with no platform finding is named for one platform",
        "pyright",
        "scripts/run_pyright.py",
        '    "scripts/win_worker_exit.py": "Windows",\n',
        '    "scripts/win_worker_exit.py": "Windows",\n    "scripts/gates.py": "Windows",\n',
        red=True,
        says="ONLY names scripts/gates.py, which has no finding as another platform",
    ),
    Mutation(
        # The table is what keeps a Windows script green on the other two, so
        # without its entry the script's findings come back, and only there.
        "pyright: a Windows script is checked as every platform",
        "pyright",
        "scripts/run_pyright.py",
        '    "scripts/win_worker_exit.py": "Windows",\n',
        "",
        red=True,
        says='"WinError" is not a known attribute of module "ctypes" [reportAttributeAccessIssue] (as Darwin, Linux)',
    ),
    Mutation(
        "pyright: every unresolved import is taken for a third-party package",
        "pyright",
        "scripts/run_pyright.py",
        "        if package in third_party:",
        "        if package:",
        red=True,
        says="self-test: the Mac run keeps",
    ),
]


def gate(name: str, env: dict[str, str] | None = None) -> tuple[int, str]:
    """Run one gate and return its status and its combined output."""
    environ = dict(os.environ)
    if env:
        environ.update(env)
    done = subprocess.run(
        [sys.executable, str(GATES), "--gate", name],
        cwd=ROOT,
        capture_output=True,
        text=True,
        # A gate quotes the tree back at you -- trap titles, licence texts, a
        # crate's copyright line -- and `text=True` alone decodes that with the
        # locale codec. On Windows that is cp1252, which cannot map every byte
        # a UTF-8 source file holds, and the harness would then die on the
        # gate's *output* rather than report what the gate said.
        encoding="utf-8",
        errors="replace",
        env=environ,
        check=False,
    )
    return done.returncode, done.stdout + done.stderr


def main() -> int:
    # Before anything prints: a redirected run is block-buffered otherwise, and
    # a harness that writes nothing until it exits is one whose transcript is
    # lost the moment it is interrupted.
    live_output.stream_results()
    parser = argparse.ArgumentParser()
    parser.add_argument("--list", action="store_true")
    # Repeatable, and every value must match something. A plain string option
    # keeps the LAST of several and silently discards the rest, which is how
    # `mutate_rust.py` once reported `all 1 mutations caught` for three filters.
    parser.add_argument(
        "--only",
        action="append",
        default=[],
        metavar="TEXT",
        help="run mutations whose name contains this; repeatable",
    )
    args = parser.parse_args()

    unmatched = [f for f in args.only if not any(f.lower() in m.name.lower() for m in MUTATIONS)]
    if unmatched:
        for f in unmatched:
            print(f"[FAIL] no mutation matches {f!r}")
        print(
            "[FAIL] a filter that selects nothing is a filter that proved nothing, "
            "and the mutations the other filters did select do not make up for it"
        )
        return 1
    chosen = [
        m for m in MUTATIONS if not args.only or any(f.lower() in m.name.lower() for f in args.only)
    ]

    if args.list:
        for mutation in chosen:
            want = "red" if mutation.red else "green"
            print(f"{mutation.name}  ->  {mutation.gate} must be {want}, saying: {mutation.says}")
        return 0
    if not chosen:
        # Not exit 0. "Nothing to run" and "everything passed" are different
        # facts, and a caller reading only the status must not be told the
        # second when this is the first.
        print(f"[FAIL] no mutation matches {args.only!r}")
        return 1

    # The control, and it is per gate rather than for the suite: a gate already
    # red on a clean tree makes every `red=True` row below pass for free, which
    # is a harness agreeing with itself.
    print("--- control: every gate under test must be green before anything is broken", flush=True)
    for name in sorted({m.gate for m in chosen}):
        code, out = gate(name)
        if code != 0:
            print(
                f"[FAIL] gate {name!r} is already red on a clean tree, so nothing below is readable"
            )
            print(out[-2000:])
            return 1
        print(f"[OK]   control green: {name}", flush=True)

    problems = 0
    with tempfile.TemporaryDirectory(prefix="tpdf-mutate-py-") as scratch:
        for index, mutation in enumerate(chosen):
            if not mutation.before:
                # An environment mutation: nothing on disk moves, so there is
                # nothing to back up and nothing to restore. Guarded on `env`
                # rather than on the empty anchor alone, because a file mutation
                # that lost its anchor would otherwise land here and be reported
                # as a clean pass.
                if not mutation.env:
                    print(
                        f"[FAIL] {mutation.name}: no anchor and no env -- this row "
                        "perturbs nothing and cannot fail"
                    )
                    problems += 1
                    continue
                code, out = gate(mutation.gate, mutation.env)
                caught = (code != 0) if mutation.red else (code == 0)
                if caught and mutation.says in out:
                    print(f"[OK]   {mutation.name}", flush=True)
                else:
                    print(
                        f"[FAIL] {mutation.name}: gate {mutation.gate!r} exited {code} "
                        f"and {'said' if mutation.says in out else 'never said'} "
                        f"{mutation.says!r}",
                        flush=True,
                    )
                    problems += 1
                continue
            target = ROOT / mutation.path
            # Copied aside and written *back*, never moved: `docs/TRAPS.md`
            # records a restore-by-move that left the mutated build in place.
            backup = Path(scratch) / f"{index}.bak"
            shutil.copy2(target, backup)
            try:
                # Bytes, decoded explicitly. `read_text` uses the locale codec,
                # and these subjects hold em dashes and other non-ASCII that
                # cp1252 cannot round-trip. Newlines are normalised for matching
                # only, because the anchors are written with "\n" and several
                # span lines; the file's own convention goes back on the way out.
                raw = target.read_bytes().decode("utf-8")
                crlf = "\r\n" in raw
                flat = raw.replace("\r\n", "\n")
                found = flat.count(mutation.before)
                if found != 1:
                    print(
                        f"[FAIL] {mutation.name}: anchor occurs {found}x in "
                        f"{mutation.path}, expected 1 -- this mutation is aimed at nothing"
                    )
                    problems += 1
                    continue
                edited = flat.replace(mutation.before, mutation.after)
                out_text = edited.replace("\n", "\r\n") if crlf else edited
                target.write_bytes(out_text.encode("utf-8"))

                code, out = gate(mutation.gate)
                caught = (code != 0) if mutation.red else (code == 0)
                spoke = mutation.says in out
                if caught and spoke:
                    print(f"[OK]   {mutation.name}", flush=True)
                elif not caught:
                    want = "red" if mutation.red else "green"
                    print(
                        f"[FAIL] {mutation.name}: gate {mutation.gate!r} exited "
                        f"{code}, and this mutation requires it to be {want}",
                        flush=True,
                    )
                    problems += 1
                else:
                    print(
                        f"[FAIL] {mutation.name}: gate {mutation.gate!r} went the right "
                        f"way but never said {mutation.says!r} -- so it did not do so "
                        "for the reason this mutation planted",
                        flush=True,
                    )
                    problems += 1
            finally:
                # Written back rather than copied back: `shutil.copy2` preserves
                # the backup's mtime, and a restored file older than something
                # built from the mutated one serves the mutation.
                target.write_bytes(backup.read_bytes())

    if problems:
        print(
            f"\n[FAIL] {problems} of {len(chosen)} mutations were not caught by the gate named for them"
        )
        return 1
    print(f"\n[OK] all {len(chosen)} mutations caught by the gate named for them")
    return 0


if __name__ == "__main__":
    sys.exit(main())
