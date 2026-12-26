#!/usr/bin/env python3
"""Runs every quality gate, and is the definition of what the gates are.

AGENTS.md carries a rule learned the expensive way on `screenpick`: a release
checklist weaker than the gate it exists to satisfy is worse than no checklist,
because following it faithfully still produces a red build -- and the failure
arrives after the release is cut. The usual fix is to copy each command into
the checklist verbatim, flags and all, and to keep re-checking that the copy
still matches.

This script removes the copy. `BUILD.md` names one command; the gates live
here, once. Both `.github/workflows/ci.yml` and `release.yml` invoke this script
rather than re-listing the commands in YAML, which is what makes the checklist,
the local run and CI the same object rather than three things that agree today.

(This paragraph said remote CI was "deliberately not here while the project is
pre-release and single-machine" until 2026-08-02. Being single-machine was never
an argument for skipping CI -- it is an argument *for* it, and the first run
found three real defects, one of them a Windows build that had been broken for
two days on a commit whose author had watched this script report 9/9.)

Usage:
    scripts/gates.py              # run all gates, report, exit 1 if any failed
    scripts/gates.py --list       # print the commands without running them
    scripts/gates.py --gate fmt --gate clippy

Every gate runs even when an earlier one fails. Locally that is what you want:
one pass tells you everything that is wrong, rather than making you re-run to
discover the next problem. The exit code is still non-zero if any failed.

`cargo test --locked` runs the unit tests and is also a lockfile gate: it fails
on a `Cargo.lock` that was not committed after a `cargo update`, and it compiles
the test targets, which is where `--all-targets` clippy findings and broken
test-only code show up.

That second promise could not fire until 2026-08-05, and the reason is gate
*order* rather than anything wrong with the command. clippy is the first cargo
command in this list that resolves dependencies, and it carried no `--locked` --
so an edited `Cargo.toml` sitting beside a stale committed `Cargo.lock` had the
lockfile quietly rewritten to match, by the gate directly above the one whose job
is to notice. `cargo test --locked` then read a lockfile that was already correct
and said so. clippy takes `--locked` now as well. The shape worth carrying: a
lockfile gate is only as strong as the *earliest* resolving command in the run,
whatever flags the later ones carry.

`cargo build --bins --examples` is there because **neither of the two gates above
links a binary**, and on 2026-07-29 this sweep reported 7/7 on Windows while
`npm run tauri build` failed outright. clippy stops at metadata and never calls
the linker at all; `cargo test` does link each binary target, but with its `main`
replaced by the test harness's own, so anything reachable only from `main` is
dead code the linker drops. `backend_probe.rs` referenced two dyld symbols that
exist on no other platform, and both gates were blind to it for exactly that
reason. A gate list that never links what it ships cannot see a link error.

`--examples` is not decoration on that flag, it is where the spike
harnesses went on 2026-07-31 when they stopped being `[[bin]]` so the installer
would stop shipping them. `backend_probe.rs` --- the file that motivated this gate
in the first place --- is one of them, so dropping `--examples` would silently
narrow the gate back to the state it was added to fix, and the only target left
under `--bins` is the app itself.

`toolchain` runs **first, and must**: if the compiler is not the one we think,
every result after it is a statement about a different toolchain. It asserts that
the running rustc matches `rust-toolchain.toml`, and that clippy and rustfmt were
built from the same commit. The failure it exists for is invisible otherwise --
`RUSTUP_TOOLCHAIN` in the environment overrides the pin file completely and
silently, which a CI action whose job is installing a toolchain may well set, and
then the pin added to stop a new stable turning `main` red is doing nothing while
everything stays green. A pin nothing verifies is indistinguishable from no pin.

`notices` runs **last, and must**: it reads `dist/assets/*.js.map` to find which npm
packages the bundler actually put in the shipped output, so it needs the `build`
gate above it to have run. It is two checks in one command -- that
`THIRD-PARTY-NOTICES.md` still matches what the dependency tree would generate,
which is the binary-distribution obligation, and that no GPL, LGPL or AGPL
licence has appeared anywhere. The second half covers a population `cargo
metadata` structurally cannot see: the C++ libraries compiled into
libpdfium, enumerated from `vendor/pdfium/licenses/`. All three of its failure
modes were proved by mutation before it was trusted.

`bundleshare` reads every emitted JavaScript chunk after the normal build and
requires zero optional harness implementation. The separate `build:checks`
profile is for native UI probes; it must never be packaged as a normal release.

`fuzz` builds all targets in the independent fuzz package with its locked graph.
This catches stale Plan constructors even when the application compiles cleanly.

`traps` is the one gate whose subject is prose, and it is here because prose is
the only artifact in this repository that nothing mutates. `docs/TRAPS.md` is
indexed by title in its own table of contents, grouped the way `AGENTS.md` names
the groups, and an index missing an entry answers "is there a trap about this?"
with a confident no. The *count* had already been moved to `grep -c` authority and stopped
drifting; the titles had not, and were three short on the day this was written.
It compares the two as **sets**, which is the invariant -- a tally goes stale the
next time an entry is added, and a set diff needs no number at all.

`subsystems` is the same comparison for `docs/SUBSYSTEMS.md` and the list of its
sections in `AGENTS.md`'s *Stack*, added 2026-10-05 when that list was six
sections short with nothing red.

`environment` is the same comparison between the `TPDF_*` names the code
contains and the table of them in `docs/build/running.md`: every name in the
shipped sources has a row, and every row names a file that still contains it.

`types` is `anchors` asked the other way round, and the distinction is the whole
of why it exists: `anchors` proves a mutation's `before` is still in the tree,
and that says nothing about whether its `after` still compiles. A replacement
that no longer type-checks hands the harness a compile error instead of a red
test, and until somebody runs that harness -- tens of minutes -- nothing says
so, because `git status` is clean and `anchors` is green. It is the one gate
that writes to the working tree: it applies mutations in batches, type-checks,
and puts the bytes back, with a `.mutations/types-inflight.json` recovery for a
run that is killed between the two. Do not run it and a mutation harness at the
same time, for the same reason two harnesses cannot share a checkout.

`untracked` runs first and refuses a tree holding a file that is neither
tracked nor ignored. `dates` and the other gates that take their population from
`git ls-files` cannot see such a file, so a local run over it reports green for a
commit that will be red; that is how cca0e57 reached `main` on 2026-09-28. `git
add` first, then run the gates.

`corpora` is the same shape aimed at a different list: which `testdata/*.pdf`
files `viewer_check.py` is run against. That list had no home until 2026-08-16 --
it lived in whatever shell loop somebody typed -- and on that day it acquired
`links-rotated.pdf`, a fixture `BUILD.md` already described as a *separate file*
precisely because it reddens two of that harness's rotation checks. Eight red
checks, three chased, none of them a defect. `scripts/viewer_sweep.py` holds the
list now, and this gate runs its `--list` mode: every fixture must be either a
window corpus with a stated purpose or excluded with a stated reason, a corpus
named there and absent from disk is an error, and an exclusion matching nothing
is a warning. Cheap and static, so it runs beside the other prose gates rather
than needing the window the sweep itself does.

`lint` is ESLint with typescript-eslint's type-aware rules and
eslint-plugin-svelte (`eslint.config.js`), at zero warnings. It is what
`npm run check` cannot see: a promise nobody awaits, a value printed as
`[object Object]`, an unkeyed `{#each}`, and the global `confirm`, which a
Tauri webview replaces with an async function that lib.dom still types as
synchronous. A rule switched off, or disabled on one line, says why beside it.
`deadcode` is knip: a file nothing imports, an export nobody else uses, a
dependency nothing needs. What it cannot see is declared in `knip.json`, and
why is in `docs/DETAIL.md`, *Quality gates*. Both were adopted on 2026-12-05.
`format` is Prettier over `src/`, adopted on 2026-12-06: `npm run format` writes
what it checks, and `docs/DETAIL.md` says what the mutation tables need from it.

`ruff` is the same pair for Python, adopted on 2026-12-07: Ruff's default rules
and its formatter over the gates and harnesses under `scripts/`, the fixture
generators and `api/python` (`ruff.toml`). These files are the gates, so a
defect in one weakens every check that runs through it. `scripts/run_ruff.py`
runs the one version `scripts/fixture-tools.txt` pins and refuses any other;
`--write` formats and applies the safe fixes. The mutation tables under
`scripts/mutation_rows/` are linted and not formatted, and no Markdown file is
touched; `ruff.toml` says why.

`pyright` type-checks the same files, adopted the same day
(`scripts/run_pyright.py`, `pyrightconfig.json`). It runs Pyright three times,
as macOS, Windows and Linux, because Pyright reads only the `sys.platform`
branch of the platform it is told it runs on: the gates on one machine
otherwise say nothing about the harness code the other runners execute. Each
run points it at an empty virtual environment, so which third-party packages
a machine happens to have cannot change the findings.

`vitest` covers the front-end logic that has an answer which can be *wrong*
rather than merely ugly: command ranking and matching, the viewer's lifetime and
status plumbing, the scroller's geometry, thumbnails, the outline tree, the a11y
mapping, search's index-to-page mapping and the text stack's rotation and
folding, with session, recents, key and click handling, zoom and the tile
bookkeeping beside them. Deliberately no count here -- `npm run test` prints one,
and a number in a doc comment is wrong the next time a file is added. Behaviour that needs a
document and a window is asserted by `scripts/viewer_check.py` instead, which is
not a gate: it needs a built bundle and a generated fixture, neither of which a
gate run has.
"""

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO_MANIFEST = str(ROOT / "src-tauri" / "Cargo.toml")

#: The oldest Python the scripts run on (`BUILD.md`, *Prerequisites*), which
#: `ruff.toml` and `pyrightconfig.json` name as well.
FLOOR = (3, 11)


def npm() -> str:
    """Resolves npm, which is `npm.cmd` on Windows and not on PATH as `npm`."""
    return shutil.which("npm") or "npm"


# (name, argv, what a failure means). Order is cheapest-first, so a formatting
# slip is reported in a second rather than after a full clippy build.
def gates() -> "list[tuple[str, list[str], str]]":
    """Returns the gate list. A function, so npm is resolved at run time."""
    return [
        (
            # First, because every gate below that reads `git ls-files` is
            # blind to a new file nobody has added yet, and a green run over
            # such a tree does not describe the commit. It happened twice, the
            # second time as commit cca0e57, green locally and red at HEAD.
            "untracked",
            [sys.executable, str(ROOT / "scripts" / "check_untracked.py")],
            "a file on disk is neither tracked nor ignored, so git-listing gates cannot see it",
        ),
        (
            "toolchain",
            [sys.executable, str(ROOT / "scripts" / "check_toolchain.py")],
            "the Rust toolchain disagrees with its pin, or macOS build targets differ",
        ),
        (
            # Before every gate that reads an installed package, the engine or a
            # fixture, so a pull that moved one of them fails here once, with
            # the command that fixes it, rather than as several gates whose
            # messages describe a defect in the code.
            "checkout",
            [sys.executable, str(ROOT / "scripts" / "sync_checkout.py"), "--check"],
            (
                "node_modules, vendor/ or the generated fixtures are older than this "
                "commit: run scripts/sync_checkout.py, then read the other failures again"
            ),
        ),
        (
            "pdfium",
            [sys.executable, str(ROOT / "scripts" / "fetch_pdfium.py"), "--check"],
            "vendor/pdfium is absent or is not the pinned build",
        ),
        (
            "store-nsis",
            [sys.executable, str(ROOT / "scripts" / "check_store_nsis.py")],
            (
                "the Windows Tauri CLI caches NSIS under another folder than the one "
                "build_store_installer.ps1 copies to sign nsExec (SKIP off Windows)"
            ),
        ),
        (
            "traps",
            [sys.executable, str(ROOT / "scripts" / "check_trap_index.py")],
            (
                "the docs/TRAPS.md table of contents disagrees with its entries or with "
                "AGENTS.md's group list, carries an unallowlisted parenthetical, or "
                "AGENTS.md is over its size ceiling"
            ),
        ),
        (
            "subsystems",
            [sys.executable, str(ROOT / "scripts" / "check_subsystems_index.py")],
            (
                "a section of docs/SUBSYSTEMS.md is missing from AGENTS.md's index of it, "
                "or the index names a section that file does not have"
            ),
        ),
        (
            "buildindex",
            [sys.executable, str(ROOT / "scripts" / "check_build_index.py")],
            (
                "a section of docs/build/ is missing from BUILD.md's index of it, the index "
                "names a section that is not there, or a file there is linked from nowhere"
            ),
        ),
        (
            "environment",
            [sys.executable, str(ROOT / "scripts" / "check_env_table.py")],
            (
                "a TPDF_* variable the code names has no row in docs/build/running.md's table, "
                "or a row names a variable the file it points at does not"
            ),
        ),
        (
            # Cheap, and it guards the instrument every other dated claim in the
            # repository is read through. Seventy stamps were written a day and
            # two days ahead on 2026-08-28 before anything noticed.
            "dates",
            [sys.executable, str(ROOT / "scripts" / "check_dates.py")],
            "a tracked file carries a date that has not happened yet",
        ),
        (
            "workflows",
            [sys.executable, str(ROOT / "scripts" / "check_workflow_parity.py")],
            "ci.yml and release.yml no longer run the same gates job",
        ),
        (
            "packages",
            [sys.executable, str(ROOT / "scripts" / "test_packaged_api.py")],
            "the packaged API runner or publication guard failed its controls",
        ),
        (
            # The update checks start the old copy a second time only when its
            # launch check was answered `current`; any other answer is a
            # finding. That rule is one function, and a wrong answer from it
            # either hides a failure or brings back the manual rerun.
            "updatelog",
            [sys.executable, str(ROOT / "scripts" / "test_update_log.py")],
            "the update checks would start the old copy again on an answer that is a finding",
        ),
        (
            "runners",
            [sys.executable, str(ROOT / "scripts" / "test_runner_checks.py")],
            "a remote checkout or platform observation failed its controls",
        ),
        (
            # `pdfium.yml` runs it too, but only when a build input changed, and
            # it also covers the downloads every runner makes before its gates.
            "pdfiumbuild",
            [sys.executable, str(ROOT / "scripts" / "test_pdfium_build.py")],
            "a safeguard of the PDFium build, or of a pinned download, failed its controls",
        ),
        (
            # The disk-change window phase asks this side to change the open
            # copy, since the webview cannot. An unanswered request reads as a
            # window that never noticed; that half runs nowhere but a screen.
            "diskrequests",
            [sys.executable, str(ROOT / "scripts" / "test_tabs_check.py")],
            "window phase coverage or launcher checks failed",
        ),
        (
            # Beside parity rather than folded into it, because parity is
            # structurally blind to this: it compares the two workflows against
            # each other, so four identical wrong fixture paths are perfect
            # parity. That is what happened on 2026-08-29 -- both legs red on the
            # first push that carried them, and the release copies would have
            # blocked a tag.
            "fixtures",
            [sys.executable, str(ROOT / "scripts" / "check_workflow_fixtures.py")],
            "a workflow step names a fixture a runner cannot generate",
        ),
        (
            "fixturebytes",
            [sys.executable, str(ROOT / "testdata" / "test_incremental_pdf.py")],
            "signature fixture conversion changes payload bytes or reserved offsets",
        ),
        (
            "anchors",
            [sys.executable, str(ROOT / "scripts" / "check_mutation_anchors.py")],
            "a mutation is aimed at code that is gone, or a killed harness left its edit behind",
        ),
        (
            # The other half of `anchors`, and the only gate here that writes to
            # the working tree. An anchor that still matches is not a mutation
            # that still works: the `before` can sit untouched while the code
            # around it grows a return value or an enum arm the `after` does not
            # account for, and the harness then gets a compile error where it
            # wanted a red test. Three of those were found in one week, each by
            # a full `--since` run of a harness that takes tens of minutes.
            #
            # It is here rather than in `BUILD.md`'s release list because the
            # defect is *introduced* by a source change and this is what gets run
            # after a source change. Measured 2026-09-21 on a warm tree: 0.4 s
            # when nothing under `src-tauri/src` or `src` has moved since the last
            # run, 1.8 s after a TypeScript edit, ~16 s after a Rust one, 22 s for
            # the whole 2,389-mutation table from an empty cache. The cache is
            # keyed on a digest of every file its checkers read, so it invalidates
            # bluntly and cannot be quietly wrong.
            #
            # `--self-test` is its control, and it is not run here: it plants a
            # replacement that cannot run and requires the sweep to name it.
            "types",
            [sys.executable, str(ROOT / "scripts" / "check_mutation_types.py")],
            "a mutation's replacement no longer compiles, so it can never be executed",
        ),
        (
            # Out of cheapest-first order on purpose: it runs `vitest list`,
            # which costs ~12 s against `anchors`'s 0.3 s. Answering early is
            # the whole point of it -- the question it asks used to be answered
            # by the mutation harness itself, twenty minutes into a run.
            "mutations",
            [sys.executable, str(ROOT / "scripts" / "check_mutation_test_files.py")],
            (
                "a front-end mutation names a test the harness does not run, a suite is in neither "
                "table, or a suite the harness runs has no mutation aimed at it"
            ),
        ),
        (
            "corpora",
            [sys.executable, str(ROOT / "scripts" / "viewer_sweep.py"), "--list"],
            "a testdata fixture is neither a window corpus nor excluded with a reason",
        ),
        (
            # Before the compilers: it reads Python only and answers in a second.
            "ruff",
            [sys.executable, str(ROOT / "scripts" / "run_ruff.py")],
            (
                "a Python file has a lint finding or is not as Ruff formats it; "
                "`python3 scripts/run_ruff.py --write` formats and applies the safe fixes"
            ),
        ),
        (
            # After `ruff`, so a file that does not parse is reported by the
            # gate whose message says so.
            "pyright",
            [sys.executable, str(ROOT / "scripts" / "run_pyright.py")],
            "Pyright found a type error in a Python file, as one of the three platforms",
        ),
        (
            "fmt",
            ["cargo", "fmt", "--manifest-path", CARGO_MANIFEST, "--check"],
            "Rust formatting differs from rustfmt",
        ),
        (
            "clippy",
            [
                "cargo",
                "clippy",
                "--manifest-path",
                CARGO_MANIFEST,
                "--locked",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            "clippy found a lint (warnings are denied)",
        ),
        (
            # Before `test`, because a test whose fixture is absent skips and
            # passes. On 2026-10-17 the Windows desktop had generated its
            # fixtures before two were added on 2026-09-28, so their tests had
            # skipped there for three weeks and a mutation survived that CI
            # would have caught. The workflows generate with these same flags
            # before they run the gates.
            "hosted",
            [
                sys.executable,
                str(ROOT / "scripts" / "ci_fixtures.py"),
                "--check",
                "--signed",
                "--hostile",
            ],
            (
                "a fixture every runner generates is absent here, so the tests that read it "
                "would skip and pass: run scripts/ci_fixtures.py --signed --hostile"
            ),
        ),
        (
            "test",
            ["cargo", "test", "--manifest-path", CARGO_MANIFEST, "--locked"],
            "a test failed, or Cargo.lock is stale",
        ),
        (
            "fuzz",
            [
                "cargo",
                "build",
                "--manifest-path",
                str(ROOT / "src-tauri" / "fuzz" / "Cargo.toml"),
                "--locked",
                "--bins",
            ],
            "a fuzz target does not build, or its lockfile is stale",
        ),
        (
            "bins",
            [
                "cargo",
                "build",
                "--manifest-path",
                CARGO_MANIFEST,
                "--locked",
                "--bins",
                "--examples",
            ],
            "a binary does not link (clippy and cargo test never link one)",
        ),
        (
            # CI ran this probe and the gates did not, so the lopdf 0.48 update
            # (e0d40764) passed 46/46 here and went red on every CI leg: the
            # xref-bomb checks expected an abort that lopdf no longer produces.
            "workerprobe",
            [
                "cargo",
                "run",
                "--manifest-path",
                CARGO_MANIFEST,
                "--locked",
                "--example",
                "worker-probe",
                "--",
                str(ROOT / "testdata" / "text-wide.pdf"),
            ],
            "the worker boundary probe failed (the same step CI runs)",
        ),
        (
            "api",
            [
                sys.executable,
                "-m",
                "unittest",
                "discover",
                "-s",
                str(ROOT / "api" / "python"),
                "-p",
                "test_*.py",
            ],
            "the Python API client or its external CLI workflows failed",
        ),
        (
            "sinks",
            [sys.executable, str(ROOT / "scripts" / "check_webview_sinks.py")],
            "a markup-parsing sink appeared in the frontend (THREAT-MODEL T8)",
        ),
        (
            "wiring",
            [sys.executable, str(ROOT / "scripts" / "check_viewer_wiring.py")],
            "a viewer callback is declared and not wired in App.svelte",
        ),
        (
            "views",
            [sys.executable, str(ROOT / "scripts" / "check_view_after_await.py")],
            "App.svelte reads a document's variable after an await, or has a variable nobody classified",
        ),
        (
            "appstate",
            [sys.executable, str(ROOT / "scripts" / "check_app_state.py")],
            "App.svelte holds a new top-level Map or Set instead of a src/lib module",
        ),
        (
            "docs",
            [sys.executable, str(ROOT / "scripts" / "check_doc_comments.py")],
            "a doc comment documents nothing: an insertion separated it from its declaration",
        ),
        (
            "platforms",
            [sys.executable, str(ROOT / "scripts" / "check_platform_arms.py")],
            "a platform arm is written as 'not these', or the README's Linux differences and the code disagree",
        ),
        (
            "classified",
            [sys.executable, str(ROOT / "scripts" / "check_classified.py")],
            "a registered command is not classified by the window harness",
        ),
        (
            "writers",
            [sys.executable, str(ROOT / "scripts" / "check_writers.py")],
            "a command that writes a file is missing from the threat model's §3 list",
        ),
        (
            "check",
            [npm(), "run", "check"],
            "svelte-check or tsc found a type error",
        ),
        (
            # Type-aware, so after `check`: a type error makes its findings
            # noise. `npm run lint` carries `--max-warnings 0`.
            "lint",
            [npm(), "run", "lint"],
            "ESLint found a problem in the frontend (warnings count as failures)",
        ),
        (
            # After `lint`, so a file that does not parse is reported by the
            # gate whose message names the problem.
            "format",
            [npm(), "run", "format:check"],
            "a file under src/ is not as Prettier writes it; run `npm run format`",
        ),
        (
            "deadcode",
            [npm(), "run", "deadcode"],
            "knip found an unused file, export or dependency in the frontend",
        ),
        (
            "vitest",
            [npm(), "run", "test"],
            "a front-end unit test failed",
        ),
        (
            "build",
            [sys.executable, str(ROOT / "scripts" / "build_frontend.py")],
            "a frontend build profile does not build or loses its checks",
        ),
        (
            "bundleshare",
            [sys.executable, str(ROOT / "scripts" / "check_bundle_share.py")],
            "the unattended harness is over its share of the shipped bundle",
        ),
        (
            "notices",
            [sys.executable, str(ROOT / "scripts" / "third_party_notices.py"), "--check"],
            "THIRD-PARTY-NOTICES.md is stale, or a forbidden licence appeared",
        ),
    ]


def run(name: str, argv: "list[str]") -> "tuple[bool, float, int]":
    """Runs one gate, streaming its output. Returns (passed, seconds, exit code)."""
    print(f"\n=== {name}: {' '.join(argv)}", flush=True)
    started = time.monotonic()
    code = -1
    try:
        completed = subprocess.run(argv, cwd=ROOT, check=False)
        code = completed.returncode
        ok = code == 0
    except FileNotFoundError:
        print(f"[FAIL] {argv[0]} not found on PATH", file=sys.stderr)
        ok = False
    return ok, time.monotonic() - started, code


def linux_memory_gib() -> int:
    """MemTotal from /proc/meminfo in whole GiB, or a large number if unread."""
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) // (1024 * 1024)
    except (OSError, ValueError, IndexError):
        pass
    # Unread means unbounded: Cargo's own default, as before this existed.
    return 1 << 20


def main() -> int:
    """Parses arguments, runs the selected gates, prints a summary."""
    # Said here, once: on an older Python the first gate otherwise dies at
    # `import tomllib`, which names a module and not the cause. Over ssh a
    # Mac's `python3` is the system's 3.9 unless Homebrew comes first on PATH.
    if sys.version_info < FLOOR:
        found = ".".join(str(part) for part in sys.version_info[:3])
        wanted = ".".join(str(part) for part in FLOOR)
        print(f"[FAIL] the gates need Python {wanted} or later, and this is {found}")
        return 1
    all_gates = gates()
    names = [name for name, _, _ in all_gates]

    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n", 1)[0])
    parser.add_argument(
        "--gate",
        action="append",
        choices=names,
        help="run only this gate (repeatable; default: all)",
    )
    parser.add_argument(
        "--list",
        action="store_true",
        help="print the gate commands and exit",
    )
    args = parser.parse_args()

    selected = [g for g in all_gates if not args.gate or g[0] in args.gate]

    if args.list:
        for name, argv, _ in selected:
            print(f"{name:8} {' '.join(argv)}")
        return 0

    if sys.platform == "win32":
        # Linking many examples concurrently exhausted Windows commit memory
        # (os error 1455), aborting rustc and the calling terminal session.
        # Bound the default; an explicit caller setting still takes precedence.
        os.environ.setdefault("CARGO_BUILD_JOBS", "2")
        print(f"[INFO] Cargo build jobs: {os.environ['CARGO_BUILD_JOBS']}", flush=True)
    elif sys.platform.startswith("linux"):
        # A 7.5 GB x86-64 WSL guest with 12 CPUs linked twelve test binaries
        # at once and swapped for over 15 minutes in `cargo test`.
        # The ARM64 GNU linker used over 2.4 GiB per process on Ubuntu
        # 24.04. Five parallel builds exhausted a guest with 12 GiB of RAM.
        gib_per_job = 4 if os.uname().machine in ("arm64", "aarch64") else 2
        jobs = max(1, linux_memory_gib() // gib_per_job)
        if jobs < (os.cpu_count() or 1):
            os.environ.setdefault("CARGO_BUILD_JOBS", str(jobs))
        if "CARGO_BUILD_JOBS" in os.environ:
            print(f"[INFO] Cargo build jobs: {os.environ['CARGO_BUILD_JOBS']}", flush=True)

    # Off CI, a test whose generated fixture is absent fails rather than
    # skipping (`src-tauri/src/fixtures.rs`). A runner cannot generate them all
    # (`ci_fixtures.py` says which), so there it still skips; GitHub Actions
    # sets `CI`. The contract was "skipped on a runner, covered locally", and
    # until 2026-10-18 nothing checked the second half: test output is captured,
    # so a machine missing a fixture passed those tests unseen.
    if not os.environ.get("CI"):
        os.environ.setdefault("TPDF_REQUIRE_FIXTURES", "1")
        print("[INFO] a missing test fixture fails (TPDF_REQUIRE_FIXTURES)", flush=True)

    results = [(name, *run(name, argv), reason) for name, argv, reason in selected]

    width = max(len(name) for name, _, _, _, _ in results)
    print("\n=== summary")
    failed = 0
    for name, ok, seconds, code, reason in results:
        status = "[OK]  " if ok else "[FAIL]"
        # "usually means", not "means". The reason is a static hint attached to
        # the gate, and a non-zero exit can just as easily be the checker itself
        # falling over. On 2026-08-02 `third_party_notices.py` crashed on a
        # Windows encoding bug and this line reported "THIRD-PARTY-NOTICES.md is
        # stale", which sent two rounds of investigation after a content
        # difference that did not exist. The exit code is printed for the same
        # reason: 1 is a checker saying no, and anything else is usually a
        # traceback.
        detail = "" if ok else f"  -- exit {code}; usually means: {reason}"
        # Width from the actual names, not a literal: `toolchain` is 9 and the
        # hardcoded 8 silently broke the column the day it was added. Nothing
        # parses this output -- the mutation harnesses read `cargo test` -- so
        # this is only legibility, but the fixed literal is the same shape as
        # the padded-column parsing trap in `docs/TRAPS.md`.
        print(f"{status} {name:{width}} {seconds:6.1f}s{detail}")
        failed += 0 if ok else 1

    print(f"\n{len(results) - failed}/{len(results)} gates passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
