#!/usr/bin/env python3
"""Asserts the frontend contains no way to put a document's bytes into markup.

`docs/THREAT-MODEL.md` T8 says every document-derived string --- outline titles,
search results, form field labels --- is attacker-controlled and must reach the
DOM as **data**. Until 2026-08-02 the document justified that with "none of it
reaches the UI at all", which the sidebar and search had already falsified: an
outline title goes to `title.textContent` and every search result to
`results.ts`. The mitigation survived the change and is a better one than the
sentence it replaced --- `textContent` sets character data and never parses
markup --- but it survived by **convention**, and a convention is not a control.

This is the control. The invariant it pins is deliberately the narrow, checkable
one:

    there is no markup-parsing sink anywhere in the frontend

That is sufficient rather than merely necessary, and the reason is worth stating
because it is what makes a one-pattern grep a complete answer. If no sink exists,
then a string reaching the DOM has only `textContent`, `createTextNode`, `value`
and `setAttribute` left to travel by, and none of those parses markup. So this
check does not need to know *which* strings came from a document, which is the
part no grep could ever decide.

One thing bounds that argument: a string that cannot become **markup** can still
become a **navigation or a script** by reaching `href`, `src` or an event
handler. So five more rules close the three routes those have --- a computed
attribute name, a dangerous literal one, and a direct property assignment ---
plus the blunt one that makes the others nearly moot: **no URL-bearing element is
ever created**, whether named by a literal or computed. With no `<a>`, `<img>` or
`<iframe>` in existence there is nothing for a URL to be assigned to.

Each of those reads the namespaced form too, and it took a review to notice that
it did not: `.setAttribute(` does not match `.setAttributeNS(`, so a single
missing letter pair moved a call out of the check's sight entirely. The
namespaced calls take the name one argument later, which is why the patterns
below carry the extra `[^,]*,` rather than a shared prefix -- and why a
namespaced call whose arguments this file cannot parse is **flagged** rather than
skipped. A rule that quietly stops matching is the failure this whole file is
about.

The first version of this gate, shipped earlier the same day, enforced only that
the attribute *name* be a literal, and `docs/THREAT-MODEL.md` justified
sufficiency with "every `setAttribute` passes a constant name, so there is no
URL-bearing attribute to poison". That is an observation about the attributes
that happen to be used, not a property the check enforced:
`setAttribute("href", row.title)` names a constant and would have passed. The
weaker version was correct about the tree in front of it and wrong about what it
guaranteed, which is the distinction this whole file exists to hold.

**What remains outside the check**, and is therefore residual risk 7 rather than
a claim: no document-derived URL crosses the boundary at all, because
`outline.rs` refuses `/URI`, `/Launch` and `/GoToR` and reports them as
`Target::Refused { action }` whose string is one of five literals we choose. That
is enforced in Rust --- `outline.rs`'s `no_target_variant_may_carry_a_url` fails
to *compile* if a variant is added --- but nothing links the two, so a Rust
change cannot turn this check red. Read the two together.

## Why a script and not a vitest test

Reading the source tree needs `node:fs`, and this project deliberately ships no
Node type declarations (see the comment in `vite.config.ts`). A gate script costs
nothing and keeps `npm run check` honest.

Usage:
    scripts/check_webview_sinks.py
"""

import bisect
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Where the frontend is. `index.html` and `shell.html` sit at the repo root and
# are both Vite inputs, so they are frontend even though they are not under src/.
ROOTS = [ROOT / "src"]
ROOT_FILES = [ROOT / "index.html", ROOT / "shell.html"]
SUFFIXES = {".ts", ".js", ".svelte", ".html"}

# Every way to hand a string to a markup parser that is reachable from this
# stack. `{@html` is Svelte's; the rest are the DOM's.
#
# `eval` and `new Function` are not markup sinks and are here anyway: the CSP
# blocks them at runtime, so one shipping would be a bug that only appears in
# production, which is the worst place to find it.
SINKS = [
    "innerHTML",
    "outerHTML",
    "insertAdjacentHTML",
    "document.write",
    "createContextualFragment",
    "srcdoc",
    "{@html",
    "eval(",
    "new Function(",
]

# A line carrying this marker is exempt, and every exemption is counted and
# printed. Explicit and greppable rather than a heuristic about what "looks
# like" a comment: `AGENTS.md` records a checker that was satisfied by the note
# tracking the very gap it was looking for, and a rule about prose would let
# this one be silenced by a doc comment that merely *mentions* `innerHTML`.
#
# The marker counts on the flagged line **or on the line immediately above it**.
# The one exemption in the tree today needs three lines to say why it is safe,
# and a justification that has to fit on the end of the line it justifies gets
# written as "safe" -- which is not a reason. The cost is that a marker can drift
# off its line, so an exemption that matched nothing is reported below rather
# than being silently carried: an allowlist entry naming something that no longer
# exists is how an allowlist rots.
#
# A call that runs over several lines is one finding, on the line its name is
# on, and a marker anywhere from the line above that one down to the line of
# its closing parenthesis exempts it: a formatter that wraps the call carries
# a trailing marker to that last line. Not one line further, so a marker never
# reaches the statement after the call. `scan` has the rule, `SELF_TESTS` both
# of its edges.
EXEMPT = "webview-sink-ok:"

# `setAttribute` calls, of both spellings. Dotted, so this matches a *call* and
# not the method definition in `testdom.ts`. Used for the population count; the
# rules below are what decide whether a call is a finding.
ATTRIBUTE_CALL = re.compile(r"\.setAttribute(?:NS)?\(")

# `createElement` calls, of both spellings, likewise for the population count.
ELEMENT_CALL = re.compile(r"createElement(?:NS)?\(")

# Attributes whose *value* is a URL or a script, so a literal name is no defence.
#
# The first version of this gate required only that the attribute **name** be a
# literal, and the threat model justified sufficiency with "every setAttribute
# passes a constant name, so there is no URL-bearing attribute to poison". That
# is a statement about the attributes that happen to be used, not one the check
# enforced --- `setAttribute("href", row.title)` names a constant and would have
# passed. Closed 2026-08-02, hours after shipping the weaker version.
DANGEROUS_ATTRS = r"href|src|srcdoc|action|formaction|xlink:href|data|ping|on\w+"

# Elements that carry a URL or execute. The frontend creates none of them, which
# is a stronger invariant than policing their attributes: with no `<a>`, `<img>`
# or `<iframe>` in existence there is nothing for a URL to be assigned *to*.
URL_ELEMENTS = r"a|iframe|img|object|embed|form|script|link|base|source|track|video|audio"

# DOM properties that navigate or execute when assigned. Lowercase and exact, on
# purpose: `this.onChange = onChange` in `search.ts` is an ordinary field, and a
# rule matching `.on[a-z]+` in any case flags it. Real DOM handlers are all
# lowercase, so case-sensitivity is what separates the two without an allowlist.
URL_PROPS = (
    r"href|src|srcdoc|action|formaction|"
    r"onclick|onload|onerror|onmouseover|onmouseenter|onfocus|onblur|onsubmit|"
    r"onchange|oninput|onkeydown|onkeyup|onkeypress|onauxclick|onpointerdown"
)

# The namespaced calls put the name one argument later --- `setAttributeNS(ns,
# name, value)`, `createElementNS(ns, tag)` --- so each rule below carries a
# second alternative with `[^,]*,` for that first argument. The negative
# lookahead is placed so that a namespaced call whose arguments do not fit that
# simple shape (a namespace expression containing a comma, say) is **flagged as
# computed** rather than falling through unmatched.
ATTR_NAME = r"\.setAttribute\(\s*|\.setAttributeNS\(\s*[^,]*,\s*"
TAG_NAME = r"createElement\(\s*|createElementNS\(\s*[^,]*,\s*"

#: The rules below that read a call's arguments, by name. Each is matched
#: against the call's whole text, from its name to its closing parenthesis with
#: the line breaks inside it collapsed, and not against the line the call
#: starts on. A formatter wraps a long call after its `(`, which leaves nothing
#: of the arguments on that line: read by line, `setAttribute(` then looked like
#: a computed name on four calls whose name was a literal one line down, and a
#: dangerous literal name moved one line down would have gone unseen.
CALL_RULES = {
    "setAttribute(<computed name>)",
    "setAttribute(<url/script attribute>)",
    "createElement(<url-bearing element>)",
    "createElement(<computed name>)",
}

#: Where a call these rules read starts: the same two heads the population
#: counts above use, so every call counted is a call read.
CALL_HEAD = re.compile(rf"{ATTRIBUTE_CALL.pattern}|{ELEMENT_CALL.pattern}")

#: How far a call's arguments are followed before the call is read as unreadable.
CALL_SPAN = 4000

RULES = [
    (
        # The white space goes inside the lookahead. Written as `\(\s*(?!["'])`
        # it backtracked to match no white space, so `setAttribute( "id", x)`
        # read as computed, and one wrapped after its `(` always did.
        "setAttribute(<computed name>)",
        re.compile(r"\.setAttribute\((?!\s*[\"'])|\.setAttributeNS\((?![^,]*,\s*[\"'])"),
    ),
    (
        "setAttribute(<url/script attribute>)",
        re.compile(rf"(?:{ATTR_NAME})[\"'](?:{DANGEROUS_ATTRS})[\"']", re.IGNORECASE),
    ),
    (
        "createElement(<url-bearing element>)",
        re.compile(rf"(?:{TAG_NAME})[\"'](?:{URL_ELEMENTS})[\"']", re.IGNORECASE),
    ),
    (
        # The one rule with an exemption in the tree. `a11y.ts` builds a heading
        # or a paragraph from the document's own structure tag, through a total
        # whitelist --- which is safe, and is exactly the shape this rule cannot
        # decide for itself, since the string it is handed comes from a PDF.
        "createElement(<computed name>)",
        re.compile(r"createElement\((?!\s*[\"'])|createElementNS\((?![^,]*,\s*[\"'])"),
    ),
    (
        "assignment to a navigating property",
        re.compile(rf"\.(?:{URL_PROPS})\s*=(?!=)"),
    ),
    (
        # Navigation with no element and no property assignment involved, which
        # every rule above is blind to. Added 2026-09-07 with web links: until
        # then no document-derived URL crossed the boundary at all, so "with no
        # `<a>` in existence there is nothing for a URL to be assigned to" was
        # the whole argument. It is not any more --- `Target::Web` sends the
        # webview a host and a path a stranger wrote --- and these are the calls
        # that turn a string into a request without ever touching the DOM.
        #
        # `window.open` is the one worth naming: it takes a URL directly, it is
        # not an assignment, and it needs no element to exist.
        "a call that navigates",
        re.compile(
            r"\bwindow\.open\s*\(|"
            r"\blocation\.(?:assign|replace)\s*\(|"
            r"\bwindow\.location\b|"
            r"\bdocument\.location\b"
        ),
    ),
]

# Where the frontend's `Target` union is declared, and what its `web` arm may
# not carry.
#
# **The one check here that reads a specific declaration rather than scanning
# for a pattern, and it exists because of what this file's header used to
# admit**: the sufficiency argument rested on `outline.rs` refusing `/URI`
# outright, "and nothing links the two, so a Rust change cannot turn this check
# red". Since 2026-09-07 that refusal is gone --- a web link is followed --- so
# the property standing in its place is narrower and still checkable: the arm
# carries a token and two display halves, and never an address.
#
# Two directions, because one of them is the reassuring one. A field named `url`
# in the arm is a failure; so is the arm not being found at all, which is what a
# rewrite of the union into a shape this pattern does not match would look like.
# `AGENTS.md`: a query with a predicate the data does not use answers zero, and
# an absence that reads as a pass is how a gate stops gating.
TARGET_UNION = ROOT / "src" / "lib" / "outline.ts"
WEB_ARM = re.compile(r"\|\s*\{\s*kind:\s*\"web\"\s*;([^}]*)\}")
WEB_ARM_FORBIDDEN = re.compile(r"\b(?:url|uri|href|address)\s*[?:]")


def check_target_arm() -> "list[str]":
    """Returns what is wrong with the `web` arm of `Target`, or nothing."""
    if not TARGET_UNION.is_file():
        return [f"{TARGET_UNION} is missing: the Target union could not be read"]
    text = TARGET_UNION.read_text(encoding="utf-8")
    arm = WEB_ARM.search(text)
    if not arm:
        return [
            (
                f'{TARGET_UNION.name}: no `| {{ kind: "web"; ... }}` arm found. Either '
                "the arm is gone, or the union was rewritten into a shape this check "
                "cannot see -- which is not the same as it being safe."
            )
        ]
    fields = arm.group(1)
    bad = WEB_ARM_FORBIDDEN.findall(fields)
    if bad:
        return [
            (
                f"{TARGET_UNION.name}: the web arm declares {sorted(set(bad))}. "
                "It may carry a token and display halves only -- an address here is "
                "one the webview could hand back to `open_web_link`, or navigate to "
                "the day a sink appears. See `webopen.rs`."
            )
        ]
    return []


def call_end(text: str, open_paren: int) -> "int | None":
    """The offset of the parenthesis closing the one at `open_paren`, or None.

    Strings, template literals and comments are stepped over, so a bracket
    inside one does not count. None when the call does not close within
    `CALL_SPAN` characters, which the caller treats as unreadable rather than as
    clean.
    """
    depth = 0
    k = open_paren
    end = min(len(text), open_paren + CALL_SPAN)
    while k < end:
        c = text[k]
        if c in "\"'`":
            k += 1
            while k < end and text[k] != c:
                k += 2 if text[k] == "\\" else 1
        elif text.startswith("//", k):
            k = text.find("\n", k)
            if k < 0:
                return None
        elif text.startswith("/*", k):
            k = text.find("*/", k + 2)
            if k < 0:
                return None
            k += 1
        elif c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                return k
        k += 1
    return None


def calls_from(text: str, starts: "list[int]", number: int) -> "tuple[list[str], int]":
    """The text of every call headed on line `number`, and its last line.

    Each call's text runs from its name to its closing parenthesis, with every
    run of white space in it, line breaks included, read as one space, so the
    rules see the call as if it were written on one line. A call that does not
    close is read as the rest of its own line, which is how every call was read
    before: a literal name further down is then not seen, and the call is
    flagged as computed, which is the safe direction.
    """
    begin = starts[number - 1]
    stop = starts[number] if number < len(starts) else len(text)
    line = text[begin:stop]
    found = []
    last = number
    for head in CALL_HEAD.finditer(line):
        at = begin + head.start()
        close = call_end(text, begin + head.end() - 1)
        if close is None:
            found.append(text[at:stop])
            continue
        found.append(re.sub(r"\s+", " ", text[at : close + 1]))
        last = max(last, bisect.bisect_right(starts, close))
    return found, last


def sources() -> "list[Path]":
    """Returns every frontend source file, sorted for a stable report."""
    found = [p for p in ROOT_FILES if p.is_file()]
    for root in ROOTS:
        if not root.is_dir():
            continue
        found += [p for p in root.rglob("*") if p.is_file() and p.suffix in SUFFIXES]
    return sorted(set(found))


class Scan:
    """What `scan` found in one file."""

    def __init__(self) -> None:
        self.lines = 0
        self.attribute_calls = 0
        self.element_calls = 0
        self.exempted = 0
        #: `line: rule  |  text`, without the file's name.
        self.hits: list[str] = []
        #: `line: text` of each marker that exempts nothing.
        self.idle: list[str] = []


def scan(text: str) -> Scan:
    """Applies every sink and rule to one file's text."""
    result = Scan()
    # Kept with their endings so the offsets below are offsets in `text`, and
    # split by `splitlines` itself so a line here is a line the report numbers.
    kept = text.splitlines(keepends=True)
    lines = [line.rstrip("\r\n\v\f\x1c\x1d\x1e\x85\u2028\u2029") for line in kept]
    result.lines = len(lines)
    # Where each line starts in `text`, so a call's closing parenthesis can be
    # turned back into the line it is on.
    starts = []
    offset = 0
    for line in kept:
        starts.append(offset)
        offset += len(line)

    flagged: dict[int, list[str]] = {}
    markers: dict[int, str] = {}
    # The last line of the calls headed on each flagged line, for the exemption.
    reaches: dict[int, int] = {}

    for number, line in enumerate(lines, start=1):
        found = [s for s in SINKS if s in line]

        # The rules that keep the sink list *sufficient*. A string that
        # cannot become markup can still become a navigation or a script if
        # it reaches `href`, `src` or an event handler, by any of the three
        # routes those have: a computed attribute name, a dangerous literal
        # one, or a direct property assignment. The element rules are the
        # blunt ones and the strongest --- with no `<a>` or `<iframe>` ever
        # created, by a literal name or a computed one, there is nothing for
        # a URL to be assigned to.
        result.attribute_calls += len(ATTRIBUTE_CALL.findall(line))
        result.element_calls += len(ELEMENT_CALL.findall(line))
        calls, last = calls_from(text, starts, number) if CALL_HEAD.search(line) else ([], number)
        found += [
            name
            for name, pattern in RULES
            if (
                any(pattern.search(call) for call in calls)
                if name in CALL_RULES
                else pattern.search(line)
            )
        ]

        if found:
            flagged[number] = found
            reaches[number] = last
        if EXEMPT in line:
            markers[number] = line

    # A marker exempts the finding on its own line or the one below it, and
    # a finding in a call that runs over several lines from any line of that
    # call too: the line above where it starts, down to the line holding its
    # closing parenthesis. A formatter that wraps the call moves a trailing
    # marker to that last line, and the marker is still about this call and
    # no other. Both directions are then checked: a finding with no marker is
    # a hit, and a marker with no finding is reported as idle.
    covering = {number: range(number - 1, reaches[number] + 1) for number in flagged}
    for number, found in sorted(flagged.items()):
        if any(at in markers for at in covering[number]):
            result.exempted += len(found)
            continue
        for sink in found:
            result.hits.append(f"{number}: {sink}  |  {lines[number - 1].strip()[:100]}")

    for number, line in sorted(markers.items()):
        if not any(number in lines_of for lines_of in covering.values()):
            result.idle.append(f"{number}: {line.strip()[:100]}")
    return result


#: Planted files, each with the hits and the exemption count it must give.
#:
#: The tree in front of the gate is in one layout, so a scan that reads calls
#: one line at a time passes it as well as one that reads them whole, whenever
#: no call there happens to be wrapped. These cases hold the wrapped layout a
#: formatter writes, whatever layout the tree is in.
SELF_TESTS: "list[tuple[str, str, list[str], int]]" = [
    (
        "a call wrapped after its `(` with a literal name is not computed",
        'button.setAttribute(\n  "aria-pressed",\n  String(on),\n);\n',
        [],
        0,
    ),
    (
        "a dangerous literal name on the line below the call is seen",
        'link.setAttribute(\n  "href",\n  url,\n);\n',
        ["1: setAttribute(<url/script attribute>)"],
        0,
    ),
    (
        "a wrapped computed name is computed",
        "el.setAttribute(\n  name,\n  value,\n);\n",
        ["1: setAttribute(<computed name>)"],
        0,
    ),
    (
        "a space after the `(` is not a computed name",
        'el.setAttribute( "id", value);\ndocument.createElement( "div");\n',
        [],
        0,
    ),
    (
        "a wrapped element name is read on the line below",
        'document.createElement(\n  "iframe",\n);\n',
        ["1: createElement(<url-bearing element>)"],
        0,
    ),
    (
        "a marker on a wrapped call's last line exempts that call",
        'img.setAttribute(\n  "src",\n  png,\n); // webview-sink-ok: a planted data URL\n',
        [],
        1,
    ),
    (
        "a marker past a call's last line exempts nothing",
        'img.setAttribute(\n  "src",\n  png,\n);\nother(); // webview-sink-ok: about another line\n',
        ["1: setAttribute(<url/script attribute>)"],
        0,
    ),
    (
        # Ended at the first `)`, the call would stop on its third line, and
        # the marker on its last line would exempt nothing. One file each: the
        # next call's line above would be the first one's marker.
        "a bracket inside a string does not end the call",
        'img.setAttribute(\n  "src",\n  ")" + png,\n); // webview-sink-ok: a planted data URL\n',
        [],
        1,
    ),
    (
        "a bracket inside a comment does not end the call",
        'img.setAttribute(\n  "src", // the picture :)\n  png,\n); // webview-sink-ok: a planted data URL\n',
        [],
        1,
    ),
]


def self_test() -> "list[str]":
    """What went wrong in the planted cases; empty when every one behaved."""
    wrong = []
    for what, text, hits, exempted in SELF_TESTS:
        result = scan(text)
        got = [hit.split("  |  ")[0] for hit in result.hits]
        if got != hits or result.exempted != exempted:
            wrong.append(
                f"{what}: hits {got}, {result.exempted} exempted; wanted {hits}, {exempted}"
            )
    return wrong


def main() -> int:
    """Scans the frontend and refuses any markup sink."""
    # The planted cases first, every time. They cost nothing, and a scan that
    # has stopped reading a call whole passes the tree exactly like a clean one
    # wherever the tree happens to keep its calls on one line.
    wrong = self_test()
    if wrong:
        for what in wrong:
            print(f"[FAIL] self-test: {what}", file=sys.stderr)
        return 1
    files = sources()

    # A scan that examined nothing reports no findings, which is exactly what a
    # clean scan reports. `AGENTS.md`: an empty filter is not a pass, and a
    # structural audit silently covers nothing where its pattern does not occur.
    if not files:
        print(
            f"[FAIL] no frontend sources found under {ROOT} -- the scan covered "
            "nothing, which is not the same as finding nothing.",
            file=sys.stderr,
        )
        return 1

    hits: list[str] = []
    exempted = 0
    lines_scanned = 0
    attribute_calls = 0
    element_calls = 0
    idle_markers: list[str] = []

    for path in files:
        # Bytes, then UTF-8: `read_text()` decodes with the locale codec, which
        # is cp1252 on Windows, and this tree holds characters it cannot read.
        # That is the trap that stopped `mutate_rust.py` running on Windows at
        # all, and it is one line away from repeating here.
        text = path.read_bytes().decode("utf-8")
        rel = path.relative_to(ROOT).as_posix()
        result = scan(text)
        lines_scanned += result.lines
        attribute_calls += result.attribute_calls
        element_calls += result.element_calls
        exempted += result.exempted
        hits += [f"{rel}:{hit}" for hit in result.hits]
        idle_markers += [f"{rel}:{marker}" for marker in result.idle]

    # Print the population before the verdict, so a run that scanned almost
    # nothing cannot read as a clean bill.
    print(
        f"scanned {len(files)} files, {lines_scanned} lines, "
        f"{len(SINKS)} sink patterns, {len(RULES)} rules, "
        f"{attribute_calls} setAttribute call(s), "
        f"{element_calls} createElement call(s), "
        f"{exempted} exemption(s) honoured",
        flush=True,
    )

    # These two rules are the ones that can silently stop covering anything:
    # each fires only on a call, so a refactor that renames the helper or moves
    # the DOM building elsewhere leaves them scanning a pattern that no longer
    # occurs, reporting the same clean bill. `AGENTS.md`: a structural audit must
    # report the population it found, and a zero means unexamined rather than
    # clean.
    populations = (("setAttribute", attribute_calls), ("createElement", element_calls))
    for call, population in populations:
        if population == 0:
            print(
                f"[FAIL] no `{call}(` call found anywhere in the frontend. The rules "
                "keyed on it\n       now cover nothing -- either the DOM is built some "
                "other way, or this check\n       needs re-aiming. A pattern that does "
                "not occur passes exactly like a clean one.",
                file=sys.stderr,
            )
            return 1

    # An exemption that no longer sits beside a finding. Not a failure -- the
    # tree is still clean, which is what this gate is for -- but a marker nobody
    # re-reads is how an allowlist rots into a blanket permission, so it is named
    # rather than carried.
    for marker in idle_markers:
        print(f"[WARN] exemption marks no finding: {marker}", file=sys.stderr)

    if hits:
        print(
            f"[FAIL] {len(hits)} markup sink(s) in the frontend. Document text is "
            "attacker-controlled\n"
            "       (docs/THREAT-MODEL.md T8): assign it with textContent, which "
            "sets character\n"
            "       data and never parses markup. If a sink is genuinely safe, "
            f"mark the line\n       `{EXEMPT} <why>` -- exemptions are counted "
            "and printed above.",
            file=sys.stderr,
        )
        for hit in hits:
            print(f"       {hit}", file=sys.stderr)
        return 1

    # After the sink scan and reported separately, because it answers a
    # different question: the scan says nothing can *render* a document's bytes
    # as markup or navigate with them, and this says the bytes that cross the
    # boundary are not an address in the first place.
    arm = check_target_arm()
    if arm:
        print(
            "[FAIL] the `web` arm of the frontend's `Target` is not what "
            "docs/THREAT-MODEL.md T8\n       rests on:",
            file=sys.stderr,
        )
        for line in arm:
            print(f"       {line}", file=sys.stderr)
        return 1

    print(
        "[OK] no markup sink in the frontend; document text can only be data, "
        "and Target's web arm carries no address."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
