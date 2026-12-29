# DETAIL.md — tpdf

Paragraphs moved verbatim out of `AGENTS.md` on 2026-09-24, when that file (58.9k characters)
and the global instruction files together were over the 140k session load budget. `AGENTS.md`
keeps a pointer where each block stood. Not auto-loaded; read the section before working in its
area. A reference elsewhere that says "`AGENTS.md` records ..." may mean a paragraph here.

## Licensing: what `cargo metadata` cannot see

Moved out of `AGENTS.md` on 2026-10-12. "This file" in the first sentence is `AGENTS.md`.

**The `cargo metadata` sweep this file has recommended since the beginning is real and
structurally incomplete, and the gap is the whole product.** It sees every cargo package, and it
is blind to the **C++ libraries compiled into libpdfium** — FreeType, ICU, libjpeg-turbo,
libpng, libtiff, Little CMS, OpenJPEG, zlib, Abseil, AGG, fast_float, simdutf, llvm-libc,
Dragonbox and HarfBuzz. Cargo enumerates the Rust dependency graph, leaving the engine's
C++ dependencies outside that inventory. A sweep complete over cargo and silent about everything else passes
exactly like one that covered everything, which is the consistency-versus-completeness trap
arriving in the licensing constraint the entire project rests on. The gate enumerates
`vendor/pdfium/licenses/` as a third population, so a new file appearing there is a finding.

Two GPL strings live in there and both are benign; they are allowlisted **by file and by
mechanism** in the script, never inferred, and an entry naming a file that has gone produces
a warning rather than silently excusing nothing. `icu.txt` covers ICU4C's autotools scripts
under the Autoconf exception; those build-time scripts are not compiled into libpdfium.
`llvm-libc.txt` is Apache-2.0 WITH LLVM-exception, whose GPLv2 clause *waives* Apache terms
rather than imposing GPL ones. All three of the gate's failure modes were proved by mutation
before it was trusted.

## Every PDF is hostile input: three platforms, printing, packaging

**On macOS and Windows since 2026-07-29, on Linux since 2026-10-14** (Landlock and seccomp,
which the child applies to itself; `sandbox_linux.rs`, `docs/THREAT-MODEL.md` §6a). macOS gets
its boundary from `sandbox_init` SBPL,
which the child applies to itself after `exec`; Windows has no counterpart, so the *parent*
builds one — a low-integrity token inside a job object, applied while the child is still
suspended. `Backend::default_here()` selects workers on both, and a platform with neither
still falls back to in-process and records `render::UNSANDBOXED_MARK` with a `[WARN]`, so an
uncontained run stays distinguishable from a contained one. A mark rather than a refusal is
deliberate: refusing would make a platform useless rather than uncontained.

**The Windows evidence is external, which is the part that matters.** A milestone we record
says what our code believes it did. `scripts/win_modules.py` reads the app process's loaded
module list from *outside* it, through Toolhelp, while a document is open, and asserts
`pdfium.dll` is absent — with the module count printed beside it, so a failed enumeration
cannot read as containment. `viewer_check.py` samples it throughout the run and takes the
union, since the parser is mapped only while a document is open.

**What Windows containment can actually be is now measured, not guessed** (2026-07-29,
`examples/win_sandbox_probe.rs`). Six rungs, each rendering the same tile from the same document
in a re-exec'd child and compared **pixel for pixel** against an in-process render, with an
uncontained child as the control over the harness itself:

| rung | renders | identical | denies |
|------|---------|-----------|--------|
| `bare` (control) | yes | yes | nothing |
| `job` object | yes | yes | runaway memory, extra processes, orphans |
| `lowil` (job + low integrity) | **yes** | **yes** | writing the user profile, opening the parent process |
| restricting SID (`S-1-5-12`) | **no** | — | everything, including the loader |

So the answer is **low integrity plus a job object**: PDFium renders byte-identically under
it — the font-substitution risk that the macOS work already caught did *not* materialise —
while losing the authority to write anything or reach into the app process. A restricting SID
is the stronger rung and is not reachable directly: the child dies at `STATUS_DLL_NOT_FOUND`
before `main`, because the loader's own reads are denied. Reaching it needs Chromium's
initial-token / lockdown-token handover, which is a real piece of work rather than a flag.

One honest limit on that: low integrity **does not stop reads**, so a contained worker could
still read any file the user can — which is why the document and the output are handed over
as inherited handles rather than paths, the Windows analogue of the macOS `dup2`.

**Windows no longer fails open.** `Backend::default_here()` selects workers there, proved by
the external module check above rather than by the absence of our own warning.

Worth knowing rather than inferring, because it is a real asymmetry with macOS: the Windows
bound is on **committed** memory, which the kernel charges at `VirtualAlloc` time, so a
decompression bomb is refused *before* a byte of it exists. macOS bounds *resident* memory, so
its balloon has to write to every page it takes. That is why `Worker::footprint` returning
`None` on Windows is not the gap it looks like — there is a kernel bound there instead of a
poll, and it is now the measured kind. (Nothing in production reads `footprint` on either
platform; only `pool-bench` does.)

**Printing works on all three platforms, and on macOS and Windows only the readback
corresponds.** Linux reads the job back with PDFium in a worker, which is not independent of
what drew the page, and hands the PDF to CUPS (`print_linux.rs`). macOS refuses to
open a panel for a job PDFKit cannot read; Windows refuses for one `Windows.Data.Pdf` cannot
read. Both are the platform's own PDF stack, so both are independent of the `lopdf` that wrote
the job and the PDFium that drew what the reader saw — which is the property the whole print
subsystem is built on, and the same standard `docs/PLAN.md` §6 sets for a redaction.

The half that does **not** correspond is the printing itself, and it is not a shortcut. macOS
hands PDF bytes to `NSPrintOperation` and the OS paginates and prints them as vectors. Windows
has no in-box "print this PDF" API at any layer — not Win32, not WinRT — so every Windows PDF
viewer, SumatraPDF included, rasterises each page onto a printer device context itself, and that
is what `print_win.rs` does: since 2026-10-20 PDFium draws each page in a sandboxed worker
started over the job, where `Windows.Data.Pdf` drew it in the app process before, at up to six
times the cost on a dense drawing (`docs/VERIFICATION.md`). Since the same day Windows and Linux
show tpdf's own preview of the job before the system dialog (`printpreviewdialog.ts`,
`commands::print::Previews`), because neither system dialog has one; the pictures are drawn by a
worker over the job's bytes, so they are of what is printed, not of the open document. On
Windows the preview is the dialog: it chooses the printer and its settings (`printers_win.rs`,
through the driver's own `DEVMODE`), lays the job out on that paper's printable area with a scale
and pages to a sheet (`print_layout.rs`), and `print_win::spool_laid_out` draws exactly that
layout, so the sheets on screen are the sheets that come out. Two
consequences to state rather than
discover: Windows output is **raster at 300 dpi** where macOS is vector, so text is not selectable
in a print-to-PDF result; and `Windows.Data.Pdf`, which `render_page` and the probe still use,
reports page sizes in **DIPs at 96 to the inch**, not PDF points, which is a trap with an entry
because getting it wrong renders every page 1.33x too large and still looks fine.

**Printing maps a PDF parser into the app process, on macOS and Windows** (on Linux it
does not: GTK copies the job's bytes to CUPS), which is the
honest complication in "the app process never maps the PDF parser". It is measured rather
than glossed: `print-probe` reads its own module table and finds none named pdfium, with
`Windows.Data.Pdf.dll` beside it as what it mapped instead. The boundary's real guarantee is
narrower than the sentence sounds — no *our* PDFium, and the parser that is there is patched
by Windows Update rather than pinned in `Cargo.lock`.

**A Windows distributable builds** (2026-07-30): an MSI and an NSIS installer, from
`npm run tauri build`. It did not, and the cause is worth knowing because it is a rule about
this repository's layout rather than a Tauri bug: **`src/bin/` must contain only declared bin
sources.** The bundler enumerates that directory and registers the first entry no `[[bin]]`
`path =` claims; a `.rs` file is always claimed, a *subdirectory* never is. So
`src/bin/backend_probe/`, which existed only to hold `imp.rs`, became a phantom binary named
`backend_probe`, colliding with the component id WiX derives from the real `backend-probe.exe`
and failing `light.exe`. The two bodies now live in `src/probes/` under their own names, reached by
`#[path]`, which leaves module parentage and every `super::` in them unchanged.

**And it no longer ships the spikes.** Until 2026-07-31 the installer carried all 17 probe and
benchmark executables — a sandbox prober and a hostile-document harness among them — because
they were `[[bin]]` targets of the bundled crate. They are `[[example]]` targets now: cargo builds
and links them exactly as before, the `bins` gate keeps covering them through `--examples`, and
the bundler does not see them, so the MSI payload is three files — listed in `BUILD.md`'s *Measured against the
shipped MSI* table, since a local build tree emits a fourth — and about half the size it was. The invocations moved with them: `--example <name>`,
and built artifacts sit in `target/release/examples/`. **One `[[bin]]` ships deliberately since 2026-09-27**:
`tpdf-cli`, the command-line tool (`src/bin/tpdf-cli.rs`), which the same bundler behaviour puts in
`Contents/MacOS` and beside `tpdf.exe` --- so the payload count above is one higher from 26.9.21,
and a released one without it is the defect. **That gate flag is load-bearing, and was
proved so rather than assumed** — without `--examples` the `bins` gate covers only the app, and
an undefined extern called from one example's `main` is what turns it red with `LNK2019`.

**Normal builds exclude the JavaScript test harness.** `src/lib/harness.ts` uses
compile-time guards around dynamic imports; `npm run build` removes them, while
`npm run build:checks` retains them for native UI checks. Use
`npm run tauri build -- --config src-tauri/tauri.checks.conf.json --bundles app`
on macOS, or replace `--bundles app` with `--no-bundle` on Windows, for a separate
application identifier with the checks enabled. This supersedes
the earlier decision to ship all harness code. The production modules are shared;
a check build is not byte-identical to the released artifact, so release smoke
tests must also exercise the normal bundle. `scripts/check_bundle_share.py` checks
all emitted JavaScript chunks and refuses any harness implementation in a normal
build; `--checks` instead requires every entry and bounds its size.

## Stack: dependencies beyond the table

Two crates carry the search.

`regex-automata` (MIT OR Apache-2.0), already shipped through `regex`, searches a bounded
interval while preserving page context for regex anchors. The matcher accepts non-overlapping
ranges in the original page's characters, including across page breaks. `caseless` (MIT) does
Unicode case folding, which is what makes `strasse` find `Straße`: `char::to_lowercase` is
defined for *displaying* text and leaves a sharp s alone, and folding is the operation defined
for caseless *matching*. It brings `unicode-normalization` (MIT OR Apache-2.0) with
`tinyvec`/`tinyvec_macros` (permissive) — the only genuinely new packages either of them adds.

Both checked with `cargo metadata` over the whole tree rather than from a README, which is the
standing rule for anything the licensing constraint above touches. The sweep looks for the
copyleft families by name across the whole tree; the only hits are MPL-2.0 (file-level, in
Servo's CSS crates via Tauri) and a triple-licensed `r-efi` whose `MIT OR Apache-2.0` arm
applies, so the licence the repository already grants is intact.

No package count is written here either, for the reason the trap count is not: one in prose
read **531** while the tree held 572, left behind by the updater plugin's 48 crates and again by
the certificate reader's 9. The authority is the command: `cargo metadata --format-version 1 |
python3 -c 'import json,sys; print(len(json.load(sys.stdin)["packages"]))'`.

**Three crates read certificates and one reads XMP, all added 2026-08-21.** `cms`, `x509-cert` and `der` bring nine packages, every one
`Apache-2.0 OR MIT` except `flagset` (`Apache-2.0`); `quick-xml` was already in the tree
through Tauri's `plist`. Since 26.12.7 the worker uses 0.43 while `plist` still uses 0.42.
Both matter to the threat model as much as to the licence, and
`docs/THREAT-MODEL.md` §T6.8 records what bounds them. Nothing reads a signature's `/Contents`
as it arrives: `src-tauri/src/ber.rs` — about 150 lines, no dependency at all — walks it
first and hands the parsers a definite-length value, because RFC 5652 requires DER and real
signers emit the indefinite form that `der` refuses outright.

**Six crates check signatures, added 2026-09-26, and none of them holds a key.** `rsa` 0.9
(PKCS#1 v1.5 and PSS), `p256` and `p384` 0.13 through `ecdsa` 0.16 (ECDSA over the two NIST
curves), `sha1` 0.10, and `sha2` 0.10 --- the package already in the tree through
`tauri-codegen`, declared as `sha2_10` because the direct `sha2` is 0.11. They are the
RustCrypto generation `cms`, `x509-cert`, `spki` and `der` already use, which is what lets the
signer's `SubjectPublicKeyInfo` reach them without a conversion. Twenty-nine packages between
them, every one `Apache-2.0 OR MIT` (`ff`, `group`, `num-bigint-dig` spell it with a slash),
bar `libm` and `spin` (MIT) and `zerocopy` (`BSD-2-Clause OR Apache-2.0 OR MIT`): swept with
`cargo metadata`, and the tree's only copyleft string is still `r-efi`'s. `rand` 0.8 comes in
through `rsa`, which uses it only to generate keys --- never called here.

What they read is the document's: the covered bytes, the signed attributes, the signature
value and the public key in the signer's certificate. **They run in the worker only**, from
`integrity.rs` through `docinfo::scan_from`, and `docs/THREAT-MODEL.md` §T6.8 records the
bounds --- the range validated before hashing, one gigabyte of hashing per document, RSA
moduli up to 8,192 bits. **`rsa` carries RUSTSEC-2023-0071**, the Marvin timing side channel
in private-key operations, with no fixed release. Verification is a public-key operation and
tpdf holds no private key, so `.cargo/audit.toml` accepts it with that reason, proved both
ways: `cargo audit --file src-tauri/Cargo.lock` exits 0 with the entry and 1 without. The
entry becomes wrong the day anything here signs with `rsa`; Phase 6 step 2 signs inside the
OS key store instead, which is part of why.

Since 2026-12-11 the checkers are `rsa` 0.10, `sha1` 0.11 and `sha2` 0.11, one generation
past `cms`'s, so the signer's key reaches `rsa` as the DER of its RSAPublicKey and a PSS
identifier's parameters as DER too (`integrity.rs`); `BUILD.md` step 1 has the held rest.
`rsa` 0.10 fixes RUSTSEC-2023-0071, and the entry stays for the 0.9 copy `cms`'s builder
keeps in the tree. 0.10 also sets a 1024-bit floor on a public key by default; `integrity.rs`
passes its own range, with no floor, as 0.9 had none.

**Signing, 2026-09-26: one feature, one direct crate, and ten packages in the lockfile.**
Phase 6 step 2 assembles the CMS in the **app process** with `cms`'s `builder` feature. That
feature was a decision taken before its cost was measured, and the cost is ten packages
(`cargo metadata`: 619 to 629), seven of them compiled: `sha3` and `keccak`, and an older
generation of the RustCrypto cipher stack the builder's `EnvelopedData` half needs --- `aes`
0.8, `cbc` 0.1, `cipher` 0.4, `inout` 0.1, `block-padding` 0.3 --- beside their newer versions
already here. `tls_codec`, `tls_codec_derive` and `zeroize_derive` are resolved and built for
no target. All ten `Apache-2.0 OR MIT`, swept by the `notices` gate, and both lockfiles carry
them. Writing the `SignedData` from `cms`'s own types would have cost none of them; the
builder's value is the attribute ordering and the version rule, which are twenty lines. It is
recorded here as the bill for a choice, not as a recommendation to undo it. `der` gains
`derive` (for the ESS `signingCertificateV2` structures, which no crate types) and `signature`
2.2 becomes a direct dependency for the builder's `Keypair` and `Signer` traits; both were
already in the tree. The OS calls go through crates already here: `security-framework` on
macOS, `windows-sys`'s `Win32_Security_Cryptography` feature on Windows. `core-foundation`
0.10 became a normal macOS dependency on 2026-09-27 for `trust.rs`, whose `SecTrustSetVerifyDate`
takes a `CFDate`; it was already a dev-dependency and beneath `security-framework`, so the main
lockfile did not move and the fuzz one gained one edge, no package.

**The only private keys are the tests'.** `rand_chacha` and `flagset` are dev-dependencies, and
on macOS `security-framework-sys` too --- all three already in the tree ---
for `sign_cms/testkeys.rs` and the keystore test. `rsa`, `p256` and `p384` sign there and
nowhere else; `sign_cms::tests::no_private_key_type_is_named_outside_the_tests` is the control
`.cargo/audit.toml` now cites for the RUSTSEC-2023-0071 entry.

**`fax` (MIT, pdf-rs project) was added 2026-09-18 and brings exactly one package** — its
derive crate is behind a feature that is not enabled. It decodes the CCITT Group 4 stencil
masks of scanned pages inside the worker, as one more parser of attacker-chosen bytes;
every mode it reads consumes input bits, so its work is bounded by the encoded length,
which `images/stencil.rs` caps like any encoded stream. Both lockfiles carry it: the fuzz
package resolves the application by path.

**`rxing` (Apache-2.0, a port of ZXing) was added 2026-11-17 to read 2D codes on redacted
pages** (`codes.rs`). Six linked packages come with it (`rxing`, `codepage-437`, `num` and
three `num-*` crates) and three more that only run in `codepage-437`'s build script (`csv`,
`csv-core`, `ryu`); default features are off, so there is no `image` crate, no `rayon` and no
encoder in the shipped binary. The tests turn `encoders` on to draw the codes they read. It
reads pixels PDFium drew from attacker-chosen bytes, so it runs in the document worker,
under the call deadline: a page that makes the decoder slow kills the worker, and the
redaction reads *not verified* with that reason, never *verified*. `zbar`, the other common
reader, is LGPL and was not considered.

**Three more crates arrived with the text editor, and two of them read attacker-chosen bytes.**
All three run in the document worker (`textedit.rs`'s header: "executed in the document
worker"), and none of them is reached before the stream holding its input has
been decoded under a stated bound.

- **`ttf-parser` (MIT OR Apache-2.0), added 2026-09-13** in `f1d5e5f`, reads the embedded
  TrueType (`/FontFile2`) and CFF (`/FontFile3`) programs of a document's fonts. The program is
  decoded with `filters::decode` under `MAX_CONTENT`, 1 MiB (`textedit/fonts.rs:1096`,
  `textedit/fonts/cff.rs:208`), from an encoded stream capped at twice that. Before a face is
  accepted, `rights_face` refuses font collections and every sfnt flavour but `00 01 00 00`
  (and Apple's `true` for a MacRoman or custom encoding), and refuses any face carrying `fvar`,
  `COLR`, `CBDT`, `sbix` or `SVG `. The `glyph-names` feature is enabled for CFF, whose
  glyphs are addressed by name (`textedit/fonts/cff.rs`). **RustSec declared it unmaintained
  on 2026-06-28** (RUSTSEC-2026-0192; the author's statement is harfbuzz/ttf-parser#217), with
  no patched version and `skrifa` named as the replacement. It is accepted, not ignored:
  `.cargo/audit.toml` lists it with that reason, so a *vulnerability* reported against it
  would still be a new advisory and a red `audit.yml` run. Moving to `skrifa` is the remedy
  if one is.
- **`zune-jpeg` and `zune-core` (MIT OR Apache-2.0 OR Zlib), added 2026-09-15** in `e2cbaca`,
  and already in the tree through the image stack. They decode the DCT images a text edit
  preserves, only to prove the JPEG is whole; no decoded pixel reaches the saved file
  (`textedit/images/jpeg.rs`). The bounds, in the order they apply: the page's shared
  `MAX_IMAGES` budget of 32 MiB of samples is charged before the decoder is reached
  (`textedit/images.rs`); `jpeg::framing` walks the marker structure itself and refuses input
  over 2 MiB or more than 64 scans; the decoder runs in strict mode with its maximum width and
  height set to the image dictionary's, so a header claiming a larger image is refused before
  any buffer is allocated; and the output buffer must be exactly `width × height × components`.
- **`subsetter` (MIT OR Apache-2.0), added 2026-09-17** in `5dabd27`, reads no document bytes.
  It subsets the bundled Noto fallback programs (`textedit/fonts/fallback_subset.rs`) and,
  since 2026-09-30, an installed copy of a document's font (`textedit/fonts/installed.rs`),
  which is a file on the reader's computer the app process read, never document bytes; its
  output is parsed back with `ttf-parser` and held to `MAX_CONTENT` like any other program.

Two more arrived with installed-font matching on 2026-09-30, **neither a new package**:
`base64` (MIT OR Apache-2.0; 0.22 then, 0.23 since updater 2.14.1), already in the runtime
tree through the updater and `wry`, carries an installed font's bytes across the worker boundary as one string rather
than a JSON array of numbers; `objc2-core-text` 0.3 (Zlib OR Apache-2.0 OR MIT), already
compiled beneath `objc2-app-kit`, finds that font by PostScript name in the app process on
macOS. Windows uses a feature of the `windows` crate already linked (`Win32_Graphics_DirectWrite`).

What checks these crates against the advisory databases is `.github/workflows/audit.yml`, on
every push, every pull request and weekly, since 2026-09-26. Before that nothing did, which is
how the `ttf-parser` notice sat unread for three months.

Four plugins are linked. `tauri-plugin-dialog` (Apache-2.0 OR MIT) for the file-open and
file-save dialogs, which pulls `tauri-plugin-fs` (Apache-2.0 OR MIT) and `rfd` (MIT) — the
capability list in `src-tauri/capabilities/default.json` names `dialog:allow-open` and, since
2026-08-16, `dialog:allow-save`; that second one opens a panel and writes nothing, and what
actually writes is `save_copy` and, since 2026-08-19, `save_document`, whose authority `docs/THREAT-MODEL.md` §T6.1 states; on Windows and, since 2026-10-14, Linux,
`tauri-plugin-single-instance` (Apache-2.0 OR MIT), which is what gives those platforms the
document handover macOS gets from `RunEvent::Opened` (on Linux over the session D-Bus, through
`zbus`, MIT, which adds 30 crates to the Linux binary); and `tauri-plugin-updater` (MIT OR
Apache-2.0), which is the largest single addition the tree has taken — **48 crates,
325 to 373**, because it brings a TLS stack (`rustls`) and archive extraction (`zip`, `tar`).
And, since 2026-09-21, `tauri-plugin-process` (Apache-2.0 OR MIT), which is the opposite
extreme — **one crate**, two commands over `AppHandle`, and no transitive of its own. It is
there because finishing an update on macOS needs a relaunch: the updater replaces the `.app`
on disk and leaves the process running the old code, so without it the reader has to quit and
reopen by hand. The capability list names `process:allow-restart` alone rather than
`process:default`, which would also hand the webview `exit`. And, since 2026-09-28, `reqwest`
and `rustls` declared directly for the timestamp client (`tsa.rs`): **zero packages**, 617
before and after, because both are the updater's own with the features it already resolves.
And, the same day, `x509-ocsp` (Apache-2.0 OR MIT) for reading the OCSP responses a document
carries (`revocation.rs`, worker only): **one package, itself**, 617 to 618, on the
`der`/`x509-cert`/`spki` generation already here. All permissive, swept as below.

**That plugin was the only network authority in the application until 2026-09-28, and it changed
a property that had held until 26.8.2: tpdf made no request at all.** The second is the timestamp
client, reached only when the reader asks for a timestamp on one signing, from the app process or
the command-line tool's and never a worker --- `docs/THREAT-MODEL.md` §T10; since increment C2
(2026-09-28) the same client also asks the certificate authorities for revocation data when the
reader asks for long-term validation data with that timestamp, with no package added. It is spent narrowly — one check per
launch, issued after every spike and check entry point has returned, so every harness here still
runs offline; nothing downloads or installs without a click; and the payload's signature is
verified against a compiled-in public key before anything is unpacked, which is what keeps those
two new archive parsers from ever seeing attacker-chosen bytes. `docs/THREAT-MODEL.md` §T9 is the
worked-out version, residual risks included. Every dependency added has to be checked against the
licensing constraint above rather than assumed, because one copyleft crate anywhere in the tree
removes the option of making this repository public. The check is `cargo metadata` over the whole
tree, not a glance at the crate's own README.

**Linux-only crates, added 2026-10-14.** `landlock` (MIT OR Apache-2.0) and `seccompiler`
(Apache-2.0 OR BSD-3-Clause) are the worker sandbox (`sandbox_linux.rs`), both new packages.
`rustls-webpki`, `rustls-native-certs` and `rustls-pki-types` check a signer's certificate
against the system's CA bundle (`trust.rs`). `libloading` (ISC) opens Tesseract in the OCR
worker; it was already in the tree through `pdfium-render`. Tesseract itself (Apache-2.0) is not
a crate and not shipped: tpdf opens the system's `libtesseract.so.5` (or `libtesseract.so.5.x`, the name a CMake build such as Fedora's uses; `ocr_tesseract::LIBRARIES`) at run time and ships only
the English and German language data (`scripts/fetch_tessdata.py`). `cryptoki`
(Apache-2.0) talks to smart cards (`pkcs11.rs`) and brings `cryptoki-sys`, `secrecy` and a
second `libloading`; `pkcs12` and `pkcs5` read certificate files (`pkcs12.rs`) and bring
`pbkdf2`, `scrypt`, `salsa20`, `des` and `rc2`, all Apache-2.0 OR MIT. The notices generator asks
`cargo metadata` about `x86_64-unknown-linux-gnu` since the same day; before that the Linux-only
crates were in neither the notices nor its licence scan.

**The raw PDFium bindings.** `pdfium-render` 0.9.4 hides its bindings accessor. `progressive::bind` and
`bind_library` retain both a safe wrapper and a second public raw binding table
for the same library; only the safe wrapper initializes PDFium. Raw-interface
callers must use this bridge, before applying containment. The tables live for
the process lifetime; this does not make PDFium calls safe to run concurrently.

## Versioning: the CHANGELOG heading

**That heading form is measured safe here, and it is not safe everywhere** — checked
2026-08-16, because the cross-repo notes flag tpdf as a repo where it had been assumed and never
verified. It is dangerous wherever the release tooling selects a CHANGELOG section by matching
the version heading: a prefix match accepts `## [1.1.2] - Unreleased` exactly as it accepts a
dated one, so a forgotten rename publishes a release whose notes say *Unreleased* with nothing
going red. `xlsxturbo` is such a repo and uses a bare `## [Unreleased]` for that reason.
`release.yml` here reads **nothing** from `CHANGELOG.md` — its `releaseBody` is a literal block
in the workflow — so no tag can pick up a heading of any shape. The cost is the opposite
failure and it is real: that body cannot go stale by tooling, only by nobody reading it, and it
shipped a **"Nothing here edits a document"** paragraph that a later release made false. Re-read
it on every release.

## Versioning: how often to release

**Until the Windows installers are code-signed, a release waits for a user-visible
improvement, and there is at most about one a week** (decided 2026-10-07). Microsoft's
SmartScreen keeps a reputation per file for an unsigned program, so every release starts at
zero and needs "several weeks and hundreds of clean installs" to lose the warning; 49 releases
between 2026-08-12 and 2026-10-06 meant no installer lived long enough to earn any. Work
collects under the `Unreleased` heading in the meantime. A fix for lost data or a security
defect still ships at once. The rule ends when the installers carry a signature, because
reputation then belongs to the publisher and not to the file. **It ended with 26.10.11,
on 2026-10-07**, the first release whose installer is signed. Nothing measures how many
installs the warning costs; the rule rests on Microsoft's description of the mechanism.
Evidence: [`DEMAND.md`](DEMAND.md), *Second pass*.

**There is no rule about how often to release.** The maintainer decides when a release is
cut. A weekly limit for routine work was written here on 2026-10-11, after three releases
on 2026-10-10, and removed the same day: when to release is his decision and not the
calendar's.

## Quality gates: the list, the Windows check, and each gate

Currently, in the order `--list` prints them: a toolchain-pin check, a PDFium pin check, a trap-index check, a
future-date check, a
workflow-parity check, a workflow-fixture check, a mutation-anchor check, a mutation-compiles check, a mutation-suite check, a
corpus-classification check, Ruff and Pyright over the Python files, `cargo fmt --check`,
`cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`,
a locked build of all fuzz targets, `cargo build --locked --bins --examples`, a webview-sink check, a viewer-wiring check, a
doc-comment check, a command-classification check, a file-writer check, `npm run check`,
`npm run lint`, `npm run format:check`, `npm run deadcode`, `npm run test`, both frontend build profiles (leaving normal assets), a bundle-share check, and a third-party-notices check. Three of them are
ordered rather than merely present: `toolchain` runs **first**, because every result after it
is a statement about whichever compiler actually ran, and `notices` runs **last**, because it
reads the build's own sourcemaps to see which npm packages shipped — with `bundleshare`
between `build` and it, reading the same sourcemaps for a different question.

**Every one of them can be green on a Mac while the Windows tree does not compile**, and that is not
a hypothetical: it was true for sixteen commits until a rehearsal tag for `26.8.3` turned both
runner legs red on `examples/print_probe.rs`. A Mac compiler never parses a `#[cfg(windows)]`
line, so `print_win.rs`, the two Windows probes and the Windows halves of `worker*.rs` sit
outside everything the list covers. `scripts/check_windows.py` closes it —
`cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings`, which does not link
and so needs headers rather than a linker. **It costs 1 s warm and over ten minutes cold**, measured
2026-09-02 on the same tree an hour apart; this said "about 8 s" flat, which is the warm figure
for the `check` alone and describes neither run anyone actually makes. The whole cost is
building every dependency for a second target, so the number you get is decided by whether
`target/x86_64-pc-windows-msvc/` already exists — and a fresh checkout, which is the case the
next sentence is about, always pays the cold one. Budget for it rather than being surprised by
it: a ten-minute timeout on what a document calls an eight-second check reads as a hang. **Deliberately not a gate**: it needs a 629 MB SDK splat a fresh
checkout does not have, and CI runs a real `windows-2025` runner, which is better evidence. Run
it before pushing anything that touches a Windows-only file, and before a tag; `BUILD.md` step
5 has the one-time setup and the reason the missing PDFium DLL reads as a broken checkout.
Its honest limit is that a type-check is not a test — a wrong *value* passes it.

**Each gate exists because something specific went wrong, and one line each is the index
rather than the account.** `docs/RATIONALE.md` has the full version of every one:

- `toolchain` — `RUSTUP_TOOLCHAIN` silently overrides `rust-toolchain.toml`, which is what a
  CI action installing its own toolchain may set. It also holds `rust-version` in
  `src-tauri/Cargo.toml` to what the locked dependencies declare.
- `checkout` — `scripts/sync_checkout.py --check`: the installed packages, PDFium and the
  generated fixtures match the commit. On 2026-12-09 a fast-forward of 15 commits left all
  three behind and failed five gates whose messages described code defects.
- `pdfium` — the pin was checked against a digest the installer wrote, and the only fact it
  had about the tree was that *something* named `*pdfium*` existed.
- `subsystems` — the section titles of `docs/SUBSYSTEMS.md` against their index in `AGENTS.md`,
  as sets both ways and in order. Six sections had been added to the file without a line in
  the index, which nothing reported.
- `environment`: the table of `TPDF_*` variables in `docs/build/running.md` against the code,
  both ways: every name in `src-tauri/src`, `src` and `src-tauri/shellext/src` has a row, and
  every row names a tracked file that still contains it. Before it, most of the names were in
  no document.
- `traps` — `docs/TRAPS.md`'s table of contents against its own `### ` entries, diffed as
  sets both ways, because a tally can be right while the index is three entries short. Since
  2026-08-31 it also holds a bullet to its title, since 2026-09-06 the thirteen group names
  here to the `## ` groups there, and throughout this file to a size ceiling: the diff cannot
  see a bullet's tail, and 323 of them took the file past the limit at which it stops being
  loaded at all.
- `workflows` — `release.yml`'s `gates` job was copied from `ci.yml` and dropped a whole step,
  so the release gate was weaker than the gate it exists to satisfy. It also asserts what
  authority that job holds, which comparing steps was blind to.
- `fixturebytes` — deterministic signed-fixture conversion checks cover every final
  payload byte, reserved offsets and malformed padding, without generating random keys.
- `hosted` — every fixture `scripts/ci_fixtures.py` builds on a runner is present, before
  `test`. A test whose fixture is absent skips and passes, and on 2026-10-17 two fixtures added
  on 2026-09-28 had never been generated on the Windows development machine, so a mutation survived there
  that CI would have caught.
- `anchors` — every mutation's search string occurs exactly once in the file it names, the
  test it names exists, and that test can go red on this platform. A killed harness's leftover
  edit and a drifted anchor are both invisible in `git status`.
- `types` — and the other half, because an anchor that still matches is not a mutation that
  still works: the *replacement* has to still compile. Three that no longer did were found in
  one week, each by a harness run measured in tens of minutes. The only gate that writes to the
  working tree; 0.4 s cached, ~16 s after a Rust edit, 22 s for all 2,389 from an empty cache.
- `mutations` — every suite `vitest list --json` collects is either mutated or excluded with a
  reason, so a harness omission is caught in twelve seconds rather than after a control pass.
  It also fails on a suite in `TEST_FILES` that no row's `expect` names: a listed suite runs
  on every mutation and, with no row aimed at it, can never be the one that goes red.
- `corpora` — every `testdata/*.pdf` is a window corpus with a stated purpose or an exclusion
  with a stated reason; the list used to live in whatever shell loop somebody typed.
- `sinks` — `docs/THREAT-MODEL.md` T8: no markup-parsing sink anywhere in the frontend, plus
  five rules closing the routes by which document text becomes a navigation or a script. The
  backend half is enforced by the type (`Target::Refused`), and the two halves cannot see each
  other — that seam is residual risk 7.
- `wiring` — `Viewer`'s optional callbacks against `App.svelte`'s object literal, both ways.
  The box shipped inert with three layers of tests green, because nothing looks at the literal
  that joins them.
- `appstate` — refuses a new top-level `Map` or `Set` in `App.svelte`
  (`check_app_state.py`, since 2026-11-19). Its ledger of collections that predate it is
  empty: the five that did moved into `CoveredWords`, `CommentWords` and `RegionWords` the
  same week. A ledger entry `App.svelte` no longer has is a failure too.
- `diskrequests` — the line the `disk-change` window phase writes to ask for the open file
  to be changed, held equal between the page (`diskchangecheck.ts`) and the script that
  answers it (`tabs_check.py`).
- `pdfiumbuild` — the controls of the PDFium build's safeguards (`test_pdfium_build.py`) and of
  the download shared by `build_pdfium.py`, `fetch_pdfium.py` and `fetch_tessdata.py`
  (`fetch_file.py`). It compiles nothing and stays off the network. `pdfium.yml` runs the same
  file before a build.
- `docs` — a doc comment must be followed by code. Two `/** */` blocks in a row bind only the
  second, silently; the first scan found 31 orphans across twelve files. Since 2026-08-28 it
  also has a **Rust** arm, for the mirror failure: two `///` runs with no blank line between
  them are *one* comment, so nothing is lost and the whole thing documents the wrong item —
  three live instances, one of them introduced while fixing the other two.
- `wiring` also covers `ScrollerOptions` and `ThumbnailOptions` as of 2026-08-28, which with
  `ViewerOptions` is every optional `on*` callback the frontend declares; the script prints the count.
  `AppActions`' 51 members are deliberately **not** here: they are required, so `npm run check`
  refuses a missing one, and a gate over them would have no reachable subject.
- `classified` — every registered command is in the window harness's `probes` or its
  `undriven` table. That harness asserts it already; it needs a screen and is run by hand,
  so two commands shipped unclassified on 2026-08-29 and the check was red for a day with
  every gate green. This one reads the source text and buys the day, not the certainty.
- `writers` — every registered command that reaches one of the `save` module's terminal
  writers is named in `docs/THREAT-MODEL.md` §3's list, and the row's count agrees. That row is
  the one place answering *how many ways can the webview cause a write*, and it was wrong three
  times in two weeks, always under-claiming: it said six against a list of five when the answer
  was eight. The section's own rule — *the list is the claim and the number follows it* — had
  nobody applying it. Its control reads `save.rs` **and everything under `src/save/`**: it read
  the one file until 2026-09-01, when a split moved code out of it, and a control that keeps
  passing on a smaller file is the failure this gate exists to refuse.
- `dates` — no date in a tracked file may be later than today. Provenance here is written as
  dated measurements, and on 2026-08-28 there were **70** stamps reading a day or two ahead,
  every one written by a commit dated 2026-08-28. A stamp in the future does not merely
  mislead about one measurement; it makes every stamp written in the same sitting unreliable,
  and nothing else notices.
- `fuzz` — build every target in the separate fuzz package, whose lockfile and
  plan generator can drift independently of the application. `forms_scan` covers
  AcroForm traversal; rewrite inputs include form answers and signature rasters.
- `bundleshare` — require zero harness implementation across all normal-build
  chunks; `--checks` verifies the separate native-check build includes every entry.
- `lint` — ESLint (`eslint.config.js`): `@eslint/js` recommended, typescript-eslint
  `recommendedTypeChecked` with the project service, eslint-plugin-svelte recommended, zero
  warnings, and an unused disable comment is an error. It bans the global `confirm`, `alert` and
  `prompt`: in the Tauri webview they are async replacements that lib.dom types as synchronous,
  so `if (!confirm(...))` type-checks and never asks. Every rule switched off in the config, and
  every line disabled in the source, carries its reason beside it. Adopted on 2026-12-05 from
  175 findings: type assertions the compiler already knew, method signatures for what are
  arrow functions, intentionally unawaited calls, arrays printed in check messages, unkeyed
  `{#each}` blocks over fixed lists, and the localized refusal sentences `App.svelte` throws as
  strings, which stay strings because catch sites print `String(error)`.
- `format` — Prettier over `src/` (`npm run format:check`; `npm run format` writes): its defaults
  plus a print width of 100, with `prettier-plugin-svelte`. Nothing outside `src/` is formatted:
  the documents keep their hand layout, and gates read the workflows and several config files
  as text. Adopted on 2026-12-06 in a commit holding only the reformat, 329 files, which
  `.git-blame-ignore-revs` names; `git config blame.ignoreRevsFile .git-blame-ignore-revs` makes
  a clone's `git blame` skip it, and GitHub reads the file by itself. A trial on 2026-12-05 had
  broken 245 mutation anchors, so three things were changed first and have to stay true. The
  frontend and viewer tables find an anchor with white space ignored
  (`scripts/mutation_anchor.py`); an anchor still must not hold what Prettier adds or removes
  when a line is rewrapped: a comma before a closing bracket, redundant parentheses, or
  parentheses round one arrow parameter. `src/lib/sourcetext.ts` compares with white space
  ignored, and a test that reads `App.svelte` as text stops short of those tokens. An ESLint
  directive must not depend on which line the formatter puts its target on. Measured before
  and after the reformat: the whole frontend table gave the same verdict line for every row.
- `ruff` — Ruff over every Python file (`scripts/run_ruff.py`; `--write` formats and applies
  the safe fixes): its default rules and its formatter, for Python 3.11 at a width of 100
  (`ruff.toml`). The script runs the one version `scripts/fixture-tools.txt` pins, from the
  interpreter that runs the gates where that has it (a runner) and through `uv` otherwise, and
  fails where neither does: two versions of a formatter disagree about layout. Adopted on
  2026-12-07 from 794 findings, in a commit holding only the reformat, 153 files, which
  `.git-blame-ignore-revs` names. Two things are left out, and `ruff.toml` says why beside
  each. No Markdown file is read: Ruff formats the Python blocks of one, and it rewrote
  `README.md`, `docs/TRAPS.md` and `docs/VERIFICATION.md` in the trial. The mutation tables
  under `scripts/mutation_rows/` are linted and not formatted: one string to a line is their
  layout, and the formatter's took five of them past the 3,000-line ceiling of the `mutations`
  gate. `mutate_python.py` finds an anchor byte for byte, so a row whose target the formatter
  rewraps has to be re-aimed; the `anchors` gate names it. One frontend test reads a script as
  text: `src/lib/diskchangecheck.test.ts` takes the request pattern out of `tabs_check.py`, and
  it failed when a fix wrote `re.M` out as `re.MULTILINE`. A rule silenced on one line has
  `# noqa:` with its code and its reason.
- `pyright` — Pyright over the same files (`scripts/run_pyright.py`, `pyrightconfig.json`):
  standard mode at Python 3.11, run three times, as macOS, Windows and Linux. Pyright checks only
  the `sys.platform` branch of the platform it is told it runs on, so one run reads a third of
  a harness's platform code and three read all of it from any machine. A script for one
  platform is named in the runner's `ONLY` table and checked as that platform alone; a script
  for several tests `sys.platform`, the one form Pyright narrows on, where `os.name` is not.
  Each run points Pyright at a new, empty virtual environment, so no third-party package
  resolves anywhere: a runner has pyHanko installed and a developer's machine does not, and
  what Pyright found would differ between them. The packages whose unresolved import is
  expected are the runner's `THIRD_PARTY` table, and any other unresolved import is a finding.
  Both tables fail the gate on an entry that matches nothing. Pyright is the npm package
  `package-lock.json` pins. Adopted on 2026-12-07 from 185 findings. The floor is 3.11 for the
  scripts and 3.10 for the client under `api/python`, which declares that to those who install
  it; `ruff.toml` and `pyrightconfig.json` both say so, and `scripts/gates.py` refuses an older
  Python by name. `BUILD.md` gave 3.9 until that day, when the first gate had long needed 3.11
  for `tomllib`. The version Pyright is given is not a full check of a floor: set to 3.9 it
  reported `hashlib.file_digest` and a `X | Y` evaluated at run time, and it passed
  `import tomllib` and `zip(strict=True)` (3.10), measured with a file holding only those.
- `check` — `tsc`, then svelte-check through `scripts/svelte_check.js`, which also requires the
  `COMPLETED` line with 0 errors. Measured on 2026-12-22 with svelte-check 4.8.1: a throw during
  the check exits 1, but a check whose promise never settles exits 0 and prints nothing, and the
  gate runner reads only the exit code, so `.svelte` files would pass unchecked.
- `deadcode` — knip (`knip.json`): no file nothing imports, no export nobody else uses, no
  dependency nothing needs. What it cannot see is declared, and `knip.json` takes no comments,
  so the reasons are here. `scripts/text_edit_fonts.js` is an `entry`: `scripts/text_edit_fonts.py`
  reads it as text into a generated page, so nothing imports it. `site/download.d.ts` is in
  `ignore`: it types `site/download.js` for `src/lib/sitedownload.test.ts`, and knip resolves that
  import to the `.js`; `scripts/svelte_check_verdict.d.ts` is there for the same reason, with
  `src/lib/sveltecheck.test.ts`. knip does not follow `import * as signing` in `App.svelte`, so the exports
  read that way are tagged `@public` in `src/lib/signing.ts`; a new namespace import from a
  `.svelte` file needs the same tag, or knip reports its exports as unused. An export used only
  in its own file loses the `export` keyword.


**`save.rs` is a directory module since 2026-09-01**, and the reason to know that before
editing it is `scripts/mutate_rust.py`: dozens of mutation anchors name `src/save/marks.rs` rather than
`src/save.rs`, and both new files are submodules of `save` on purpose, so the harness's
`save::` filter still reaches their tests. The file went from 14,844 lines to 3,988 — 61% of it
was its own test module — with `save/tests.rs` and `save/marks.rs` beside it.
`docs/RATIONALE.md` *Splitting `save.rs`* has what was measured before anything moved; the rest
of the split by concern (the append path, the staging, the worker seam, the rewrite engine) is
not done and is a design question rather than a file operation.

## Quality gates: toolchain pin, flags, CI

The README is checked against the command registry by `src/lib/readme.test.ts` rather than by a
gate of its own, in both directions: a `<!-- not-built: id -->` bullet may name no registered
command, and every registered command is named in a `<!-- built: -->` marker or excluded in the
test's `UNLISTED` table with a reason. What it does not check is the prose beside the markers —
`BUILD.md`'s release checklist carries that half, and is a checklist rather than a check on
purpose.

**Reply shapes are checked too, since 2026-09-06**, by `src-tauri/src/replies.rs` — which
writes a committed sample of each reply under `src-tauri/testdata/replies/` — and
`src/lib/replyshapes.test.ts`, which holds the TypeScript mirrors against those bytes. What
it covers is the seventeen named `Ok` payloads, compared key set for key set at the top
level, so a field the mirror has lost and a field no mirror declares are both findings. What
it does not cover is the `Err` payloads, and the key sets of the shapes nested inside a
payload.

**The Rust toolchain is pinned in `rust-toolchain.toml`** as of 2026-08-02, and the pin is
enforced by `scripts/check_toolchain.py` rather than assumed. `RUSTUP_TOOLCHAIN` overrides
that file silently, which is exactly what a CI action installing its own toolchain may set,
so both workflows use `rustup show` instead of one — and the gate asserts the result. See
the trap of that name. Bumping the pin is a deliberate commit of its own; the cost of
pinning is that new lints and diagnostics wait for it, which is the point.

`--all-targets` covers test code, `-D warnings` makes lints
fatal, and `--locked` catches a `Cargo.lock` that was not committed after a `cargo update`;
dropping any of them silently weakens the gate.

**`--locked` has to be on the *first* resolving command, and until 2026-08-05 it was not.**
clippy carried `--all-targets` alone, and clippy is the earliest cargo command in the list
that resolves dependencies — so an edited `Cargo.toml` beside a stale committed
`Cargo.lock` had the lockfile rewritten to match by the gate directly above `cargo test
--locked`, and the lockfile gate then passed on a file that had just been corrected under
it. Both carry `--locked` now. The general shape, which is the same one the release-checklist
rule above is about: a gate is only as strong as the earliest command in the run that can
undo what it checks, whatever flags the later ones carry. `--bins` is there because **none of the
others links a binary** — clippy stops at metadata and `cargo test` links each `[[bin]]`
with `main` replaced by the harness's own, so a symbol reachable only from `main` is dropped
as dead code. That gap let a 7/7 sweep sit beside a failing `npm run tauri build`.

One honest note. The earlier plan listed `npm run lint` and `npm run test`, neither of
which existed; adding an ESLint config and a test runner with nothing to lint or test is
scaffolding, and the rule was that they land when there is something for them to check.
`npm run test` (vitest) landed on 2026-07-27, when command ranking gave it something —
front-end logic with an answer that can be wrong rather than merely ugly. `npm run lint`
still does not exist, for the same reason as before.

**There is CI for ordinary commits as of 2026-08-02, and a release workflow since 2026-07-31.**
The objection that delayed it was never cost — it was that a workflow restating the gate
commands in YAML would be *a second place for the gate list to live*, and neither workflow does
that: both invoke `scripts/gates.py`. What changed materially is that the repository went public,
and macOS runner minutes bill at 10x against a private allowance and are free here. The stated
reason and the operative reason were different: "one machine" was a description of the
circumstances, not an argument.

It runs on `pull_request` rather than `pull_request_target`, asks for `contents: read`, and
**references no secret** — see the fork threat model under Repository facts, and the header
comment in the file, which is the copy that has to stay right.

**CodeQL runs as GitHub's default setup with automatic language detection.** The first scan,
on 2026-12-20, ran a Swift job that failed with `[no-project-found]`: detection found the
`.swift` probe scripts under `scripts/` and `testdata/`, and they are loose files run with
`swift <file>`, with no Xcode project and no `Package.swift`. None of them ships. The other
languages scanned normally, Rust included. After that scan, `gh api
repos/tstone-1/tpdf/code-scanning/default-setup` reported `languages:
actions,c-cpp,javascript,javascript-typescript,python,rust,typescript` (updated 2026-12-20,
09:46 UTC), with no `swift`; before it the list was empty. So GitHub stored the languages that
analysed successfully, and the next scan should not run Swift. Observed on the next scan
(run 50610222844, `f2de9a6f`, 2026-12-20): its jobs were actions, c-cpp, javascript-typescript,
python and rust, with no Swift job. The status page still reported a configuration error after
it, and the only analysis with an error on record was that first scan's Swift one, which the
analysis list marks `deletable` (`gh api repos/tstone-1/tpdf/code-scanning/analyses`). Do not
set a language list by hand: the
default-setup API rejects `rust` in an explicit list (HTTP 422), so a list that drops Swift also
drops Rust.

## Quality gates: release workflow and Windows measurements

On Windows the gate runner defaults `CARGO_BUILD_JOBS` to 2, respecting an explicit
override. Concurrent example builds exhausted commit memory with OS error 1455
and allocation aborts; use the same bound for local Cargo verification outside
the runner. This limits compilation concurrency, not the Rust test threads.
On Linux the default is one job per 2 GiB of RAM on x86-64 and per 4 GiB on
ARM64, capped by the CPU count. A 7.5 GB x86-64 WSL VM linked twelve test
binaries at once and swapped for 15 minutes. On Ubuntu ARM64, five parallel
jobs exhausted the RAM of a 12 GiB guest and the kernel killed the test compiler.


An outer execution sandbox can prevent PDFium loading in tpdf's Windows worker.
On 2026-10-24, the same executable, engine and control PDF failed inside the
session sandbox with `STATUS_DLL_INIT_FAILED` / `LoadLibraryExW` error 1114,
but searched successfully in an approved run outside it. `win-sandbox-probe`
also changed from failing its `lowil` row to rendering identical pixels with
low integrity and the job limits intact. Before diagnosing an engine defect or
changing containment, compare the identical command outside the outer sandbox
through the execution tool's approval mechanism. This establishes an environment
dependency; it does not identify the particular DLL initializer or denied API.


`.github/workflows/release.yml` fires only on a CalVer tag and **invokes `scripts/gates.py`**
rather than re-listing commands in YAML. The one part with no precedent in the portfolio is
signing the bundled `libpdfium.dylib`: notarization requires every Mach-O in the bundle to carry
a Developer ID signature and the hardened runtime, so the dylib is signed in `vendor/` *before*
the bundler copies it. Its verification step is written to fail rather than warn — a skipped
notarization exits 0 and produces an app Gatekeeper rejects. The tag glob matches an `-rcN`
suffix so a rehearsal is possible, and a failed run publishes nothing, since `release` needs
`gates` and the release is created as a **draft**. Since 26.9.18 its `gates` job is skipped when
`ci.yml` has already passed both gate legs on the tagged SHA: the `proven` job asks the API, and
`draft` accepts a skipped `gates` only with that answer. Any other answer, an API error included,
runs the gates in full. It took four rehearsal tags to get there, each
failing one step later than the last; `docs/RATIONALE.md` has the sequence and `BUILD.md`'s
checklist has the habit as step 10.

> ⚠ **Every Windows measurement below was taken from a process the harness gave a stderr to,
> and on 2026-08-19 that turned out to hide a defect that made the installed application
> unable to open any document at all — by any route.** `viewer_check.py`, `open_check.py`
> and `session_check.py` all hand the app a stderr (`PIPE` or `capture_output`), because the transcript
> they read *is* the app's output; Python implements that with `STARTF_USESTDHANDLES`, so the
> app always had a valid stderr. A GUI-subsystem binary started by a person has none, and the
> worker spawn treated that as an error and refused. A terminal does not help — measured, by
> the reporter, against the first explanation recorded here, which said it would.
>
> So the results below are true of the binary **and** of an instrument that supplies a
> precondition no user supplies. No automated check here can reach that case, because any
> harness that captures output has by that act created a stdout and a stderr. Nothing has
> been re-measured from Explorer. The trap index has the entry.

**Windows runs the viewer, and is contained.** A Windows build opens documents and passes
`viewer_check.py`, and the invariant is the check-name **set** rather than any total: name sets
diffed pairwise are byte-identical across corpora and across both platforms, with every
ran/skipped split matching `BUILD.md`'s table, which is where those numbers belong. A count
written into prose goes stale the next time a check is added.

This section said the opposite until 2026-07-30 — "the platform is unsandboxed", "it fails
open" — while the constraints section above had the corrected version the whole time, so a
reader who happened to start here would have concluded that hostile input is parsed in the app
process. **A document with two accounts of the same fact is worse than one with none**, and the
failure mode is that whichever section a reader reaches first wins.

Two things a green sweep still does not say, both learned the same day. `scripts/gates.py`
reported 7/7 while `npm run tauri build` failed, because nothing in the list linked a
binary — there is a `bins` gate now, and it was proved to fail before being trusted. And a
`cargo build --release` binary is *not* a production build: the frontend is embedded by a
cargo **feature**, not by the profile. Both are in `docs/TRAPS.md`.

**The landing page, the cache rule, and the two scripts that need a screen** (2026-10-09).

- `site/` (`index.html`, `download.js`) is published to `https://tstone-1.github.io/tpdf/`
  by `pages.yml` on a push to `main` that touches `site/` or `docs/img/`. The job that
  checks the repository out holds `contents: read`; `pages: write` and `id-token: write`
  are on the job that runs no repository code. The page restates facts the README owns,
  and `src/lib/sitepage.test.ts` holds them to the README, which is the original.
  `src/lib/sitedownload.test.ts` holds the rule that picks the linked files out of a
  release's files, and the ids that join both pages to it.
- The fork threat model in `AGENTS.md` is about tokens. Its other half is what a job on
  `main` can hand to a job that holds a secret, and the one such thing is a cache: saving
  one needs no more than running in a job. `check_workflow_parity.py` refuses a job that
  names a secret or an environment and uses `Swatinem/rust-cache`, or uses `actions/cache`
  without comparing a recorded digest, and holds `SSIGN_REV` and `SSIGN_SHA256` equal in
  `release.yml` and `sign-rehearsal.yml`.
- `scripts/window_checks.py` runs the release subset against one checks build, and
  `scripts/installed_check.py` runs the Windows installer and uses what it installed. Both
  need a desktop and are release steps, not gates (`BUILD.md`, *Cutting a release*, steps 5
  and 8). Use `--list` for the release commands and `--list-separate` for the other
  phases and their inputs. The `diskrequests` gate checks the `opencheck.ts` dispatcher
  against the launcher choices and requires each phase in exactly one group. When adding
  a phase, give it a release row or record its separate probe in `SEPARATE`.

## Quality gates: render constants on Windows

**The render constants are measured on both platforms.** `tile-bench` and `pool-bench` run
on Windows, and `docs/PLAN.md` §4's four architectural consequences reproduce there: the ratios
that drove the architecture hold, and every absolute number is **1.5--1.8x worse** than macOS,
so a latency budget written against the macOS figures is optimistic here by about a third.
`BUILD.md` has both tables and the caveats.

## Known traps: why the index left this file

**The index moved out of this file on 2026-09-06, and the arithmetic is the whole reason.** It
had reached 639 bullets — about 51 KB of a file that is loaded whole before every task, spent
on the several hundred traps that are not the one in front of you. `AGENTS.md` was 112,084
characters against the 130,000-character ceiling the same gate enforces, and the corpus had
been growing about 130 entries a week for three weeks, which put the ceiling two to three weeks
away. Nothing else on the table bought more than a fortnight. The index costs thirteen lines
here now and grows by nothing when a trap is added, and it sits in the file it describes, so
adding an entry and listing it are one edit in one place rather than two files that drift. The
ceiling stays, because the other sections grow too; when it fires again the fix is the same one
it was this time — move a section out to a file this one points at, which is what
`docs/TRAPS.md` and `docs/RATIONALE.md` already are.

**Code comments and the other documents say "`AGENTS.md` records ..." in about a hundred
places, and those references are still good** — they were written when the entries lived
here, and they were left alone rather than rewritten, because a hundred-file mechanical diff
over prose carries more risk than the one hop it saves. Read them as naming a trap entry; the
paragraph is in `docs/TRAPS.md`, findable through the table of contents at the top of it.

## Repository facts: public without a history scrub

Moved out of `AGENTS.md` on 2026-10-12.

- Public since 2026-08-02, and it needed no history scrub: all 108 commits across every
  ref were authored and committed as `48162401+tstone-1@users.noreply.github.com`, there
  were no tags, no `refs/pull/*`, no forks and no workflow run logs to become visible.
  That is the cheap case, and it held only because the clone was made with a repo-local
  identity — a fresh clone on the Windows flat layout has no `includeIf` rule and would
  silently commit under a work address. Set `user.email` / `user.name` repo-locally there.

## Interface language: catalogs, the checks, and the German glossary

Added 2026-10-26. The window speaks American English, British English, German or Turkish; the CLI
and the JSON reports stay English. German comes in two forms of address since 2026-10-29: `de-DE` says
"du" and is what a German system gets, `de-DE-formal` says "Sie" and is chosen with **Language:
Deutsch (Sie)**.

- **"Sie" is an overlay on "du", as British is on American.** A catalog's `"de-DE-formal"` half
  lists only the entries that change, and `catalog()` fills the rest from `"de-DE"`; a `said/`
  area's `export const sie` does the same for Rust's sentences, read by `SIE` in `said/de.ts`.
  Ask `isGerman(locale)`, never `locale === "de-DE"`: a comparison with the one tag sends the
  "Sie" window to English (`said.ts` and `keywords.ts` did, until the overlay was added).
- **`formal.test.ts` is the gate.** It reads every catalog in `src/`, both components included,
  and every `said/` area with the TypeScript parser, and requires a "Sie" entry for each German
  entry that says "du": a pronoun, or an imperative on its `IMPERATIVES` list. A sentence that
  addresses the reader only with a verb not on that list escapes it; add the verb. "Gehe zu" is
  off the list on purpose, since German software uses it whatever the form of address.
- **Where a bare "Sie" could mean "she" or "it", name the thing instead**: "Die Auswahl gilt, bis
  Sie tpdf schließen", not "Sie gilt, bis Sie tpdf schließen".

- **Sentences Rust writes are translated in the window, not in Rust** (2026-10-28). Rust writes
  each one with `said!` (`said.rs`), which is `format!` and returns the same English `String`,
  so the CLI, the worker protocol and every Rust test are unchanged. `src/lib/said.ts` recognises
  the finished sentence by its template, takes the arguments back out, translates any sentence
  inside them, and renders the German from `src/lib/said/*.ts`. `say()` in `App.svelte` does this
  for every message; a Rust sentence put inside one of our own goes through `spoken` or
  `spokenError` where it is put in. A sentence matching no template stays English.
- **`said.test.ts` is the gate**: every `said!` template has German and every German entry a
  template, placeholders named and equal, each template recognised as itself and no other, and
  no template of placeholders and punctuation alone. Rendering a sample of every template and
  recognising it is what proves two templates are never confused; it found the first such case
  (`{width}x{height}` against a sample ending in `x`) on the day it was written.
- **It is display only.** What the window *does* after a refusal is decided from fields
  (`failure.rs`), never from these words.

- **Every string the window shows comes from a catalog.** `catalog()` in `src/lib/i18n.ts`, one
  `TEXT` per module beside the code that shows it. The `"de-DE"` half must have every key of the
  `"en-US"` half with the same parameters, and the type refuses one that does not, so a string
  added in English cannot ship untranslated. `"en-GB"` lists only respellings.
- **The `"en-US"` half is American.** Before 2026-10-26 the prose outside the old catalog was
  British on every system; a respelling therefore needs an `"en-GB"` entry, never a change to
  the American one.
- **Unit tests and the checks build run in American English**, whatever the machine is set to
  (`startupLocale`). The window checks find controls by their English words on purpose, so that
  a check cannot agree with the code by reading the same catalog; a German check run would need
  its own expectations.
- **Strings matched against text the worker writes stay English** (`plainly()` in `recovery.ts`,
  the rows `cliwording.test.ts` holds against Rust). Translating one of them breaks a match no
  type sees.
- **Text written into a PDF is document content, not interface**: stamp words, default field
  names, the "Digitally signed by" line, page-number and watermark defaults. All stay English
  until somebody decides otherwise for the document, not the window.
- **The choice is kept in `localStorage`** (`tpdf.ui-language`) and read at startup. WebView2
  writes it to disk a few seconds after the change; a process killed before that loses it, a
  window closed normally keeps it (measured 2026-10-26).

German glossary. The reader is addressed with "du" in `de-DE` and "Sie" in `de-DE-formal`. Buttons are infinitives or nouns, messages
whole sentences, no "Bitte", „…" quotation marks, "..." where English has it.

| English | German | English | German |
|---|---|---|---|
| document / page / tab | Dokument / Seite / Tab | sidebar | Seitenleiste |
| thumbnails | Seitenminiaturen | outline | Gliederung |
| favourite | Favorit | Commands / Menu | Befehle / Menü |
| save a copy / save as | Kopie speichern / Speichern unter | reload from disk | Neu laden |
| undo / redo / cancel | Rückgängig / Wiederholen / Abbrechen | match (search hit) | Treffer |
| match case / whole words | Groß-/Kleinschreibung beachten / Ganze Wörter | regular expression | Regulärer Ausdruck |
| fit width / fit page / actual size | Seitenbreite / Ganze Seite / Originalgröße | selection | Auswahl |
| highlight / underline / strike out | Hervorheben / Unterstreichen / Durchstreichen | squiggly underline | Wellenlinie |
| comment / text box (a mark) | Kommentar / Textkasten | mark (annotation) | Markierung |
| colour / line width | Farbe / Linienstärke | connected lines | Linienzug |
| erase marks | Markierungen radieren | stamp / picture | Stempel / Bild |
| form / text field / checkbox | Formular / Textfeld / Kontrollkästchen | dropdown / radio buttons | Auswahlliste / Optionsfelder |
| signature field / tab order | Signaturfeld / Tabulatorreihenfolge | sign / digital signature | Signieren / Signatur |
| signature picture | Unterschriftsbild | signer | Unterzeichner |
| certificate / root certificate | Zertifikat / Stammzertifikat | certificate authority | Zertifizierungsstelle |
| timestamp / timestamp authority | Zeitstempel / Zeitstempeldienst | long-term validation data | Langzeitvalidierungsdaten |
| revocation (data) | Widerruf(sdaten) | appearance | Erscheinungsbild |
| lock (a document) | sperren | intact / altered / broken | intakt / verändert / fehlerhaft |
| redact / redaction | Schwärzen / Schwärzung | image-only copy | Kopie nur aus Bildern |
| rotate / crop | Drehen / Zuschneiden | insert pages / blank page | Seiten einfügen / Leere Seite |
| extract / split / merge | Extrahieren / Aufteilen / Zusammenführen | password | Passwort |
| recognize text / text recognition | Text erkennen / Texterkennung | properties / attachment | Eigenschaften / Anhang |
| watermark / page numbers | Wasserzeichen / Seitenzahlen | compare / side by side | Vergleichen / Nebeneinander |

Keys on Windows and Linux: Strg, Umschalt, Alt, Entf, Eingabe, Leertaste, Rücktaste, Pos1, Ende,
Bild auf, Bild ab, Einfg. macOS keeps its symbols.

### Turkish

`tr-TR` is what a Turkish system gets, and **Language: Türkçe** chooses it. It follows the German
arrangement, with one form of address: every catalog has a `"tr-TR"` half the type requires, and
`src/lib/said/tr/*.ts` holds Rust's sentences. `said.test.ts` holds both to the same templates. The
native PIN and password prompt (`pin_prompt.rs`) has its own Turkish, and the menu bar's predefined
items and Window menu take their words from `platformWords` in `menubar.ts`.

- The reader is addressed with "siz". Menu and button names are plain imperatives ("Aç",
  "Kaydet"), in sentence case. No "Lütfen". Quotation marks are “…”, the apostrophe is ’.
- **No suffix is ever attached to a value.** Vowel harmony cannot be known for a file or font
  name, so a sentence is turned round instead: "Kaydedildi: {name}", "{page}. sayfa".
- No plural after a number: "3 sayfa". The percent sign leads (%90), the decimal is a comma and
  thousands take a point.
- Case changes use the Turkish locale (i/İ, ı/I). The command palette folds İ, I, ı and i together,
  and accented letters to plain ones (`foldForSearch`), in the Turkish window only.
- PDF operator names, font formats, dictionary keys and product names are not translated; neither
  is text written into a PDF, such as the stamp words.

| English | Turkish | English | Turkish |
|---|---|---|---|
| document / page / tab | belge / sayfa / sekme | sidebar | kenar çubuğu |
| thumbnails / outline | küçük resimler / içindekiler | favourite | sık kullanılan |
| Commands / Menu | Komutlar / Menü | reload from disk | diskten yeniden yükle |
| save as / save a copy | farklı kaydet / kopyasını kaydet | undo / redo / cancel | geri al / yinele / vazgeç |
| match / match case | eşleşme / büyük-küçük harf duyarlı | whole words / regular expression | tam sözcük / düzenli ifade |
| fit width / fit page | genişliğe sığdır / sayfayı sığdır | actual size | gerçek boyut |
| zoom in / zoom out | yakınlaştır / uzaklaştır | selection / region | seçim / alan |
| highlight / underline | vurgula / altını çiz | strike out / squiggly | üstünü çiz / dalgalı altını çiz |
| comment / reply | yorum / yanıt | text box / mark (annotation) | metin kutusu / işaret |
| edit text / existing text | metni düzenle / mevcut metin | arrange (menu) | yerleşim |
| color / line width | renk / çizgi kalınlığı | font / size | yazı tipi / boyut |
| box / ellipse / arrow | kutu / elips / ok | polygon / connected lines | çokgen / bağlı çizgiler |
| erase / stamp / picture / link | sil, silgi / damga / resim / bağlantı | form / text field / checkbox | form / metin alanı / onay kutusu |
| dropdown / radio button | açılır liste / seçenek düğmesi | tab order / signature field | sekme sırası / imza alanı |
| sign / digital signature | imzala / dijital imza | signature picture / signer | imza resmi / imzalayan |
| certificate / root certificate | sertifika / kök sertifika | certificate authority | sertifika kuruluşu |
| timestamp / timestamp authority | zaman damgası / zaman damgası sunucusu | long-term validation data | uzun süreli doğrulama verisi |
| revocation | iptal (bilgisi) | intact / altered / broken | sağlam / değiştirilmiş / bozuk |
| redact / redaction | karart / karartma | image-only copy | yalnız görüntüden oluşan kopya |
| rotate / crop / insert | döndür / kırp / ekle | extract / split / merge | ayıkla / böl / birleştir |
| recognize text | metni tanı | properties / attachment | özellikler / ek dosya |
| watermark / page numbers | filigran / sayfa numaraları | compare / side by side | karşılaştır / yan yana |
| password / protect / unlock | parola / parola koy / kilidini aç | update / restart | güncelleme / yeniden başlat |
| settings / language | ayarlar / dil | unsupported / invalid | desteklenmiyor / geçersiz |
| content stream / structure tree / tagged | içerik akışı / yapı ağacı / etiketli | worker (process) / token (signing device) | arka plan işlemi / USB imza aygıtı |

Keys on Windows and Linux keep the names printed on a Turkish keyboard: Ctrl, Alt, Shift, Delete,
Enter, Boşluk, Backspace, Home, End, Page Up, Page Down, Insert. macOS keeps its symbols.
