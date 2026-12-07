"""Finding a mutation's anchor in a front-end file, whatever its layout.

WHY THIS EXISTS. A mutation is located by its `before` string, which must occur
exactly once in the file it names. Until December 2026 that was `str.count` and
`str.replace`, so an anchor was a claim about the file's *bytes*: its
indentation, where its lines wrap, the spaces inside its braces. A trial run of
a formatter over `src/` broke 245 of the 2,440 anchors of the frontend and
viewer tables, and 174 of them differed from the formatted source in nothing
but whitespace. Every one of those mutations was still the same edit to the
same program; only the search for it had stopped working.

So for those two tables an anchor matches where its non-whitespace characters
occur contiguously in the source once all whitespace is ignored on both sides.
The other 71 differed in a token the formatter adds or removes (a trailing
comma, redundant parentheses, parentheses round one arrow parameter); no
matching rule absorbs those safely, so those rows are re-aimed by hand to avoid
the token instead.

THE RULE, in full, because every caller depends on all of it:

  * **Whitespace is exactly space, tab, CR and LF.** Not `str.isspace`, which
    would also skip a no-break space inside a string literal and so match an
    anchor against text that renders differently.
  * **Exactly one match is required.** Zero is a drifted anchor, more than one
    an anchor that cannot place its edit, and an anchor with no non-whitespace
    character at all would match everywhere; each is an `AnchorError` with its
    own message, never a skip.
  * **Matches are counted overlapping**, so `aa` in `aaa` is two, not one: a
    non-overlapping count could call an anchor unique that has two places.
  * **There is no exact-match-first shortcut.** One rule, in every state of the
    tree. An anchor that is unique today only by its indentation is reported as
    ambiguous now, and given more context, rather than breaking on the day the
    indentation changes.
  * **The replaced span** runs from the first to the last matched
    non-whitespace character, extended on each side over the source whitespace
    that equals the anchor's own leading or trailing whitespace: the longest
    suffix of the anchor's leading whitespace that sits directly before the
    span, and the longest prefix of its trailing whitespace directly after.
    That extension is what makes a source holding the anchor byte for byte give
    a result byte-identical to `source.replace(before, after)`, so on today's
    tree the migration changes no mutated file at all.

WHICH TABLES. `TOLERANT_TABLES` names them, here and only here, so the `anchors`
and `types` gates and the harnesses cannot disagree about a file: the comment in
`check_mutation_anchors.py` records what a gate reading its subject differently
from the harness cost. The Rust and Python tables keep exact matching. Rust has
a canonical form already (`cargo fmt` is a gate), and in Python indentation is
syntax, so ignoring it would let an anchor match a line at the wrong depth.

Callers normalise CRLF before calling, as they always did; CR is whitespace
here regardless.

Usage:
    scripts/mutation_anchor.py --self-test
"""

from __future__ import annotations

import bisect
import functools
import re
import sys

#: What the tolerant rule skips. Spelled out rather than `\s`, which in Python
#: also matches a no-break space and every other Unicode space.
WHITESPACE = " \t\r\n"

#: The tables whose anchors are matched by the tolerant rule. Everything else is
#: matched exactly.
TOLERANT_TABLES = frozenset({"scripts/mutate_frontend.py", "scripts/mutate_viewer.py"})

#: A run of anything else, derived so the two can never disagree.
_INK = re.compile("[^" + re.escape(WHITESPACE) + "]+")


class AnchorError(ValueError):
    """An anchor that does not resolve to exactly one place.

    `found` is the number of matches, or `None` for an anchor with nothing in it
    to match. The message reads after "its " in a caller's sentence, and keeps
    the "anchor occurs Nx" wording the `anchors` gate has always printed.
    """

    def __init__(self, found: int | None, message: str) -> None:
        super().__init__(message)
        self.found = found


@functools.lru_cache(maxsize=16)
def _flatten(source: str) -> tuple[str, list[int], list[int]]:
    """The source with its whitespace removed, and how to get back.

    Kept as runs of non-whitespace rather than one index per character: a
    table resolves a few thousand anchors against the same handful of large
    files, and a per-character list built in Python for each of them cost
    tens of seconds. Cached for the same reason; the key is the text itself.
    """
    runs = [(m.start(), m.end()) for m in _INK.finditer(source)]
    flat = "".join(source[start:end] for start, end in runs)
    offsets: list[int] = []
    total = 0
    for start, end in runs:
        offsets.append(total)
        total += end - start
    return flat, offsets, [start for start, _ in runs]


def _position(flat_index: int, offsets: list[int], starts: list[int]) -> int:
    """The source index of the character at `flat_index` in the flattened text."""
    run = bisect.bisect_right(offsets, flat_index) - 1
    return starts[run] + flat_index - offsets[run]


def _tolerant(source: str, anchor: str) -> list[tuple[int, int]]:
    needle = "".join(ch for ch in anchor if ch not in WHITESPACE)
    if not needle:
        raise AnchorError(
            None,
            "anchor has no character other than whitespace, so it would match everywhere",
        )
    flat, offsets, starts = _flatten(source)
    body = anchor.strip(WHITESPACE)
    lead = anchor[: len(anchor) - len(anchor.lstrip(WHITESPACE))]
    trail = anchor[len(body) + len(lead) :]
    spans = []
    at = flat.find(needle)
    while at >= 0:
        start = _position(at, offsets, starts)
        end = _position(at + len(needle) - 1, offsets, starts) + 1
        before = lead
        while before and not (
            len(before) <= start and source.startswith(before, start - len(before))
        ):
            before = before[1:]
        after = trail
        while after and not source.startswith(after, end):
            after = after[:-1]
        spans.append((start - len(before), end + len(after)))
        # Overlapping: the next search starts one character on, not past the match.
        at = flat.find(needle, at + 1)
    return spans


def _exact(source: str, anchor: str) -> list[tuple[int, int]]:
    """`str.count`'s answer as spans: non-overlapping, as it always counted."""
    if not anchor:
        raise AnchorError(None, "anchor is empty, so it would match everywhere")
    spans = []
    at = source.find(anchor)
    while at >= 0:
        spans.append((at, at + len(anchor)))
        at = source.find(anchor, at + len(anchor))
    return spans


def spans(source: str, anchor: str, *, tolerant: bool) -> list[tuple[int, int]]:
    """Every place `anchor` matches in `source`, as (start, end) to replace.

    Raises `AnchorError` only for an anchor that could match everywhere; zero
    and several matches are returned as they are, for a caller that counts.
    """
    return _tolerant(source, anchor) if tolerant else _exact(source, anchor)


def locate(source: str, anchor: str, *, tolerant: bool) -> tuple[int, int]:
    """The one span `anchor` names, or an `AnchorError` saying why there is none."""
    found = spans(source, anchor, tolerant=tolerant)
    if len(found) != 1:
        how = " (whitespace ignored)" if tolerant else ""
        raise AnchorError(len(found), f"anchor occurs {len(found)}x{how}, expected 1")
    return found[0]


def apply(source: str, anchor: str, replacement: str, *, tolerant: bool) -> str:
    """`source` with the one place `anchor` names replaced by `replacement`."""
    start, end = locate(source, anchor, tolerant=tolerant)
    return source[:start] + replacement + source[end:]


def tolerant_for(table: str) -> bool:
    """Whether `table` (a path like `scripts/mutate_frontend.py`) matches tolerantly."""
    return table.replace("\\", "/") in TOLERANT_TABLES


# --- self-test ---------------------------------------------------------------


def self_test(quiet: bool = False) -> int:
    """Each property of the rule, against a case chosen so that losing it fails.

    `quiet` prints only failures and the verdict, for the `anchors` gate, which
    runs this before trusting the rule with the whole table.
    """
    failures: list[str] = []

    def check(name: str, measure, want) -> None:
        # `measure` is called here, and a raise is a reading rather than the end
        # of the run: a mutation that makes the rule raise must fail the check
        # aimed at it by name, not crash the self-test with a traceback that
        # names nothing. Printed as each check runs, for the same reason.
        try:
            got = measure()
        except Exception as error:  # noqa: BLE001 - any raise is the reading
            got = f"raised {type(error).__name__}: {error}"
        if got != want:
            line = f"[FAIL] anchor rule: {name}: got {got!r}, wanted {want!r}"
            failures.append(line)
            print(line, flush=True)
        elif not quiet:
            print(f"[OK]   {name}", flush=True)

    def raised(anchor: str, source: str) -> int | None | str:
        try:
            locate(source, anchor, tolerant=True)
        except AnchorError as error:
            return error.found
        return "resolved"

    code = "function f(a) {\n  if (a) {\n    go(a, 1);\n  }\n}\n"
    wrapped = "function f(a) {\n  if (a) {\n    go(\n      a,\n      1\n    );\n  }\n}\n"

    check(
        "an anchor that is not there is an error, counted as zero",
        lambda: raised("stop(a)", code),
        0,
    )
    check(
        "an anchor that is there twice is an error, counted as two",
        lambda: raised("x;", "x; y; x;"),
        2,
    )
    check("matches are counted overlapping", lambda: raised("aa", "aaa"), 2)
    check(
        "an anchor of only whitespace is an error of its own", lambda: raised(" \n\t ", code), None
    )
    check("an empty anchor is the same error", lambda: raised("", code), None)
    check(
        "an empty anchor is refused under the exact rule too",
        lambda: _refused(lambda: locate(code, "", tolerant=False)),
        True,
    )

    # A no-break space is content: a string holding one renders differently
    # from one holding a space, so the rule must not see them as equal.
    check("a no-break space is not whitespace", lambda: raised('label = "a b"', 'label = "a b"'), 0)
    check(
        "and it still matches itself", lambda: raised('label = "a b"', 'label = "a b";'), "resolved"
    )

    # Byte identity with what the harnesses did before, on exact matches with
    # leading and trailing whitespace of every kind the tables use.
    for anchor, after in (
        ("    go(a, 1);\n", "    go(a, 2);\n"),
        ("\n  if (a) {", "\n  if (!a) {"),
        ("go(a, 1)", "go(a)"),
        ("  }\n}\n", "  }\n"),
        ("function f(a) {\n", ""),
    ):
        check(
            f"an exact match replaces as str.replace did: {anchor!r}",
            lambda anchor=anchor, after=after: apply(code, anchor, after, tolerant=True),
            code.replace(anchor, after),
        )

    # The point of the rule: the same anchor finds the same code after a rewrap.
    check(
        "a rewrapped call is found",
        lambda: apply(wrapped, "go(a, 1);", "go(a, 2);", tolerant=True),
        "function f(a) {\n  if (a) {\n    go(a, 2);\n  }\n}\n",
    )
    check(
        "and its leading indentation is kept where the source has it",
        lambda: apply(wrapped, "    go(a, 1);\n", "    stop();\n", tolerant=True),
        "function f(a) {\n  if (a) {\n    stop();\n  }\n}\n",
    )
    check(
        "a multi-line anchor finds the line it was written on",
        lambda: locate("if (a) { go(a, 1); }", "if (a) {\n    go(a, 1);\n  }", tolerant=True),
        (0, 20),
    )
    check(
        "leading whitespace absent from the source is not invented",
        lambda: locate("x=go(a,1);", "  go(a, 1);", tolerant=True),
        (2, 10),
    )

    # No exact-match shortcut: unique by indentation alone is still ambiguous.
    check(
        "an anchor unique only by its indentation is ambiguous",
        lambda: raised("    x();\n", "  x();\n    x();\n"),
        2,
    )
    check(
        "the exact rule, for the tables that keep it, says one",
        lambda: len(spans("  x();\n    x();\n", "    x();\n", tolerant=False)),
        1,
    )
    check(
        "and the exact rule counts as str.count did, without overlap",
        lambda: len(spans("aaa", "aa", tolerant=False)),
        "aaa".count("aa"),
    )
    check(
        "only the two front-end tables are tolerant",
        lambda: sorted(
            t
            for t in (
                "scripts/mutate_frontend.py",
                "scripts/mutate_viewer.py",
                "scripts/mutate_rust.py",
                "scripts/mutate_python.py",
            )
            if tolerant_for(t)
        ),
        ["scripts/mutate_frontend.py", "scripts/mutate_viewer.py"],
    )

    if failures:
        print(f"[FAIL] anchor rule: {len(failures)} self-test check(s) failed")
        return 1
    print("[OK] anchor rule: self-test passed")
    return 0


def _refused(call) -> bool:
    try:
        call()
    except AnchorError:
        return True
    return False


if __name__ == "__main__":
    sys.exit(self_test() if "--self-test" in sys.argv[1:] else print(__doc__) or 0)
