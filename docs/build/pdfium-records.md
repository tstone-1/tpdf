# PDFium pins and their records

Each engine pin since 8044: what moved, the candidate run that built it, the probes that cleared it, and the release verifications that turned on the engine. Newest first; the record of a new pin goes at the top. Moved here verbatim from `BUILD.md` on 2026-10-23, which indexes this file.

**PDFium 8195-tpdf.2 (2026-12-11).** `Audit` on `4fce4bee` went red: `chromium/8195` had
gained *[M160] Observe PageView and Widget across GetPageViewAtIndex() call-outs* (`2fa2c937`),
a use-after-free fix in `CFFL_InteractiveFormFiller::UpdateFormFieldTextDirection()` and
`CJS_Field::setFocus()`. tpdf calls neither: its form environment has no JavaScript, and it
calls only `FORM_OnAfterLoadPage` and `FORM_OnBeforeClosePage`; `CJS_Field` is not compiled
without V8. `pdfium-bump` opened issue #15 and started the candidate with the newest builder
whose patches apply (`af2a0d74`) and unchanged counts
([run 48742791895](https://github.com/tstone-1/tpdf/actions/runs/48742791895)), which built all
four platforms at once: 68 upstream text tests on macOS and both Linux architectures, 67 on
Windows, no failures, and right-to-left observations identical to 8195-tpdf.1's on every
platform. **The code moved**: against 8195-tpdf.1 the Windows DLL's `.text` is 192 bytes
longer, so the probes were run. `THIRD-PARTY-NOTICES.md` does not change. Probes on Windows 11:
`remove-probe c`; multilingual search 68/68 and encoding search 23/23 with `--lib
vendor/pdfium/bin`; `progressive-probe` identical on vector-heavy and the form; `backend-probe`
42/44 on `vector-heavy.pdf` with two skipped and 41/44 on `text-heavy.pdf` with three skipped,
the descriptor check passing since `4fce4bee`; `worker-probe` 48/48; `win-sandbox-probe`
identical up to the job with low integrity and UI limits. On the Mac mini, on the published mac
archive (digest checked): the engine scan found no V8, only the no-op JavaScript stub, and no
XFA; `worker-bench --mode authority` denied the file read, the temp write and both socket binds
under the worker profile and rendered pixel-identically. The prerelease's evidence archive is
the run's four artifacts without their archives, 76 entries. All 46 gates passed on the
installed engine on Windows, among them 3,875 Rust tests and 834 command-line checks with 3
skipped.

**PDFium 8195-tpdf.1 (2026-12-10).** `Audit` went red with Chrome stable 160 on
`chromium/8195`, and `pdfium-bump` opened issue #14 and started the candidate
([run 48406474890](https://github.com/tstone-1/tpdf/actions/runs/48406474890)), which failed on
all four platforms in the same step: the builder's `public_headers.patch` at `0eb94b2` no longer
applied to `public/cpp/fpdf_deleters.h`. The supplier updated that patch on 2026-11-22
(`02feff9f`). Checked with `git apply --check` against 8195 (`d58b0bd2`) and the `build`
revision its DEPS names (`0c62137b`): at `0eb94b2` only `public_headers.patch` fails, as on the
runners, and at `02feff9f` all five patches the build applies apply. 8195 also adds four
`FPDFTextEmbedderTest` cases, two of them about right-to-left text, so the counts went to 68
and 67 on Windows; the old ones would have failed the next candidate after its compile. The
build pin, the builder and the counts moved together (`e39d24c4`).
[Run 48569928739](https://github.com/tstone-1/tpdf/actions/runs/48569928739) at `e39d24c4`
built all four platforms: 68 upstream text tests on macOS and both Linux architectures, 67 on
Windows, no failures, 9 of 11 ordering cases with the two mixed-direction limitations
unchanged. **The code moved**, a new branch, so the probes were run. `THIRD-PARTY-NOTICES.md`
changes in one line, zlib's header, which 8195 moves from 1.3.2.1 to 1.4. Probes on Windows 11:
`remove-probe c`; multilingual search 68/68 and encoding search 23/23 with `--lib
vendor/pdfium/bin`; `progressive-probe` identical on vector-heavy and the form;
`backend-probe` 42/44 on `vector-heavy.pdf` with two skipped; `worker-probe` 48/48;
`win-sandbox-probe` identical up to the job with low integrity and UI limits. `backend-probe` on
`text-heavy.pdf` was 40/44 with three skipped: *closing gives back every descriptor opening
took* failed, with 8154's engine as well, and four open/close pairs showed one handle coming
and going rather than a leak (`BACKLOG.md`). On the Mac mini, on the published mac archive
(digest checked): the engine scan found no V8, only the no-op JavaScript stub, and no XFA;
`worker-bench --mode authority` denied the file read, the temp write and both socket binds
under the worker profile and rendered pixel-identically. The prerelease's evidence archive is
the run's four artifacts without their archives, 76 files. All 46 gates passed on the
installed engine on Windows, among them 3,874 unit tests and 834 command-line checks with 3
skipped. That this branch move failed at all
is what `check_pdfium_builder.py` now prevents (`91fa5339`, `BUILD.md`).

**PDFium 8154-tpdf.2 (2026-12-04).** `check_pdfium_age.py`, run in step 1 of the 26.12.0
release, was red: `chromium/8154` had gained *[M159] Check FT_Outline point and contour limits
in CFX_Face::RenderGlyph()* (`0e1e2a6f`) after the pin. No `Audit` run had seen it yet, so the
candidate was started by hand: [run 47291723036](https://github.com/tstone-1/tpdf/actions/runs/47291723036)
at `307849da` built all four platforms, Linux ARM64 for the first time in the same run: 64
upstream text tests on macOS and both Linux architectures, 63 on Windows, no failures, and the
right-to-left observations equal to 8154-tpdf.1's on every platform. The binaries were compared
first. **The compiled code did not move.** Against `8154-tpdf.1`, every file of the macOS and
both Linux archives is byte-identical, `DEPENDENCIES.json` and `PROVENANCE.json` aside, and the
Windows DLL has the same `.text`, `.data` and `.pdata` sections and differs only in `.rdata` and
`.rsrc`. So the compatibility probes were not re-run, and the engine's sections of
`THIRD-PARTY-NOTICES.md` do not change. The prerelease's evidence archive is the run's four
artifacts without their archives, 76 files.

**PDFium 8154-tpdf.1 (2026-11-20).** `check_pdfium_age.py`, run in step 1 of the 26.11.10
release, was red: Chrome stable 159 had moved to `chromium/8154`. No `Audit` run had seen it
yet, so the candidate was started by hand, and it took three builds. The first
([run 44622335502](https://github.com/tstone-1/tpdf/actions/runs/44622335502)) built the
engine on all three platforms and stopped at *Unexpected upstream text test count*: upstream
added `ArabicActualTextOrdering`, so 64 tests ran on macOS and Linux and 63 on Windows, all
passing, against pins of 63 and 62. The build pin moved to 8154 with the counts (`7173f95c`).
The second (run 44625551234) passed the count and the observation and stopped in the licence
inventory at *Unknown library brotli*: 8154 compiles Brotli in, and the supplier's collector at
builder `0eb94b2` does not know it. Its `LICENSE` at the DEPS revision (`803ac716`) is MIT, and
`build_pdfium.py` copies it as it does libyuv's (`37f26e46`). The builder pin did not move.
[Run 44631377520](https://github.com/tstone-1/tpdf/actions/runs/44631377520) at `3ed43655`
built all three platforms: 64 upstream text tests on macOS and Linux, 63 on Windows, 9 of 11
ordering cases with the two mixed-direction limitations unchanged. **The code moved**, a new
branch, so the probes were run. `THIRD-PARTY-NOTICES.md` gains the Brotli section and nothing
else. Probes on Windows 11: `remove-probe c`; multilingual search 68/68 and encoding search
23/23 with `--lib vendor/pdfium/bin`; `progressive-probe` identical on vector-heavy and the
form; `backend-probe` 42/44 on `vector-heavy.pdf` with two skipped and 41/44 on
`text-heavy.pdf` with three skipped; `worker-probe` 48/48; `win-sandbox-probe` identical up to
the job with low integrity and UI limits: the same counts as 8127. On the Mac mini, on the
published mac archive (digest checked): the engine scan found no V8, only the no-op JavaScript
stub, and no XFA; `worker-bench --mode authority` denied the file read, the temp write and both
socket binds under the worker profile and rendered pixel-identically; `window_checks.py` passed
18 of 18. The prerelease's evidence archive is the run's three artifacts without their
archives, 51 files.

Linux ARM64 was added to this pin on 2026-11-28. The local build used the inputs at
`b78d2d13`, including the same PDFium revision as the original three builds. It passed
64 upstream text tests and all 11 RTL expectations under QEMU. The dependency prerelease
provides the archive, its SHA-256 file and the [ARM64 build evidence](https://github.com/tstone-1/tpdf/releases/download/pdfium-8154-tpdf.1/pdfium-8154-tpdf.1-linux-arm64-evidence.zip).
The [package verification record](../VERIFICATION.md#linux-arm64-packages-2026-11-28) covers native Ubuntu.

**PDFium 8127-tpdf.3 (2026-11-15).** The push of `0c944fca` turned `Audit` red: `chromium/8127`
had gained *[M158] Add BlockingScope in AlertIfPossible()* (`65a1784f`) after the pin.
`pdfium-bump` opened issue #10 and started
[run 43722290992](https://github.com/tstone-1/tpdf/actions/runs/43722290992), which built all
three platforms: 63 upstream text tests on macOS and Linux, 62 on Windows, no failures. The
commit is in the JavaScript runtime, which this build does not compile, and the binaries were
compared first. **The compiled code did not move.** Against `8127-tpdf.2`, all 50 other files
of the macOS and Linux archives are byte-identical, `DEPENDENCIES.json` and `PROVENANCE.json`
aside, and the Windows DLL differs only in `.rdata` and `.rsrc`. So the compatibility probes
were not re-run, and `THIRD-PARTY-NOTICES.md` does not change. The prerelease's evidence
archive is the run's three artifacts without their archives, 51 files, as 8127-tpdf.2's was.

**PDFium 8127-tpdf.2 (2026-11-12).** The push of `ff6bb436` turned `Audit` red: `chromium/8127`
had gained two commits after the pin, *[M158] Use CJS_Runtime::BlockingScope to handle nested
blocking calls* (`7aa64b32`) and *[M158] Guard JSPLATFORM dialog call-outs with
in_active_ffi_callback_* (`b23fee3a`). `pdfium-bump` opened issue #9 and started
[run 43183468021](https://github.com/tstone-1/tpdf/actions/runs/43183468021), which built all
three platforms: 63 upstream text tests on macOS and Linux, 62 on Windows, no failures. Both
commits are in the JavaScript runtime, which this build does not compile, and the binaries were
compared first, as the 8078-tpdf.2 record advises. **The compiled code did not move.** Against
`8127-tpdf.1`, every file of the macOS and Linux archives is byte-identical except
`DEPENDENCIES.json` and `PROVENANCE.json`, and the Windows DLL has the same `.text`, `.data` and
`.pdata` sections and differs only in `.rdata` and `.rsrc`. So the compatibility probes were not
re-run, and `THIRD-PARTY-NOTICES.md` does not change. On Windows 11 all 35 gates passed on the
installed engine, among them 3,408 Rust unit tests and 3,426 frontend tests.

**PDFium 8127-tpdf.1 (2026-11-06).** `Audit` went red with Chrome stable 158 on
`chromium/8127`, and `pdfium-bump` opened issue #8 and started the candidate, which failed on all
three platforms in the same step: the supplier's `steps/08-licenses.sh` at `976ce1f` read
`third_party/lcms/include/lcms2.h`, and 8127 moved it, `libopenjpeg/openjpeg.c` and
`libtiff/t4.h` under `src/`. Gitiles answered both ways: at 8127 (`43d55e42`) only the new paths
exist, at 8103 (`a4d199fb`) only the old ones. The supplier fixed the script on 2026-10-26
(`71f3e60`, `4bdb7ac`); builder `0eb94b2` changes no patch this build applies, so the build pin
moved to 8127 and that builder together (`cac3808d`). That builder reports an unknown library as
a `::warning` annotation on stdout, so `complete_licenses` reads that form and refuses any other
warning-shaped line, and it copies Dragonbox and HarfBuzz itself. `check_pdfium_age.py` now also
holds the build pin against `TAG`, so `Audit` stayed red until this pin.
[Run 42193048302](https://github.com/tstone-1/tpdf/actions/runs/42193048302) at `cac3808d` built
all three platforms: 63 upstream text tests on macOS and Linux, 62 on Windows, 9 of 11 ordering
cases with the two mixed-direction limitations unchanged. The archives' licences gain Highway
(Apache-2.0 or BSD-3-Clause), which 8127 compiles in, and Dragonbox's notice is now its two files;
`THIRD-PARTY-NOTICES.md` was regenerated with exactly those sections changed. Probes on Windows 11:
`remove-probe c`; multilingual search 68/68 and encoding search 23/23 with `--lib
vendor/pdfium/bin`; `progressive-probe` identical on vector-heavy and the form; `backend-probe`
42/44 on `vector-heavy.pdf` with two skipped and 41/44 on `text-heavy.pdf` with three skipped;
`worker-probe` 48/48, the same counts as 8103. On the Mac mini the engine scan of the published
mac archive (digest checked) found no V8 and no XFA. All 34 gates passed on the installed
engine, among them 3,353 unit tests and 642 command-line checks with 3 skipped, the page copy's
clip checks included.

**PDFium 8103-tpdf.1 (2026-10-23).** `Audit` went red on the 26.10.25 release commit: Chrome
stable 157 had moved to `chromium/8103`, and `chromium/8078` had gained commits after the pin.
`pdfium-bump` started the build and opened issue #5, and the build failed on all three
platforms, for two reasons. On macOS, the builder's `patches/mac/build.patch` at `f2e9a1c` no
longer applied to `toolchain/apple/toolchain.gni`. Its next commit, `976ce1f`, changes only that
patch. Checked with `git apply --check` against the `chromium/src/build` revision that 8103's
DEPS names (`ebdaeefa`): `976ce1f` applies, `f2e9a1c` fails as on the runner, and
`clang_rt.patch` and `win/build.patch` apply too. On Linux and Windows, the engine passed its
text tests and the RTL observation, and then the licence inventory refused libyuv, which 8103
compiles in. Its `LICENSE` at the DEPS revision (`eb8eda9c`) is BSD-3-Clause, and
`build_pdfium.py` copies it as it does Dragonbox's and HarfBuzz's. With both changes,
[run 39936822326](https://github.com/tstone-1/tpdf/actions/runs/39936822326) at `8ab2d086`
built all three platforms: 63 upstream text tests on macOS and Linux, 62 on Windows, and the
two mixed-direction limitations unchanged. **The code moved.** Every library differs from
`8078-tpdf.2`, by about 1.1 to 1.8% in size, so the probes were run. On Windows 11: `remove-probe c`;
multilingual search 68/68 and encoding search 23/23, which need `--lib vendor/pdfium/bin`
when started from the repository root; `progressive-probe` identical on vector-heavy and the
form; `backend-probe` 42/44 on `vector-heavy.pdf` with two skipped and 41/44 on
`text-heavy.pdf` with three skipped; `worker-probe` 48/48. On macOS the engine scan found no
V8 and no XFA, and `remove-probe c` passed. The notices cross-check is byte-identical against
the macOS and Linux archives, and libyuv's notice is the new one. All 33 gates passed on the
installed engine. `window_checks.py` passed 16 of 16 on a second Mac through `run_on_mac.py` and
16 of 16 on Windows 11 on a `--no-bundle` checks build, and `scripts/run_on_windows.py --suite
all` passed 3,284 unit tests and 622 command-line checks, with 4 skipped.

**PDFium 8078-tpdf.2 (2026-10-18).** The weekly check found one commit on `chromium/8078`
after the pin, `2f22dfe` *[M156] Guard against re-entrant destruction of the CJS_Runtime*,
and `Audit` went red. The automatic path worked as written: `pdfium-bump` started
[run 39150711792](https://github.com/tstone-1/tpdf/actions/runs/39150711792) at `61a474a6`
and opened issue #4; all three platforms built and passed 63 upstream text tests (62 on
Windows). The fix is in the JavaScript runtime, which this build does not compile: `nm` on
the macOS library finds only `CJS_RuntimeStub`. **The compiled code did not move.** Against
`8078-tpdf.1`, the macOS and Linux libraries are byte-identical, and the Windows DLL has the
same `.text` section and differs in 12 bytes of `.rdata` and `.rsrc`. So the compatibility
probes were not re-run: a probe of identical code measures nothing new. The gates passed on
the installed engine. This is the first bump to settle the probe question by comparing
binaries, and it is worth doing first on the next one too: when the code sections differ,
run the full list below.

**PDFium 8078-tpdf.1 (2026-10-10).** The pin moved from `chromium/8066` to the head of
`chromium/8078` (`bdbf237`), the branch Chrome 156 ships. Nobody had looked since the pin
was set: Chrome stable had moved on, and the day before, upstream had merged *Correctly
initialize current cell in agg::outline_aa* into 8078, a fix in the rasterizer this build
compiles in. [Run 38073135904](https://github.com/tstone-1/tpdf/actions/runs/38073135904)
at `b18adac` built both platforms in 17 minutes and passed 63 upstream text tests on macOS
and 62 on Windows. The builder and depot_tools pins did not move. On the installed macOS
engine: all 31 gates; `remove-probe c`; both search corpora, multilingual 68/68 and
encoding 23/23; the engine scan with no V8 or XFA; `progressive-probe` identical on
vector-heavy and the form; `backend-probe` 42/44 on `vector-heavy.pdf` with two skipped
and 41/44 on `text-heavy.pdf` with three skipped; `worker-probe` 48/48. `window_checks.py`
passed 11 of 11 on a second Mac and 11 of 11 on Windows 11, and on Windows 11
`scripts/run_on_windows.py --suite all` passed 3,106 unit tests and 567 command-line
checks, each run printing the engine it installed. `scripts/run_on_mac.py` copied
`vendor/pdfium` from the other Mac's clone until this pin, which would have checked the
new tree against the old engine; it installs the pinned one now.

**PDFium 8066-tpdf.1, unpatched (2026-09-25).** PDFium fixed our RTL report,
[issue 561066233](https://issues.chromium.org/issues/561066233), by reverting the change
that caused it: [158290](https://pdfium-review.googlesource.com/c/pdfium/+/158290) on
`main`, backported to `chromium/8059`. It also added an `Arabic` regression test built
from our sample. So `scripts/pdfium_rtl.patch` went, and the build compiles one unpatched
engine where it compiled a control and a candidate. Before switching, bblanchon's
unpatched 8066 was measured against our patched 8044. It matched on the nine ordinary RTL
fixtures in text, indices, character boxes and pixels, and passed search on both corpora,
multilingual 68/68 and encoding 23/23. Upstream's `ActualTextRtl` expectations are
identical in 8044 and 8066 for every `/ActualText` case. The two known limitations are
wrong the other way round: the patched build kept the Latin word in place and reversed the
Hebrew words, and upstream keeps the Hebrew phrase and moves the Latin word to the far end.
`scripts/pdfium_verify.py` pins that exact output, so a change in either direction fails
the build. [Run 36098721810](https://github.com/tstone-1/tpdf/actions/runs/36098721810)
at `2b9f2f0` built both platforms and passed 63 upstream text tests on macOS and 62 on
Windows. On the installed macOS engine these all passed:

- all 26 gates;
- the probes above: `remove-probe c`, both search corpora, the engine scan with no V8
  or XFA, and `progressive-probe` on vector-heavy and the form;
- the form round trip, with PDFKit reading it back;
- the signature pixels, 32/32 by pypdfium2;
- the notices cross-check against the Windows archive, byte-identical.

`signature_pdfkit_check.swift` reads the first signature's red as `[0.918, 0.2, 0.137]`
and fails, identically on 8044. The PDFs are byte-identical under both engines, so it is
not the engine. The check read `PDFPage.thumbnail` bytes, which are in the main display's
colour space: sRGB red in the development Mac's P3 profile. It now reads sRGB and passes 48/48; see
the trap of that name. Both published sidecars of 8044 and 8066 end in
CRLF for Windows, so `shasum -c` fails elsewhere; the digests themselves are right, and
`build_pdfium.py` writes LF from now on. The Windows window phases and Windows probes were
not run on this engine; CI's `windows-2025` gates are the Windows evidence until they are.

**26.9.8 pre-tag verification (2026-09-16).** All 25 quality gates passed on
macOS (775.3 seconds; 1,559 Rust tests, three explicit ignores, and 1,687 frontend
tests). Windows passed all 25 gates across the full run and focused reruns after
fixture setup and cross-platform fixture-output corrections. The Windows
cross-compiler check passed. Selected mutations caught all 390 Rust, 228 frontend
and nine native cases; all 29 gate-runner mutations were caught. Four initial
Rust survivors led to three stronger regression fixtures and one combined
mutation for two guards enforcing the same bound.

Both platforms passed 314 text-heavy viewer checks (51 not applicable). The
vector-heavy checks passed 219 on macOS and 216 on Windows, with 146 and 149
not applicable respectively. Eight text-edit workflows passed on each platform,
followed by independent parser and PDFKit readback. Saved structures
were retained and no pixels outside the edited area changed. Normal-bundle
rendering with the development engine hidden, the visible missing-engine
control, macOS menu/save checks, Windows MSI extraction and NSIS upgrade from
the published 26.9.7 installer passed. The packaged workers mapped PDFium; the
coordinator did not. Original installations, registry exports and sessions were
restored. Windows printing passed all 10 real-spooler checks.

**26.9.7 release verification (2026-09-14).** The PDFium compatibility blocker
is closed by the verified `pdfium-8044-tpdf.1` dependency release. The final source
snapshot passed all 24 gates on macOS and Windows. The macOS run took 590.8 seconds
and passed 1,410 Rust tests, with three explicit ignores. Both platforms passed
the text-heavy and vector-heavy viewer checks and all 15 tagged-browser text-edit
checks, followed by independent saved-PDF readback and 17 corruption controls.
The selected Rust mutations passed (293 plus two preview cases), as did all 218
selected frontend mutations and the Windows cross-compiler check. All 93 native
mutations also passed; that full run was over-scoped and is not a release requirement.

Normal macOS bundle rendering, menu/save checks, Windows MSI extraction and NSIS
upgrade checks passed with the development engine hidden. Workers mapped the
packaged engine and the coordinator did not; hiding both engines produced the
expected visible refusal. The Mac refusal appears in the interface, not its
console log; the original smoke script's log assertion was corrected after
reviewing the owned-window capture. Original installations and sessions were
preserved. Windows printing passed 10/10. Its OCR sweep sampled 11,728 regions
across 133 PDFs: 7,556 were read back, with zero still-readable text, 3,337 verified
unreadable and 4,219 unverified. Unverified regions are not clean verdicts.
The [application release](https://github.com/tstone-1/tpdf/releases/tag/v26.9.7)
is published. Both [CI jobs](https://github.com/tstone-1/tpdf/actions/runs/34824420628)
and all five [release jobs](https://github.com/tstone-1/tpdf/actions/runs/34824435182)
passed. All eight downloaded assets matched their published SHA-256 digests;
all three updater signatures verified against the application's public key.
The signed macOS app and disk image passed notarization, stapling and Gatekeeper
checks. The packaged engine passed multilingual search (68/68, seven explicitly
not applicable). Anonymous Latest, manifest and asset downloads were verified.
The real macOS updater installed 26.9.7 from 26.9.6; every installed bundle file
and symlink matched the verified release payload. Relaunch, bundled-engine PDF
rendering and the explicit latest-version check passed, with the original session
restored byte for byte. The Windows live updater check remains pending.

The original failure was in the unmodified multilingual search baseline: PDFium
8044 reversed Arabic word order and lost the mixed Arabic/Latin phrase. Upstream
change [152910](https://pdfium-review.googlesource.com/c/pdfium/+/152910) disabled
automatic whole-line reversal to preserve mixed English/Hebrew `/ActualText`.
Our failing fixture has no `/ActualText`; PDFKit independently reads its authored
word order. The expected text was kept unchanged. The report and reproducer are
[PDFium issue 561066233](https://issues.chromium.org/issues/561066233).

*History: this paragraph and the two after it describe the 8044 engine. Since
`pdfium-8066-tpdf.1` (2026-09-25, above) the patch is gone and the build compiles one
unpatched engine.* `scripts/pdfium_rtl.patch`, against PDFium
`f91ca5a72358bb0b00b4da9481b21fe668157614` (8044), preserved `/ActualText` behavior
and restored ordinary predominantly RTL lines when their first and last strong
segments are RTL. The complete 11-fixture comparison restores seven regressions
with unchanged pixels and character geometry; two pre-existing Latin/Hebrew
limitations remain unchanged. This is compatibility evidence, not general bidi
correctness. Removing each ActualText/first-strong/last-strong guard was shown
to break its specific control in the source experiment.

The [verified hosted build](https://github.com/tstone-1/tpdf/actions/runs/34815333188)
used repository commit `e756da9ba83802f9a8d1b638f605a40623c2b419`. Both platforms
passed the full differential. Control and candidate each passed 62 upstream
text tests on macOS and 61 on Windows, where upstream disables
`TextSearchLatinExtended`. The downloaded macOS library also passed multilingual
search (68/68), encoding search (23/23), progressive vector/form rendering,
character alignment and tagged reading order. The Windows library imports only
KERNEL32, ADVAPI32, GDI32 and USER32; it requires no separate MSVC runtime DLL.

The [dependency release](https://github.com/tstone-1/tpdf/releases/tag/pdfium-8044-tpdf.1)
holds both engine archives, SHA-256 sidecars and the complete verification evidence.
It is a prerelease with Latest disabled, leaving the application updater on the
normal release channel. `scripts/fetch_pdfium.py` downloaded these archives while 8044
was the pin; it now names `pdfium-8066-tpdf.1`. Either way it verifies the hashes of what it
downloads, so do not replace a vendored library manually.
