#!/usr/bin/env python3
"""Generates the test fixtures a hosted runner can build, for every workflow.

`testdata/*.pdf` is gitignored and generated, and several unit tests read a
fixture and skip when it is absent --- correctly, but a run where every fixture
is missing then looks exactly like a run where every one passed. `print.rs`
guards that with `assert!(examined > 0)`, so a workflow that never generates
anything goes red rather than quietly testing nothing.

That assertion has now caught the same gap twice, which is why this script
exists rather than a third copy of the list. The first time was CI's own first
run. The second was 2026-08-03: `release.yml`'s gates job was written from
`ci.yml` and lost the fixture step in the copy, so
`a_third_parser_checks_a_job_built_from_a_document_we_did_not_write` --- which
needs `rotated.pdf` --- failed on the release runner while passing on the CI
runner and locally, and the *release* gate was therefore weaker than the gate it
exists to satisfy. `AGENTS.md` records that rule about hand-copied commands
losing a flag; here the copy lost an entire step, which is the same failure with
more of it missing.

So both workflows call this, and the list of what a runner generates lives in
exactly one place. Adding a fixture here reaches every workflow at once.

WHAT THIS DELIBERATELY DOES NOT GENERATE, so the gap is stated rather than
discovered:

  * anything from `make_text_pdf.py` (text-base14, text-truetype, text-cid,
    text-marked) --- it needs fonttools and embeds a *system* font, which differs
    per runner and would make fixture-dependent assertions depend on the image.
  * `text-heavy.pdf`, which **no script writes**: it is a real document, supplied
    by hand, and `BUILD.md` says so. A runner cannot have it and neither can a
    fresh checkout.

    Those three lines read "anything from `make_text_pdf.py` (text-heavy,
    outline-hostile, hostile-filters)" until 2026-08-19, and that script writes
    none of the three. The reading it invited is the expensive one: that
    `text-heavy.pdf` is generatable and merely excluded here, when in fact
    nothing anywhere can produce it.
  * nothing, as of 2026-09-02, from `make_hostile_pdf.py`. That line read "it
    shells out to qpdf, which is not installed on a hosted runner", which was
    true and was also the reason `sanitize-rewrite` --- the harness
    `docs/PLAN.md` Phase 3 states its exit criterion in terms of --- ran on no
    machine but a developer's. qpdf is installed by both workflows now and the
    corpus is behind `--hostile` below.
  * `incr-scan-5p.pdf` --- `make_incremental_pdf.py` writes ~550 MB on purpose
    and needs pyhanko.

Tests wanting those still skip on a runner and are covered locally, per
`BUILD.md`. The default generators use only the standard library.

`--signed` adds another group, and it is the one that needs something installed:
`make_incremental_pdf.py` and pyhanko, for the fixtures carrying a real
signature and the two carrying real encryption --- `SIGNED` below is the list,
and no count is written here because the last one written ("nine") went stale
the day six more joined. Without that flag nothing here needs anything but the
standard library, which is what the paragraph above promises. `make_comments_pdf.py` imports `make_text_pdf.py` for its PDF writer and
is still dependency-free: that module reaches for fonttools inside the function
that embeds a font, which nothing here calls. `make_links_pdf.py` imports it
for the same writer and is dependency-free for the same reason.

Usage: scripts/ci_fixtures.py [--check] [--signed] [--hostile]

  --check  report which fixtures are nonempty files and exit non-zero if any
           fail that check, without generating anything. For asking whether a machine
           is ready rather than making it so.
"""

from __future__ import annotations

import argparse
import pathlib
import subprocess
import sys

#: Repository root, from this file rather than from the working directory --- a
#: workflow runs from the root but a person may not.
ROOT = pathlib.Path(__file__).resolve().parent.parent

#: Each entry is the artifact and the command that produces it, argv-style so no
#: shell is involved. The interpreter is this one, so a venv is honoured.
FIXTURES: list[tuple[str, list[str]]] = [
    ("testdata/form.pdf", ["testdata/make_form_pdf.py", "testdata/form.pdf"]),
    (
        "testdata/form-beside.pdf",
        ["testdata/make_form_pdf.py", "--second-field", "testdata/form-beside.pdf"],
    ),
    ("testdata/outline-simple.pdf", ["testdata/make_outline_pdf.py", "testdata"]),
    ("testdata/outline-labels.pdf", ["testdata/make_outline_pdf.py", "testdata"]),
    ("testdata/outline-hostile.pdf", ["testdata/make_outline_pdf.py", "testdata"]),
    # What the screen-reader walks redact to get a report that is not verified.
    ("testdata/redact-pages.pdf", ["testdata/make_redact_pages_pdf.py"]),
    ("testdata/tagged.pdf", ["testdata/make_tagged_pdf.py", "testdata"]),
    ("testdata/rotated.pdf", ["testdata/make_rotated_pdf.py", "testdata"]),
    ("testdata/comments.pdf", ["testdata/make_comments_pdf.py", "testdata"]),
    # Written by the same run as the line above; listed so that a check for
    # its presence is a check for the file rather than for its sibling.
    ("testdata/comments-rotated.pdf", ["testdata/make_comments_pdf.py", "testdata"]),
    ("testdata/links.pdf", ["testdata/make_links_pdf.py", "testdata"]),
    # Pure Python, no dependency and no system font: a runner can build it, and
    # `redact-apply-probe`'s form section skips without it.
    (
        "testdata/form-xobject.pdf",
        ["testdata/make_form_xobject_pdf.py", "testdata/form-xobject.pdf"],
    ),
    # Also pure Python. Its images are deliberately UNCOMPRESSED, so a probe can
    # grep the written file for their pixels -- "the page stopped drawing it" and
    # "the bytes have left the file" are different claims and only the second is
    # a redaction.
    (
        "testdata/image-region.pdf",
        ["testdata/make_image_pdf.py", "testdata/image-region.pdf"],
    ),
    # A page tree that states the four inheritable attributes on the node above
    # its pages rather than on them. Nothing else in the corpus does, so every
    # other fixture is blind to a copy that lifts a page out of the tree that
    # supplies its size --- which is what `merge-probe` measures and what a
    # mutation of `pagetree::detached_page` could not fail against before it.
    ("testdata/inherited.pdf", ["testdata/make_inherited_pdf.py", "testdata"]),
    # The cross-reference `/W` that aborts whatever parses it --- residual risk
    # 21, found by fuzzing on 2026-09-01. Pure Python and 333 bytes, so a runner
    # can build it, and `worker-probe` skips its two containment checks without
    # it. ⚠ Nothing may open this with a parser it minds losing: the abort is
    # `handle_alloc_error` and no guard catches it --- which is why it lives in
    # `testdata/abort/` rather than beside the others, out of reach of every
    # `testdata/*.pdf` sweep, since `read_dir` is not recursive.
    (
        "testdata/abort/xref-bomb.pdf",
        ["testdata/make_xref_bomb_pdf.py", "testdata/abort/xref-bomb.pdf"],
    ),
    # Written by the same run as the line above; listed so a check for its
    # presence is a check for the file rather than for its sibling.
    ("testdata/links-rotated.pdf", ["testdata/make_links_pdf.py", "testdata"]),
    ("testdata/links-fit-operands.pdf", ["testdata/make_links_pdf.py", "testdata"]),
    ("testdata/links-cropped.pdf", ["testdata/make_links_pdf.py", "testdata"]),
    (
        "testdata/vector-multi.pdf",
        ["testdata/make_vector_pdf.py", "testdata/vector-multi.pdf", "200000", "12"],
    ),
    # Base-14 Helvetica on a 1684 pt sheet: no embedded font, so unlike the four
    # in `make_text_pdf.py` this one is dependency-free and a runner can build
    # it. That is why it is its own script rather than a fifth builder there.
    ("testdata/text-wide.pdf", ["testdata/make_wide_pdf.py", "testdata"]),
]

#: The signed fixtures, which need **pyhanko** and are behind `--signed`.
#:
#: Kept apart from the list above because that one is dependency-free and this
#: one is not: a caller must install pyhanko first, and the flag is what says so
#: out loud rather than leaving a runner to discover it as an ImportError. What
#: does *not* differ is where the list lives --- adding a signed fixture reaches
#: both workflows from here, which is the rule the release job broke once by
#: being written from CI's file rather than calling the same script.
#:
#: Every one comes from a single run of `make_incremental_pdf.py`, and one of its
#: outputs is deliberately not asked for: `incr-scan-*.pdf` is hundreds of
#: megabytes (`--scan-pages` with no values skips it).
#:
#: **The two encrypted fixtures joined this list on 2026-08-23**, when they
#: stopped being built with qpdf. A hosted runner has no qpdf, so until then
#: nothing that needed an encrypted document could be checked anywhere but on a
#: developer machine --- which covered the save path's encryption guard, and that
#: guard was wrong for four weeks with every gate green. pyhanko writes them now,
#: and pyhanko is what this group already installs.
SIGNED: list[tuple[str, list[str]]] = [
    (f"testdata/{name}.pdf", ["testdata/make_incremental_pdf.py", "testdata", "--scan-pages"])
    for name in (
        "incr-encrypted-open",
        "incr-encrypted-pw",
        "incr-signed",
        "incr-certified-1",
        "incr-certified-2",
        "incr-certified-3",
        "incr-certified-3-indirect",
        "incr-timestamped",
        # A document timestamp, 2026-09-28: the token is the field's whole
        # value, and `integrity/token.rs` checks its imprint over the range.
        "incr-doc-timestamped",
        # PAdES B-LT, 2026-09-28: a /DSS of certificates, OCSP responses and a
        # revocation list, which `revocation.rs` reads.
        "incr-lt",
        "incr-two-signers",
        "incr-ber",
        "signed-nested-field",
        # The integrity verdict's corpus, 2026-09-26: one fixture per signature
        # scheme `integrity.rs` implements beyond RSA PKCS#1 v1.5 over SHA-256,
        # and the two rewrites that make its refusals discriminate.
        "signed-p256",
        "signed-p384",
        "signed-pss",
        "signed-sha1",
        "signed-altered",
        "signed-broken",
    )
]


#: The hostile corpus, which needs **qpdf** and is behind `--hostile`.
#:
#: Apart for the same reason `SIGNED` is: it needs something installed, and the
#: flag is what says so out loud rather than leaving a runner to discover it as
#: a `FileNotFoundError` naming `CreateProcess`. Only `hostile-encrypted.pdf`
#: needs qpdf to be *written* --- `make_hostile_pdf.py` refuses by name if it is
#: absent --- but `sanitize-rewrite` runs two of its six routes through qpdf and
#: checks every output with `qpdf --check`, so the tool is a run-time dependency
#: of the harness as much as a build-time one of the corpus.
#:
#: `hostile-manifest.json` is listed last and is not a PDF: it is what the
#: harness actually reads, and a run that produced fifteen documents and no
#: manifest would fail inside the harness with a message about a missing file
#: rather than here, where the generator that should have written it is named.
HOSTILE: list[tuple[str, list[str]]] = [
    (f"testdata/{name}", ["testdata/make_hostile_pdf.py", "testdata"])
    for name in (
        "hostile-orphan.pdf",
        "hostile-orphan-cycle.pdf",
        "hostile-stale.pdf",
        "hostile-trailing.pdf",
        "hostile-objstm.pdf",
        "hostile-attachment.pdf",
        "hostile-metadata.pdf",
        "hostile-unused-form.pdf",
        "hostile-nested-form.pdf",
        "hostile-ocg.pdf",
        "hostile-structure.pdf",
        "hostile-bomb.pdf",
        "hostile-filters.pdf",
        "hostile-scan.pdf",
        "hostile-encrypted.pdf",
        "hostile-manifest.json",
    )
]


def check(wanted: list[tuple[str, list[str]]]) -> int:
    """Reports which fixtures are present. Non-zero if any is missing."""
    missing = 0
    for artifact, _ in wanted:
        path = ROOT / artifact
        if path.is_file() and path.stat().st_size > 0:
            print(f"[OK]   {artifact} ({path.stat().st_size:,} bytes)")
        else:
            print(f"[FAIL] {artifact} is missing, empty or not a regular file")
            missing += 1
    return 1 if missing else 0


def generate(wanted: list[tuple[str, list[str]]]) -> int:
    """Runs every generator. A generator that fails stops the run."""
    groups: dict[tuple[str, ...], list[pathlib.Path]] = {}
    for artifact, argv in wanted:
        groups.setdefault(tuple(argv), []).append(ROOT / artifact)
    for command, outputs in groups.items():
        print(f"[..]   {command[0]}", flush=True)
        # These are generated fixtures. A producer may skip one and still exit 0.
        for output in outputs:
            output.unlink(missing_ok=True)
        result = subprocess.run([sys.executable, *command], cwd=ROOT, check=False)
        if result.returncode:
            print(f"[FAIL] {command[0]} exited {result.returncode}")
            return result.returncode
        for output in outputs:
            if not output.is_file() or output.stat().st_size == 0:
                print(f"[FAIL] {command[0]} did not produce {output.relative_to(ROOT)}")
                return 1
            print(f"[OK]   {output.relative_to(ROOT)} ({output.stat().st_size:,} bytes)")
    return 0


def main() -> int:
    """Parses the one flag and dispatches."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="report which fixtures exist instead of generating them",
    )
    parser.add_argument(
        "--signed",
        action="store_true",
        help="include the signed fixtures, which need pyhanko installed",
    )
    parser.add_argument(
        "--hostile",
        action="store_true",
        help="include the hostile corpus, which needs qpdf on PATH",
    )
    args = parser.parse_args()
    wanted = list(FIXTURES)
    if args.signed:
        wanted += SIGNED
    if args.hostile:
        wanted += HOSTILE
    return check(wanted) if args.check else generate(wanted)


if __name__ == "__main__":
    sys.exit(main())
