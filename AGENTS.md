# AGENTS.md — tpdf

Canonical, portable project knowledge for any coding agent working in this repository.
Claude Code and Codex both load it directly; there is no `CLAUDE.md`.

Personal cross-repo policy (git workflow, account enforcement, quality gates, per-OS
notes) lives in `tstone-1/agent-memory` and is **not** repeated here. This file records
only what is true of tpdf specifically.

Six files hold what this file does *not* carry in full. None is auto-loaded, on purpose; the
indexes here exist so that the decision to read an entry is an informed one, not a guess.

- [`docs/TRAPS.md`](docs/TRAPS.md): the trap list, indexed by group below.
- [`docs/RATIONALE.md`](docs/RATIONALE.md): the worked-out account behind each rule — the
  measurements, what they cost, and which earlier sentence they corrected.
- [`docs/TEXTEDIT.md`](docs/TEXTEDIT.md): what the text editor admits.
- [`docs/SUBSYSTEMS.md`](docs/SUBSYSTEMS.md): signatures, forms, tabs and the worker's writers
  and readers. *Stack* indexes these two.
- [`docs/DETAIL.md`](docs/DETAIL.md): the long-form paragraphs of *Licensing*,
  *Every PDF is hostile input*, *Stack*, *Quality gates*, *Known traps* and *Repository facts*.
- [`docs/VERIFICATION.md`](docs/VERIFICATION.md): the per-feature verification records.

Code comments and other documents say "`AGENTS.md` records ..." in about 100 places;
read them as naming whichever of these files carries the paragraph.

No count of the entries is written here. The authority is `grep -c '^### ' docs/TRAPS.md`, the
*titles* have a gate behind them (`traps` in `scripts/gates.py`, a set diff), and
a count in prose has none: three copies of that number once said 275 and 282 at once.

## What tpdf is

A desktop PDF viewer and editor for macOS, Windows and Linux. Built because nothing on the
market fits: Adobe Acrobat is slow, buggy, and hides its tools behind endless menus;
Foxit is the same shape with a different skin; SumatraPDF is fast and lightweight but
cannot edit.

**The thesis, in one line:** as quick to open as SumatraPDF, with the editing an office needs
(redaction that is verified, signatures, forms and comments), and a UI where you never hunt
for a tool. Matching Acrobat's whole range is not a goal.

Three non-negotiable properties, in priority order:

1. **Fast.** Cold start to first page painted under 300 ms. Scrolling never stutters.
2. **Discoverable.** Every command reachable in two keystrokes via the command palette.
3. **Capable.** Annotations, page operations, forms, signatures, true redaction, and
   eventually in-place text editing.

It also ships `tpdf`, a command-line tool for the same work without the window, with JSON
reports, and a Python client in `api/python`.

Sibling projects built on the same reasoning: `screenpick` (screenshot tools were
bloated), `dblitz` (DB Browser for SQLite was missing things).

---

## Hard constraints

### Licensing: permissive dependencies only

**No AGPL or GPL dependencies. Ever.** This is a deliberate, load-bearing decision, not
an accident of what was convenient.

MuPDF (what SumatraPDF uses) is the obvious engine and was rejected. It is dual-licensed
AGPL / commercial, and the AGPL path costs three things that matter here:

- **It is viral across all of tpdf.** Every line of Rust and Svelte becomes AGPL.
- **It would forbid reusing tpdf code in private or work repositories.** Lifting tpdf's
  text extraction or page-splitting into an internal tool that processes documents at
  work would require AGPL-ing that tool, which is not something an employer's codebase
  can absorb. This is the cost that actually bites, given the surrounding portfolio.
- **It would make relicensing later impossible** without an Artifex commercial licence
  (quoted case by case, $1,500 to $50,000+).

It would also rule out the Mac App Store, whose terms conflict with the GPL family.
Direct notarized distribution (what `screenpick` does) is unaffected.

The repository is **public** and MIT-licensed, which is what that decision was protecting.
The option is now spent rather than held: a copyleft dependency added today would not
merely close a door, it would contradict the licence already granted to everyone who has
cloned this. Do not introduce one. If a copyleft library ever looks necessary, raise it as
a decision rather than adding it.

Two obligations follow from shipping binaries rather than only source, and both are now
executable rather than written down. `THIRD-PARTY-NOTICES.md` reproduces the notices a
binary distribution requires, `scripts/third_party_notices.py` generates it, it ships inside
both installers, and the `notices` gate fails on a stale file or a forbidden licence. Do not
edit it by hand; a hand-maintained notices file is wrong the first time a dependency changes
and nothing says so.

The `notices` gate also enumerates the C++ libraries compiled into libpdfium, which
`cargo metadata` cannot see, and allowlists two benign GPL strings there by file and by
mechanism: [`docs/DETAIL.md`](docs/DETAIL.md) *Licensing*.

### Redaction must be genuine

Redaction removes content. It does not draw a black rectangle over it. Any implementation
that leaves the underlying bytes recoverable is a defect, not a limitation — see
`docs/PLAN.md` §6 for the full subsystem design.

Corollary, and the harder half: **tpdf must never claim a redaction is clean unless it
can prove it.** A verification that cannot decode a carrier has not verified anything. If
any check cannot complete, the result is "not verified", never "clean".

### Every PDF is hostile input

PDFium is native C++ parsing attacker-controlled files, and PDF is a format with
JavaScript, launch actions, embedded executables, recursive object graphs and
decompression bombs in it. Chrome sandboxes PDFium in a separate process for exactly this
reason, and so must tpdf. **In place for the viewer's own render path since 2026-07-28** —
`RenderService` defaults to worker processes on macOS, and `examples/backend_probe.rs` proves the
app process never maps libpdfium by reading the dynamic linker's image table.

**All three platforms are contained, and the detail is in [`docs/DETAIL.md`](docs/DETAIL.md)**
*Every PDF is hostile input*: macOS by `sandbox_init` SBPL, Windows by a low-integrity token
inside a job object, proved from outside the process by `scripts/win_modules.py`, Linux by
Landlock and seccomp (`sandbox_linux.rs`, `docs/THREAT-MODEL.md` §6a); why printing
maps a platform PDF parser into the app process; why `src/bin/` must contain only declared bin
sources; and why normal builds exclude the JavaScript test harness (`npm run build:checks` for
a check build).

Parsing and rendering run in restartable **worker processes** with the platform limits in
`SECURITY.md`. Windows workers can read files and open sockets. Document
JavaScript and launch actions are **disabled by default**. All `lopdf` stream decoding is
bounded. This is a Phase 0 concern, not a hardening pass to be done later — retrofitting
a process boundary is an architectural rewrite.

This constraint is load-bearing in a second way: because concurrent in-process PDFium calls
are undefined behaviour and crash in practice (see Known traps), worker processes are also
the *only* route to parallel rendering. Security and performance want the same
architecture.

`docs/THREAT-MODEL.md` is the worked-out version: what is being defended, the trust
boundaries, each threat against the evidence that it is handled, the sandbox profile in
full, and the residual risks in one list. Every claim there is either measured with the
spike named, or marked untested — keep it that way when adding to it.

The account behind this section: [`docs/RATIONALE.md`](docs/RATIONALE.md) *The process boundary, rung by rung*.

---

Windows releases after 26.10.10 are signed with a Certum Open Source Code Signing
certificate by the Windows leg of `release.yml`. The login is two secrets of the GitHub
environment `signing`, read by `ssign`, an unofficial client built from a pinned commit.
`BUILD.md`, *Signing with the Certum certificate*, has the rules and the fallback by hand;
`docs/THREAT-MODEL.md` §T9 residual 6 has what the login is worth. There is no `.msi` any
more: `ssign` cannot sign one. The public policy is in `README.md`.

## Stack

TypeScript 7 is installed as `@typescript/native` (an npm alias); it supplies `tsc`.
`typescript` aliases `@typescript/typescript6` because `svelte-check` 4.7.6 still
requires the TypeScript 5/6 compiler API. `npm run check` runs both the native
compiler and Svelte diagnostics. Remove the compatibility alias only when the
Svelte checker supports the new compiler API; a plain TypeScript 7 replacement
cannot supply the API that checker imports. See Microsoft's
[side-by-side migration guidance](https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/).

**Existing-text editing is specified in [`docs/TEXTEDIT.md`](docs/TEXTEDIT.md)**; read it before
touching `src-tauri/src/textedit/`. Its topics, in order:

- Text matrices, page CTMs, content bounds, grouping, clips, Identity-H, `text-edit-probe --roundtrip`, text direction.
- Explicit layouts, Noto and installed fallback fonts, CJK subsetting, previews.
- Consecutive shows: cursor, line matrix, `TJ` compensation, `TD` leading.
- ActualText tab/bell spacers (`spacers.rs`) and other ActualText spans (`actual.rs`).
- Marked content inside text objects; signed and compound rectangular clips.
- Images: JPEG, CCITT G4 stencil masks, `/SMask`, `/Decode`, `/DecodeParms`, `/Metadata`.
- Preserved Form XObjects, their bounds, the 32 MiB image budget, empty glyphs.
- Tagged structure: RoleMap, block attributes, containers, lists, tables, producer shapes, pinned content.
- Render modes, layout attributes on figures and tables, WinAnsi TrueType, word spacing.
- Composite fonts and ligatures, refusal wording and the survey, Type3 fonts.
- Embedded Type 1 programs, word gaps in fonts without a space, kept kerning (`kerning.rs`).
- Non-embedded and standard-14 Latin fonts, the second producer sample, CID-keyed CFF.
- `cm` inside a text block, the 1e-6 ink allowance, untagged StructParents, patterns, skewed text.
- PowerPoint exports.

**[`docs/SUBSYSTEMS.md`](docs/SUBSYSTEMS.md)** has these sections. Each bullet begins with a
`## ` title there, in order; the `subsystems` gate holds the two equal.
<!-- subsystems-index -->

- Signatures, forms and tabs: visual signatures and their Keychain/DPAPI store; the digital-signature warning before any write; certificate signing: the worker/app split, `sign_prepare.rs`, `sign_cms.rs`, `keystore.rs`, timestamps, long-term data; the OS trust check (`trust.rs`); AcroForm filling (`forms.rs`), choice answers by option index, new fields (`formfields.rs`); `documenttabs.ts`; two Windows worker-cleanup rules.
- What the worker writes and reads, and the password: `lopdf` append, rewrite, copies, print, merge, `verify::scan`; opening, holding the password, saving, every `lopdf` parse taking it; comments, links and properties read through `lopdf`; PDFium paints the marks.
- A document made from pictures.
- Setting and removing a password.
- A smaller copy.
- A text layer over a scanned page.
- Drawings under a redaction.
- A signature image from a file.
- Comparing two documents.
- Text on every page.

**The command-line tool** is `cli/` and a second binary, `bin/tpdf-cli.rs`, in `src-tauri/src/`.
A subcommand is one module and one line in `COMMANDS` (`cli.rs`, *Adding a command*). Every
command reaches a document through a sandboxed worker (`Env::worker`) and never parses
in-process. `--json` output is a contract, `report::SCHEMA`: the samples in
`src-tauri/testdata/cli/`, regenerated with `TPDF_CLI_SAMPLES=write`, are held against
`README.md` and the Python types (`api/python/test_reports.py`). Four rules exist in Rust and
TypeScript (`words.rs`, `cli/verify.rs`, `reading.rs`, `cli/regions.rs`), and
`src/lib/cli{wording,reading,regions}.test.ts` hold each to its original through the samples.
Commands: `docs/build/running.md`, *The command-line tool*.

The **shell is settled**, and since 2026-07-27 so is the **PDF layer** — Phase 0 proved
each provisional choice and the verdict is recorded per row (see `docs/PLAN.md` §9).

| Layer | Choice | Status |
|-------|--------|--------|
| Shell | Tauri 2 | Settled |
| Frontend | Svelte 5 (runes), TypeScript `strict: true`, Vite | Settled |
| Backend | Rust | Settled |
| Platforms | macOS + Windows; Linux since 26.10.19 (deb and AppImage, no updater) | Ubuntu 24.04 is the build floor (glibc 2.39, `check_glibc_floor.py`). The README records additional Ubuntu releases tested with the published deb. |
| Rendering + text extraction | PDFium via [`pdfium-render`](https://docs.rs/pdfium-render) (BSD-3-Clause) | **Settled** — renders, extracts and sandboxes correctly; not usable for redaction (spikes 0.1, 0.3, 0.5) |
| Object graph + content streams | [`lopdf`](https://docs.rs/lopdf) (MIT) | **Settled** — surgical rewriting and sanitation both work, with our own mark-and-sweep and an encryption guard (spikes 0.3, 0.4, 0.6) |
| Hardened structural rewrite | [QPDF](https://qpdf.readthedocs.io/) (Apache-2.0) | Candidate — not required for the rewrite, and **no longer wanted for encryption either**: `lopdf`'s own `Document::encrypt` preserves it, measured against `qpdf` field for field (2026-08-28). Object streams remain |
| macOS print dialog | PDFKit + AppKit via [`objc2`](https://docs.rs/objc2) (Zlib OR Apache-2.0 OR MIT) | **Settled** — paginates and runs the panel; also the independent parser every print job is read back with |
| Windows print dialog | `Windows.Data.Pdf` + GDI via [`windows`](https://docs.rs/windows) (MIT OR Apache-2.0) | **Settled** — reads the job back; PDFium draws each page in a worker and GDI puts it on a printer DC; tpdf's preview is the dialog (`printers_win.rs`, `print_layout.rs`), `PrintDlgW` only for `print_document`. Raster where macOS is vector; see below |
| Linux print, sandbox, trust, keys | `gtk` (MIT) dialog with the PDF handed to CUPS; `landlock` (MIT OR Apache-2.0) + `seccompiler` (Apache-2.0 OR BSD-3-Clause); `rustls-webpki` (ISC) against the system CA bundle; `cryptoki` (Apache-2.0) for PKCS#11, `pkcs12` (Apache-2.0 OR MIT) for an ECDSA certificate file | **Settled** — the print read-back is PDFium in a worker, not an independent parser |
| XMP metadata | [`quick-xml`](https://docs.rs/quick-xml) (MIT) | **Settled** — reads the catalog's `/Metadata` packet for conformance claims. Already in the tree through Tauri's `plist`, so it adds no package; namespace-aware, and expands no entity |
| Certificates in a signature | [`cms`](https://docs.rs/cms) + [`x509-cert`](https://docs.rs/x509-cert) + [`der`](https://docs.rs/der) (Apache-2.0 OR MIT) | **Settled** — reads the signer's certificate out of `/Contents`: subject, issuer, serial, validity. The chain is the OS's: `trust.rs` asks the system trust store, offline, whether the signer chains to a root it trusts (no revocation); `builder` assembles the CMS the OS signs (`sign_cms.rs`). PDFium's read-only signature API is not a second implementation but *is* the differential, through `signature-probe` |

The PDFium pin is `pdfium-8154-tpdf.1`, installed by `scripts/fetch_pdfium.py` and
verified by digest. TPDF builds the unpatched 8154 source through
`.github/workflows/pdfium.yml`; archives carry source/toolchain provenance and
licensing notices. Our RTL report (PDFium issue 561066233) was fixed upstream by a
revert, so 8044's patch went; `scripts/pdfium_verify.py` pins the two known
mixed-direction limitations to upstream's exact output.
The pin covers mac-arm64, win-x64 and linux-x64. Engine releases are prereleases with
Latest disabled so they do not replace the application updater's release.
Phase 0 measurements used `chromium/7881`; they remain historical evidence.
On a pin change, re-run the compatibility probes in `docs/build/pdfium-probes.md`.

`pdfium-render` hides its bindings accessor; raw-interface callers go through
`progressive::bind` ([`docs/DETAIL.md`](docs/DETAIL.md) *Stack*).

Window text comes from `catalog()` in `src/lib/i18n.ts`; rules and the German glossary:
[`docs/DETAIL.md`](docs/DETAIL.md) *Interface language*.

Same shell as `screenpick`, chosen because the muscle memory transfers and Rust does the
heavy work while the webview does the UI.

**Dependencies beyond the table** — the two search crates, the certificate and XMP readers, the signature checkers,
`fax`, and the four Tauri plugins — are listed with their licences and package costs in
[`docs/DETAIL.md`](docs/DETAIL.md) *Stack*. The network authorities are two: `tauri-plugin-updater`,
and signing, which asks a timestamp authority (`tsa.rs`) and, for long-term signing, the OCSP
and CRL hosts the certificates name (`longterm.rs`), as adding validation data to a signed
document does; `docs/THREAT-MODEL.md` §T9, §T10. Check every new dependency against the
licensing constraint with `cargo metadata` over the whole tree, never from its README.

### What each library is, and is not

Be precise about this. The 2026-07-26 audit found the earlier framing implied a complete
editing stack where there is none.

- **PDFium is a renderer and text extractor** with a limited object-mutation API. It is
  what Chrome ships, so it is correct on the long tail of malformed real-world PDFs in a
  way no younger library is. It does **not** provide semantic content-stream editing,
  structural sanitation, signature creation, paragraph layout, or font-subset extension.
- **lopdf is a low-level syntax layer.** It gives the object graph and decoded content
  operators; PDF *semantics* are left entirely to us.
- **QPDF** was the candidate for the redaction rewrite path because it does hardened
  structural rewriting with garbage collection of unreachable objects. That garbage collection
  is now `sweep.rs`, so what remains for QPDF is object streams, as the stack table says.

The honest consequence: **tpdf is building most of an editor engine itself.** These
libraries remove the rendering and parsing problem, not the editing problem. Plan
schedules accordingly.

Apache PDFBox was evaluated and rejected — it is the best reference implementation for
forms and signing, but it is Java, and a JVM in a Tauri app defeats the entire premise.
It remains useful as a *behavioural oracle* to test against.

Pure-Rust renderers were considered and are not yet ready to be the primary engine.

The account behind this section: [`docs/RATIONALE.md`](docs/RATIONALE.md) *The PDF layer: what each dependency cost to settle*.

---

## Versioning

**CalVer `YY.M.MICRO`** (`26.8.0` = first August 2026 release). MICRO starts at 0 and
increments per release within the month. Same scheme as `screenpick`.

Following `screenpick`, **four files must agree** on every version bump:

1. `package.json`
2. `package-lock.json` (top-level *and* the root package entry — `npm version <v> --no-git-tag-version` does both)
3. `src-tauri/Cargo.toml`
4. `src-tauri/tauri.conf.json`

Then run `cargo check` to refresh `Cargo.lock`.

Each release is a `Release vYY.M.MICRO: ...` commit. Unreleased work sits under
`## [YY.M.MICRO] - Unreleased` in `CHANGELOG.md`; the date replaces `Unreleased` only at
release time.

That heading form is safe: `release.yml` reads nothing from `CHANGELOG.md`, so re-read its
literal `releaseBody` each release. The weekly limit ended with 26.10.11, and there is
no rule about how often to release: the maintainer decides
([`docs/DETAIL.md`](docs/DETAIL.md) *Versioning*).

---

## Quality gates

`scripts/gates.py` runs them all, and **is** the gate list rather than a description of
one. `BUILD.md` names that one command and deliberately does not repeat the commands
underneath it.

Run `python3 scripts/review_coverage.py --record` after deep reviews. Commit its ledger,
report full/current percentages and resume with `--list remaining` or `--list revisit`.

`types` temporarily mutates the working tree. Run other compilers/tests, including
`check_windows.py`, only after it finishes.

Use `CARGO_BUILD_JOBS=2` for local Windows builds, as the gate runner does.
The memory measurements and Linux bound are in the detailed gate notes below.

For Windows DLL initialization failures under an outer execution sandbox, see
`docs/DETAIL.md`, *Quality gates: release workflow and Windows measurements*.

Keep the macOS target in `.cargo/config.toml` and `src-tauri/tauri.conf.json`
in sync with the pinned PDFium minimum (13.0). The toolchain gate checks both;
release verification checks the packaged binaries. Run Cargo from this checkout,
also with `--manifest-path`, so it sees the root config. See `BUILD.md` for the
build-cache rationale and environment override.

That is a deviation from the portfolio rule, which says a release checklist must state
every gating command verbatim with its flags. The rule exists because a hand-copied
command quietly loses a `--locked` or an `--all-targets` and then tests something weaker
than the real gate. Keeping the commands in exactly one executable place satisfies the
intent without the copy that has to be re-verified. Ask the script, not a document:

```
scripts/gates.py --list
```

**What each gate guards, and why it exists, is indexed in [`docs/DETAIL.md`](docs/DETAIL.md)**
*Quality gates*, together with the ordering (`toolchain` first, `notices` last), the `save.rs`
directory split, and the README and reply-shape checks. Gates on one platform never compile another's `cfg` lines: before pushing a change
that touches one, and before a tag, run `scripts/check_windows.py` on a Mac or `scripts/check_linux.py`
on Windows (`BUILD.md` step 5). `scripts/run_on_windows.py` runs tests.

**`App.svelte` is the layer no gate reaches, so state is born outside it rather than extracted
from it later.** Anything shaped like a walk, a set, a cache or a map — anything holding state
past the wiring and the markup — starts life as a `src/lib` module with its own unit tests; the
component keeps the object literals that join things and the markup. This is a rule and not a
taste, because three trap entries locate shipped defects at exactly this join and every
extraction so far happened after one: *An id and a slot are both `number`, so a mark drawn on the
last page vanished*, *An "already asked" set keyed by a slot is renumbered by the next deletion*,
and *A feature can be inert in the application while three layers of tests pass*, which is the
`wiring` gate's own founding defect. No test imports `App.svelte`; its net is that gate plus
harnesses that need a screen.

The toolchain pin (`rust-toolchain.toml`, enforced because `RUSTUP_TOOLCHAIN` overrides it),
why `--locked` must sit on the first resolving command, and how CI and `ci.yml`'s fork threat
model came about: [`docs/DETAIL.md`](docs/DETAIL.md) *Quality gates*.

**So `gh run list --workflow=ci.yml --branch main --limit 1` is now the cheapest first thing to
do in a session, and it answers a question a handover cannot.** A handover is written before the
run it triggers finishes, so it is authoritative about the code and structurally stale about the
build; and on a three-platform repository the machine that files it cannot compile the
platform-specific code of the other two. Establishing green first costs one command, and it converts every later
failure into a statement about your own change. Select the workflow rather than taking the newest
run, and read the job count beside the conclusion — three jobs (macOS, Windows, Ubuntu), not one.

**Ask `--workflow=audit.yml` too.** A release needs both green (`BUILD.md` step 9), and `Audit`
turns red with no commit of ours: on 2026-10-16 a yank of `zip` made it fail all day while
`ci.yml` stayed green, and a session that asked only `ci.yml` called the tree ready.

What CI structurally cannot cover, and the reason `BUILD.md` still schedules them by hand:
`window_checks.py` and `mutate_viewer.py` drive a real window and need an unlocked,
unoccluded screen, so on a headless macOS or Windows runner they do not fail, **they hang** —
which is the failure shape this repository is least able to read, since a hang and a pass both
produce no red. The mutation harnesses rebuild per mutation and take minutes. Linux is the
exception: Xvfb is a screen, so since 2026-10-15 the Ubuntu job runs `viewer_check.py` on a
debug checks build, the one check in CI that sees the window come up blank (`ci.yml`, its last
step).

`release.yml` (tag-only, invokes `scripts/gates.py`, signs `libpdfium.dylib` before bundling,
creates a draft) and the Windows viewer measurements — including the warning that every harness
supplies a stderr no Explorer-launched app has — are in [`docs/DETAIL.md`](docs/DETAIL.md)
*Quality gates*.

Short fuzz runs must advance beyond corpus initialization; compare `INITED` and
`DONE` execution counts as described in `BUILD.md`, *Fuzzing*.

Every *measurement* in this file is macOS arm64 unless it says otherwise. The two
platforms differ enough — on pre-spawn cost, on render constants — that carrying a macOS
number over is a guess rather than an estimate, so a Windows figure is always labelled.

The account behind this section: [`docs/RATIONALE.md`](docs/RATIONALE.md) *The gates, one at a time*.

---

## Known traps

Things already paid for once, or verified before writing code. Add to the list rather
than rediscovering.

**The traps and the index of them both live in [`docs/TRAPS.md`](docs/TRAPS.md).** The table
of contents at the top of that file names every entry by title, grouped by area; the entries
themselves follow, in the order they were written. Open that table of contents before working
in any area named below, and then read the entry — **a title is a claim, not the lesson**.
Several of them are the opposite of what they sound like, which is why they were written down.

The thirteen groups, and when each is worth opening:

- **PDFium: rendering, mutation and page state** — calling the render engine, or editing the
  objects on a page.
- **PDFium: text, coordinates and outlines** — extracting text, converting between a page's
  coordinate systems, or resolving a destination.
- **Text matching, and scripts that are not English** — search, case folding, and any
  document whose text is not plain ASCII.
- **The worker boundary, the sandbox and the pool** — anything crossing into a worker
  process, or deciding what one is allowed to do.
- **The document model: saving, structure, signatures** — writing a document: appends,
  rewrites, encryption, the page tree, annotations, signatures.
- **Tauri, the webview and startup** — the shell, the window, the menu, and anything about
  cold start.
- **Rust and macOS** — language and platform behaviour that surprised us, with no PDF in it.
- **Measuring: what a number can and cannot say** — before quoting any benchmark, delta,
  rate or coverage figure, including one already written down.
- **Writing a check that can fail** — adding or changing any test, control or assertion.
  The largest group, and the one most often the real answer.
- **Harnesses: running checks and reading what they print** — running the mutation
  harnesses, the window checks or the gate runner, and reading what comes back.
- **Windows and portability** — anything under `#[cfg(windows)]`, and anything a gate
  running on a Mac structurally cannot see.
- **Fixtures** — generating or extending a corpus under `testdata/`.
- **Documents as controls** — editing this file, `docs/PLAN.md`, `BUILD.md`, `CHANGELOG.md`
  or the threat model, where the prose is itself a control something else is checked against.

New traps go in `docs/TRAPS.md` in one commit: the entry under a `### ` heading, and its title
verbatim as a bullet under the matching `## ` group in that file's table of contents. The
`traps` gate diffs the two as **sets**, both ways. It refuses a bullet
with a parenthetical gloss, unless the checker's `ALLOWED_PARENTHETICAL` names the
title, and it holds the thirteen group names above against the `## ` groups there, both ways.

## Repository facts

- GitHub: `tstone-1/tpdf`, **public**, MIT (`LICENSE`).
- **Line endings are pinned by `.gitattributes`, not by anyone's `core.autocrlf`.**
  `* text=auto eol=lf`, plus `binary` for the image, font and PDF extensions. Added
  2026-08-26; before it, every blob in git was LF while a Windows working tree held 236
  files as CRLF and 52 as LF, and `src-tauri/src/warm.pdf` — a tracked PDF that
  `include_bytes!` puts inside the shipped executable — was converted on checkout and
  compiled in damaged. That entry in the trap index is worth reading before adding any
  mostly-ASCII binary format to the tree, because `eol=lf` alone would not have caught it.
  Do not set `core.autocrlf` per clone: the attributes override it, so a per-machine
  setting is both unnecessary and a thing only one machine would have.
- Public since 2026-08-02 without a history scrub; why that held, and the identity to set
  repo-locally on a Windows clone: `docs/DETAIL.md` *Repository facts*.
- **The `APPLE_*` secrets survive the flip; a workflow that reads them must not.**
  Repository secrets are not exposed by making a repository public, but fork pull requests
  now exist. `release.yml` is tag-push-only and therefore unreachable from a fork; `ci.yml`
  references no secret, runs on `pull_request` rather than `pull_request_target`, and asks
  for `contents: read`. Keep that split — it is the whole of the fork threat model.
- Landing page and cache rule: `docs/DETAIL.md` *Quality gates*.
- Commit identity resolves automatically from the path via the `includeIf "gitdir:"` rule
  in `~/.gitconfig` — anything under `~/Developer/github.com/tstone-1/` gets
  `48162401+tstone-1@users.noreply.github.com`. Verify rather than assume if the clone
  ever lives elsewhere.
- `gh auth switch --user tstone-1` before pushing.
- Default branch: `main`.
