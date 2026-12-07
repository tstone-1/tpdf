#!/usr/bin/env python3
"""Every mutation's anchor is present in the tree exactly once.

Two failures look identical in `git status` and this is the only thing that tells
them apart from a clean tree.

**A mutation left behind.** `docs/TRAPS.md` records that a mutation harness which
dies leaves its edit in the working tree. What it does not say is that the edit is
invisible: the harnesses mutate files that a feature branch is usually already
modifying, so `git status` shows exactly what it showed before, and `git diff` on a
600-line change does not draw the eye to two swapped lines. On 2026-08-16 two
harness runs were killed and left `viewer.ts` holding `this.rotateBy(turns)` in
place of the two lines a page turn needs --- and the next run's baseline went red
in a way that read as a defect in the feature.

**An anchor that has drifted.** A mutation whose `before` string no longer occurs
is aimed at nothing. The harness itself refuses such a mutation when it reaches it,
which is correct and far too late: it is one run of a harness that takes an hour,
and until that run happens the table looks complete. `mutate_viewer.py` carried an
anchor removed by commit 9e9be98 --- the line it named had not existed for weeks
--- and nothing said so, because the harness that would have said so had not
completed a run in that time. The same thing happened again the same day and much
faster: an ordinary `*id` -> `id` cleanup in `save.rs` silently unaimed a mutation
that had passed an hour earlier.

So the invariant is one line and it covers both: **for every mutation in every
table, its `before` string occurs exactly once in the file it names.** More than
once and the harness cannot place the edit; zero and either the anchor has drifted
or a previous mutation is still sitting in the tree.

This deliberately does *not* try to distinguish those two cases. They need
different fixes and the difference is obvious once you look at the line, whereas a
check that guessed would be confidently wrong about half of them --- see the trap
about a static reason turning a failure into a wrong diagnosis.

A second invariant, added 2026-08-20 after the first instance cost nothing only
because it was found by reading: **a mutation whose expected test lives in a
platform-gated test module has to declare that platform in `only_on`.** The two
`recentdocs` mutations written on Windows named a test inside
`#[cfg(all(test, windows))] mod tests`, and carried no `only_on`. On a Mac that
test does not exist, so `mutate_rust.py`'s name guard --- which is right to be
loud about a name it cannot find --- would have refused the **entire** table over
it. That is the trap already recorded as *"a guard that answers by refusing the
whole run turns two blocked mutations into 178"*, and it is the mirror of the
`menu::` incident the harness's own comment describes: written on one platform,
silently blocking the other, and invisible until somebody runs it there.

The anchor check could not see it, because the anchor is a *string in a file* and
platform gating decides which strings become *code*. So this asks the other
question: where is the test that is supposed to go red, and can it go red here?
"""

from __future__ import annotations

import importlib.machinery
import importlib.util
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import mutation_anchor

ROOT = pathlib.Path(__file__).resolve().parent.parent

#: The tables, and the directory each one's paths are relative to. `mutate_rust`
#: names paths inside the crate; the other two name them from the repository root.
TABLES = [
    ("scripts/mutate_rust.py", ROOT / "src-tauri"),
    ("scripts/mutate_frontend.py", ROOT),
    ("scripts/mutate_viewer.py", ROOT),
    ("scripts/mutate_python.py", ROOT),
]


def load(path: str):
    """The module, imported for its `MUTATIONS` table alone."""
    name = pathlib.Path(path).stem
    spec = importlib.util.spec_from_file_location(name, ROOT / path)
    # A `.py` path always gets a SourceFileLoader; testing for it rather than for
    # None is what shows the checker that `exec_module` is there.
    if spec is None or not isinstance(spec.loader, importlib.machinery.SourceFileLoader):
        raise SystemExit(f"[FAIL] cannot import {path}")
    module = importlib.util.module_from_spec(spec)
    # Registered before exec: `@dataclass` resolves its own module through
    # `sys.modules`, and without this it raises on a bare AttributeError that
    # reads as a syntax problem in the table.
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


#: A test module gated to one platform, and the `only_on` value that names it.
#: Only the two forms this tree actually uses --- inventing more would be a
#: parser with no subject, and a wrong guess here reads as a table defect.
PLATFORM_GATES = [
    (re.compile(r"^#\[cfg\(all\(test,\s*windows\)\)\]"), {"windows"}),
    (re.compile(r'^#\[cfg\(all\(test,\s*target_os\s*=\s*"macos"\)\)\]'), {"macos"}),
    (re.compile(r'^#\[cfg\(all\(test,\s*target_os\s*=\s*"linux"\)\)\]'), {"linux"}),
    # `worker_handover.rs`'s, since 2026-10-15: the descriptor shuffle is the
    # same code on both unix platforms and its tests run on both.
    (re.compile(r"^#\[cfg\(all\(test,\s*unix\)\)\]"), {"macos", "linux"}),
]


#: The platforms tpdf ships, and so the ones the harness is run on.
#:
#: Linux joined on 2026-10-15, with the first mutations aimed at Linux-only
#: tests. Until then this set was macOS and Windows and its note said nothing
#: was released on Linux, which had stopped being true with 26.10.19; a
#: mutation naming a Linux test was refused here as "gated to no platform".
SHIPPED = frozenset({"macos", "windows", "linux"})


#: A `#[cfg(...)]` sitting on the **function** rather than on its module.
#:
#: ⚠ **The module scan above is structurally blind to these, and that cost the
#: whole Rust table on Windows.** `PLATFORM_GATES` matches an attribute at column
#: 0 opening a region; a `#[cfg(unix)]` written between `#[test]` and `fn` matches
#: neither pattern, so `gated_tests` reported the name as absent --- and absent is
#: documented there as meaning *ungated, so it compiles everywhere*. Five
#: mutations naming three such tests therefore passed this gate and made
#: `mutate_rust.py` refuse all 655 on Windows, which is the exact failure the
#: module scan was written for, one level down. Found by running the harness, not
#: by this gate.
FUNCTION_CFG = re.compile(r"^\s*#\[cfg\((?P<expr>.+)\)\]\s*$")
TEST_ATTR = re.compile(r"^\s*#\[test\]\s*$")
ATTRIBUTE = re.compile(r"^\s*#\[")


def _split_top(text: str) -> list[str]:
    """Split a cfg argument list on the commas that are not inside brackets."""
    parts, depth, current = [], 0, ""
    for ch in text:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append(current)
            current = ""
        else:
            current += ch
    if current.strip():
        parts.append(current)
    return [p.strip() for p in parts]


def cfg_admits(expr: str, platform: str) -> bool | None:
    """Does this `#[cfg]` predicate admit `platform`? `None` if unrecognised.

    Deliberately `None` rather than a guess for anything outside the vocabulary
    the tree actually uses. A predicate read wrongly here is worse than one not
    read at all: it would report a test as reachable on a platform where it does
    not exist, which is the reassuring direction and the one that let this whole
    class through in the first place.
    """
    expr = expr.strip()
    for head in ("not", "any", "all"):
        if expr.startswith(head + "(") and expr.endswith(")"):
            inner = [cfg_admits(p, platform) for p in _split_top(expr[len(head) + 1 : -1])]
            if any(value is None for value in inner):
                return None
            if head == "not":
                return not inner[0]
            return any(inner) if head == "any" else all(inner)
    if expr == "test":
        # Always true in the code this scans, and it appears only as a conjunct.
        return True
    if expr == "unix":
        return platform in ("macos", "linux")
    if expr == "windows":
        return platform == "windows"
    match = re.fullmatch(r'target_os\s*=\s*"([a-z0-9_]+)"', expr)
    if match:
        return match.group(1) == platform
    return None


#: Any `fn`, so the scan below can be one pass over the tree rather than one per
#: mutation. Re-walking every source for each of ~200 names took 3.4 s against
#: 0.3 s for the rest of this gate, which is the wrong shape for something that
#: runs before every push.
DEFINITION = re.compile(r"^\s*(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(")


#: A `#[test]` attribute, in the two spellings this tree uses. A `fn` reached
#: with this armed is a test; every other `fn` is not, and counting those would
#: make the check below satisfiable by an ordinary function that happens to
#: share a name --- a control easier than the check certifies nothing.
TEST_ATTRIBUTE = re.compile(r"^\s*#\[(?:tokio::)?test\]")


def test_names(root: pathlib.Path) -> set[str]:
    """Every `#[test]` function name in the tree.

    The harness runs `cargo test <expect>`, which is a *substring* filter, so a
    name it cannot match is not an error there --- it selects nothing, the
    mutation cannot go red, and the harness reports SURVIVED. Its own guard
    refuses the run instead, which is right and arrives only after a full
    control pass: on 2026-08-27 that cost a run to a name the increment before
    had renamed, `an_image_in_the_region_makes_the_plan_incomplete` becoming
    `an_object_this_cannot_remove_makes_the_plan_incomplete`. This asks the same
    question in about a second, and it is the Rust half of what
    `check_mutation_test_files.py` already does for the frontend.

    **Exact names, not substrings.** All 439 distinct `expect` values in the
    Rust table are exact test-function names, measured before this was written;
    a deliberate substring filter would have to become one, which is the trade
    this makes on purpose --- `--only "text: "` is already in `docs/TRAPS.md` as
    a substring filter that ran more than it named.
    """
    found: set[str] = set()
    for source in sorted(root.rglob("*.rs")):
        armed = False
        for line in source.read_text(encoding="utf-8").splitlines():
            if TEST_ATTRIBUTE.match(line):
                armed = True
                continue
            match = DEFINITION.match(line)
            if match:
                if armed:
                    found.add(match.group(1))
                armed = False
    return found


#: `mod name;` and `pub mod name;`: a module whose body is a file of its own.
MOD_DECLARATION = re.compile(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;")


def file_gates(root: pathlib.Path) -> dict[pathlib.Path, set[str]]:
    """The platforms each source file compiles on, from `#[cfg]` on its `mod` line.

    **The third scan, added 2026-10-28.** `lib.rs` writes
    `#[cfg(target_os = "macos")] pub mod ocr_vision;`, and every test in
    `ocr_vision.rs` exists on macOS alone, while its test module carries a plain
    `#[cfg(test)]`. Neither scan in `gated_tests` reads the parent's line, so a
    row aimed there without `only_on` passed this gate and stopped the Rust table
    on Windows before it began (*ocr language: list no language on macOS*, run
    for 26.10.27). A file not in the map compiles everywhere.

    The gate is read from the declaration and passed down: a file's gate is the
    intersection of every gated `mod` line above it, its directory's included. A
    predicate outside the platform vocabulary (a feature, `test`) gates nothing
    here; `cfg_admits` reads `test` as true, and a feature is not a platform.
    """
    declared: dict[pathlib.Path, set[str]] = {}
    for source in sorted(root.rglob("*.rs")):
        lines = source.read_text(encoding="utf-8").splitlines()
        owner = (
            source.parent
            if source.name in ("lib.rs", "main.rs", "mod.rs")
            else source.parent / source.stem
        )
        for at, line in enumerate(lines):
            match = MOD_DECLARATION.match(line)
            if not match:
                continue
            platforms = set(SHIPPED)
            for back in range(at - 1, max(at - 8, -1), -1):
                found_cfg = FUNCTION_CFG.match(lines[back])
                if found_cfg:
                    admits = {p: cfg_admits(found_cfg.group("expr"), p) for p in SHIPPED}
                    if None not in admits.values():
                        platforms &= {p for p, yes in admits.items() if yes}
                    continue
                if not ATTRIBUTE.match(lines[back]):
                    break
            if platforms != SHIPPED:
                name = match.group(1)
                declared[owner / f"{name}.rs"] = platforms
                declared[owner / name] = platforms
    gates: dict[pathlib.Path, set[str]] = {}
    for source in sorted(root.rglob("*.rs")):
        here = set(SHIPPED)
        for path, platforms in declared.items():
            if source == path or path in source.parents:
                here &= platforms
        if here != SHIPPED:
            gates[source] = here
    return gates


def gated_tests(root: pathlib.Path) -> dict[str, set[str]]:
    """Every `fn` name defined inside a platform-gated test module, to its gates.

    A name **absent** from this map is either ungated --- so it compiles
    everywhere --- or not a test at all, and neither is this check's business:
    a name the harness cannot find anywhere is the case its own guard owns, and
    is deliberately loud about.

    A name mapping to *several* gates is one rule with a test on each side of the
    cfg, which needs no declaration because it can go red wherever it is aimed.

    **Two scans, and the second was added 2026-09-02 because the first cannot see
    it.** A per-*function* `#[cfg]` sitting with `#[test]` above a `fn` gates the
    test just as hard as a module attribute does and matches none of
    `PLATFORM_GATES`; see `FUNCTION_CFG`.

    The walk is anchored on the `fn` and reads its attribute block **backwards**,
    because the two orders both occur in this tree --- `#[test]` above `#[cfg]` in
    `save/tests.rs` and below it in `worker_shm.rs` --- and a scan that starts at
    the `#[cfg]` and only looks ahead silently misses the first. It did: the three
    tests this was written for came back *ungated* on the first run, while a
    fourth beside them read correctly.

    Gates on one definition **intersect** (a `#[cfg(unix)]` test inside a
    macOS-gated module is reachable on macOS alone); gates across *separate*
    definitions **union** (one rule with a test on each side of the cfg is
    reachable on both). Conflating those two is the other thing the first draft
    got wrong, and it turned a name defined for unix and for windows into the
    empty set.
    """
    found: dict[str, set[str]] = {}
    unreadable: list[str] = []
    files = file_gates(root)
    for source in sorted(root.rglob("*.rs")):
        gate = None
        whole_file = files.get(source, set(SHIPPED))
        lines = source.read_text(encoding="utf-8").splitlines()
        for at, line in enumerate(lines):
            for pattern, platform in PLATFORM_GATES:
                if pattern.match(line):
                    # A module attribute at column 0 opens a region that runs to
                    # the closing brace of the module it is written on. Every
                    # test module in this tree is written that way, and a nested
                    # one would simply be attributed to its outer gate --- which
                    # is the conservative direction.
                    gate = platform
            # ...and the region *closes*. Until it did, the gate ran on to the
            # next attribute or to the end of the file, so anything written
            # after a `#[cfg(all(test, windows))] mod tests { ... }` inherited
            # its gate: an ordinary test below such a module read as
            # windows-only, and a mutation aimed at it would be refused unless
            # it declared `only_on="windows"`, which is false. `recentdocs.rs`
            # has two such modules and is the file this was measured on.
            #
            # A brace in column 0 is the module's own: the attributes matched
            # above sit at column 0 too, so the item they open is a top-level
            # one, and everything nested inside it is indented.
            if gate is not None and line.startswith("}"):
                gate = None
                continue
            match = DEFINITION.match(line)
            if not match:
                continue
            name = match.group(1)

            # The attribute block immediately above this `fn`, read upwards until
            # something that is not an attribute. Doc comments sit above the
            # attributes, so they end the walk without being read.
            saw_test, cfgs = False, []
            for back in range(at - 1, max(at - 8, -1), -1):
                above = lines[back]
                if TEST_ATTR.match(above):
                    saw_test = True
                    continue
                found_cfg = FUNCTION_CFG.match(above)
                if found_cfg:
                    cfgs.append(found_cfg.group("expr"))
                    continue
                if not ATTRIBUTE.match(above):
                    break

            here: set[str] | None = (set(SHIPPED) if gate is None else set(gate)) & whole_file
            if saw_test and cfgs:
                for expr in cfgs:
                    if any(cfg_admits(expr, p) is None for p in SHIPPED):
                        unreadable.append(f"{source.name}: {name}: #[cfg({expr})]")
                        here = None
                        break
                    here &= {p for p in SHIPPED if cfg_admits(expr, p)}
            elif gate is None and whole_file == SHIPPED:
                # Neither gated as a module nor as a function: absent from the
                # map, which is what its docstring promises about an ungated name.
                continue
            if here is not None:
                found[name] = found.get(name, set()) | here
    if unreadable:
        # Loud rather than skipped: an unread predicate is a test whose
        # reachability this gate cannot speak for, and staying quiet about it is
        # how the module scan's blind spot survived.
        raise SystemExit(
            "[FAIL] check_mutation_anchors: unrecognised #[cfg] on a test:\n  "
            + "\n  ".join(unreadable)
        )
    return found


def rows_after_entry_point(path: str) -> int:
    """How many `MUTATIONS +=` blocks sit below the `__main__` guard.

    This gate *imports* each table, and an import runs the whole module --- so a
    block appended below `if __name__ == "__main__":` is counted here and is
    **not** registered when the harness actually runs, because by then `main()`
    has already read the table and returned. The gate goes green on anchors the
    harness will never reach, which is the exact shape of the trap this file's
    comment below records about reading a subject differently from the thing
    that uses it. Hit on 2026-08-21 with ten new mutations, all of them counted
    and none of them runnable.
    """
    below = 0
    seen_guard = False
    for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines():
        if line.startswith('if __name__ == "__main__":'):
            seen_guard = True
        elif seen_guard and line.startswith("MUTATIONS"):
            below += 1
    return below


def main() -> int:
    problems: list[str] = []
    total = 0
    # The rule every count below rests on, proved first. A rule degraded to an
    # exact match, or one that stopped seeing a second match, would leave this
    # gate green over today's tree and wrong over a reformatted one, and only
    # these cases tell the two apart. Milliseconds, and quiet unless it fails.
    if mutation_anchor.self_test(quiet=True):
        problems.append("the anchor rule in scripts/mutation_anchor.py failed its self-test")
    for path, base in TABLES:
        stranded = rows_after_entry_point(path)
        if stranded:
            problems.append(
                f"{path}: {stranded} MUTATIONS block(s) below the __main__ guard -- "
                "this gate imports the module and counts them, a real run does not"
            )
        module = load(path)
        table = getattr(module, "MUTATIONS", None)
        # An empty or missing table passes every assertion below while proving
        # nothing, which is the shape this repository keeps recording.
        if not table:
            problems.append(f"{path}: no MUTATIONS table, or it is empty")
            continue
        intact = 0
        # Rows with no anchor, named in the summary: they are counted in the
        # table and not checked here, and a line saying "N/N" over a table that
        # holds them would claim a check this gate did not make.
        unanchored: list[str] = []
        for mutation in table:
            # An environment mutation has no anchor: `scripts/mutate_python.py`
            # perturbs `RUSTUP_TOOLCHAIN` for the gate whose whole subject is
            # that variable, and no edit to a tracked file produces it.
            #
            # **Guarded on `env`, not on the empty anchor.** A skip keyed on the
            # anchor alone would silently excuse a *file* mutation whose `before`
            # had been emptied, which is the one thing this gate exists to catch.
            if not mutation.before:
                if not getattr(mutation, "env", None):
                    problems.append(
                        f"{path}: {mutation.name} -- no anchor and no env, so this "
                        "row perturbs nothing and cannot fail"
                    )
                unanchored.append(mutation.name)
                continue
            target = base / mutation.path
            if not target.exists():
                problems.append(f"{path}: {mutation.name} -- {mutation.path} does not exist")
                continue
            # `read_text` translates newlines, so a CRLF file is counted as if it
            # were LF -- which is what every anchor in every table is written
            # with. That must stay the SAME convention the harnesses match under,
            # and for a while it was not: they read bytes, and `mutate_viewer.py`
            # had no normalisation, so this gate was green on 289 anchors while
            # that harness could match none of the multi-line ones. A guard
            # reading its subject differently from the thing it guards is
            # measuring a different file. See `docs/TRAPS.md`.
            #
            # `.gitattributes` has pinned `* text=auto eol=lf` since 2026-08-26,
            # so the two conventions no longer diverge at checkout on any
            # platform. That removes the everyday case and not the requirement:
            # what this comment asks for is that the gate and the harnesses agree
            # about the file, whatever wrote it, and a tool rewriting a source in
            # text mode on Windows still produces CRLF.
            #
            # **Counted by the harness's own rule**, which for the frontend and
            # viewer tables ignores whitespace (`mutation_anchor.py`). Counting
            # those here with `str.count` would be this gate measuring a
            # different thing from what it guards, the defect described above,
            # only for spaces instead of line endings.
            try:
                found = len(
                    mutation_anchor.spans(
                        target.read_text(encoding="utf-8"),
                        mutation.before,
                        tolerant=mutation_anchor.tolerant_for(path),
                    )
                )
            except mutation_anchor.AnchorError as error:
                problems.append(f"{path}: {mutation.name}\n       its {error}")
                continue
            if found == 1:
                intact += 1
            else:
                problems.append(
                    f"{path}: {mutation.name}\n"
                    f"       anchor occurs {found}x in {mutation.path}, expected 1.\n"
                    f"       Read the line. Three things look like this: the anchor has\n"
                    f"       drifted and needs re-aiming, a killed harness left its edit\n"
                    f"       behind, or a mutation harness is running RIGHT NOW and this\n"
                    f"       is its edit in flight -- check before concluding."
                )
        checked = len(table) - len(unanchored)
        total += checked
        mark = "[OK]" if intact == checked else "[FAIL]"
        print(f"{mark} {path}: {intact}/{checked} anchors present exactly once")
        if unanchored:
            print(
                f"       {len(unanchored)} row(s) with no anchor, not checked here: "
                + ", ".join(unanchored)
            )

        # Only the Rust table has platform-gated tests; the frontend ones run
        # under one Node. Scanning the others would be a check with no subject,
        # which passes exactly like one that looked.
        if path != "scripts/mutate_rust.py":
            continue
        # Does the test each mutation names exist at all? A name that matches
        # nothing selects nothing, so the mutation reports SURVIVED --- which
        # reads as a gap in the tests rather than a mistake in the table.
        defined = test_names(base / "src")
        # A scan that found no test at all agrees with a clean tree about every
        # mutation below, which is the same shape as the empty-table guard.
        if not defined:
            problems.append(f"{path}: no #[test] functions found under {base / 'src'}")
            continue
        for mutation in table:
            if mutation.expect not in defined:
                problems.append(
                    f"{path}: {mutation.name}\n"
                    f"       expects `{mutation.expect}`, which is not a #[test] function\n"
                    f"       anywhere under {base / 'src'}. `cargo test` would select\n"
                    f"       nothing, so the harness refuses the whole table over it.\n"
                    f"       Either the test was renamed, or the name is a typo."
                )
        print(f"[OK] {path}: every mutation names one of the {len(defined)} tests in the tree")

        gated = gated_tests(base / "src")
        # A scan that found no gated test at all passes every mutation below
        # while proving nothing -- the same shape as the empty table above, and
        # this tree has had two such modules since 2026-08-19.
        if not gated:
            problems.append(f"{path}: no platform-gated test modules found under {base / 'src'}")
            continue
        declared = 0
        for mutation in table:
            # **Absent from the map, not merely falsy.** `gated_tests` puts an
            # ungated test nowhere and a test gated to nothing this project
            # ships --- `#[cfg(target_os = "linux")]` --- in as the empty set, and
            # those two mean opposite things: the first compiles everywhere and
            # needs no declaration, the second compiles nowhere the harness can
            # run and is exactly what the refusal below exists to reject.
            # Reading them both as "nothing to say" made that refusal
            # unreachable, so a mutation naming a linux-only test passed this
            # gate and would report SURVIVED on every platform.
            if mutation.expect not in gated:
                continue
            platforms = gated[mutation.expect]
            if platforms >= SHIPPED:
                # Reachable on both shipped platforms, so no declaration is
                # needed -- one rule with a test on each side of the cfg.
                #
                # ⚠ **This was `len(platforms) > 1` until 2026-09-02, and that is
                # not the same test.** It reads "gated more than once" as "gated
                # everywhere", which holds for the windows+macos pair it was
                # written against and fails for any single predicate admitting
                # two platforms of three -- `#[cfg(unix)]` being exactly that.
                # The question is whether the named test exists on the platform
                # the harness is running on, so it has to be asked against the
                # shipped set rather than against a count.
                declared += 1
                continue
            if mutation.only_on in platforms:
                declared += 1
                continue
            if not platforms:
                problems.append(
                    f"{path}: {mutation.name}\n"
                    f"       expects `{mutation.expect}`, which is gated to no platform\n"
                    f"       this project ships, so no run of this harness can ever\n"
                    f"       reach it and no only_on value would be true."
                )
                continue
            if len(platforms) > 1:
                # Two platforms of three, which only became possible with a
                # third: `#[cfg(unix)]` is macOS and Linux. `only_on` names one,
                # so the row is written once per platform it can run on.
                problems.append(
                    f"{path}: {mutation.name}\n"
                    f"       expects `{mutation.expect}`, which compiles only on\n"
                    f"       {', '.join(sorted(platforms))}, and only_on is {mutation.only_on!r}.\n"
                    f"       Elsewhere the test does not exist and the harness refuses\n"
                    f"       the WHOLE table. Write the row once per platform, each\n"
                    f"       with its own only_on."
                )
                continue
            (only,) = sorted(platforms)
            problems.append(
                f"{path}: {mutation.name}\n"
                f"       expects `{mutation.expect}`, which compiles only on {only} ---\n"
                f"       gated either as a test module or by a `#[cfg]` on the test\n"
                f"       itself, and only_on is {mutation.only_on!r}.\n"
                f"       On any other platform that test does not exist, and the\n"
                f"       harness refuses the WHOLE table over an unknown name.\n"
                f'       Set only_on="{only}".'
            )
        print(f"[OK] {path}: {declared} mutation(s) aimed at platform-gated tests declare it")

    if problems:
        print()
        for problem in problems:
            print(f"[FAIL] {problem}")
        return 1
    print(f"[OK] all {total} mutation anchors are aimed at code that exists, exactly once.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
