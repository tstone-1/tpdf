# Changelog

All notable changes to tpdf are recorded here.

Versioning is CalVer `YY.M.MICRO` — see [`BUILD.md`](BUILD.md).

The first release is `26.8.0`, tagged 2026-08-03 and **published 2026-08-12**. Everything
below it predates any shipped binary: Phase 0 was a feasibility investigation, and what it
produced is measurements and a verdict on each load-bearing assumption rather than a viewer.
Those entries are kept rather than collapsed, so that the first release has a history instead
of a single "initial release" line.

(This preamble said "Nothing has shipped yet" until 2026-08-05, two days after the tag and
the installers it built. A file whose header contradicts its own top entry is read header
first. It then said only "tagged 2026-08-03" until 2026-08-12 — true, and read by everyone
as *downloadable*, while the release sat as a draft that GitHub showed to nobody. Both dates
are given now because they are different facts, and only the second one means a reader can
have the binary.)

## [27.1.0] - Unreleased

### Security

- Updated `zbus`, which tpdf uses on Linux to pass PDFs to a running instance, to 5.19.3.
  It fixes a deadlock that could stop a D-Bus service from answering
  ([RUSTSEC-2026-0752](https://rustsec.org/advisories/RUSTSEC-2026-0752.html)).

### Fixed

- The page no longer turns blurry when scrolling stops between two screen pixels, as it could
  with a precise mouse wheel or a touchpad. Pages are now always drawn on whole pixels.

## [26.12.8] - 2026-12-31

### Security

- On Linux, tpdf uses D-Bus to pass PDFs to an already running instance.
  Updated `zbus` to 5.19.2 to fix two denial-of-service vulnerabilities in message handling
  ([RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html) and
  [RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740.html)).

### Added

- **Use this page's scale on all pages.** Once a measurement has set the scale of a page, this
  gives it to every other page that has no scale of its own, and says how many took it and
  how many kept theirs. A line there names the page its scale comes from, such as
  `82.4 cm (scale: p. 3)`, and follows when that scale is corrected. In the View menu, the
  Draw menu and the palette.

### Fixed

- The page is drawn again at the right resolution when the screen's scale factor changes,
  for example when the window moves to a monitor with another scale. It stayed soft until
  the document was opened again. Moving the window back and forth also moved the text
  by several lines even though the page number and zoom stayed the same. The same text
  now stays in the middle of the window.
- The check for text the pages do not show, `tpdf hidden` and its list in the window, keeps
  a passage whole at a comma or other small punctuation. Since 26.11.15 an address could be
  listed in two parts, and a single digit before the comma was left out: `4,250.00` under a
  black box was listed as `250.00`.
- Someone going through the window with a screen reader meets a message once. It was there
  a second time in a hidden region, so the report of a redaction was read twice.
- A screen reader names the switches of the find bar, for example *Match case*. It read
  their signs, such as `Aa` and `|ab|`.

### Changed

- `field-offset` 0.3.8 replaces 0.3.7, which was yanked. Only the Linux build uses it.
- Building tpdf needs Rust 1.97 or newer. `src-tauri/Cargo.toml` said 1.86, which the
  locked dependencies no longer accept. The `toolchain` gate now compares the two.
- The window check of find and replace covers *Replace all* within a selection, including
  the saved copy and the undo. The check of a printed crop and highlight runs on every
  checkout; it needed a document that only some machines have.

## [26.12.7] - 2026-12-26

The Turkish interface and the editing and PDF reader improvements below are based on contributions by
[mrtcai](https://github.com/mrtcai/tpdf).

### Added

- Replace one search result or all matches, including within a selection. One undo
  reverses the batch. The report counts skipped matches and explains why. The CLI
  accepts the same operation as `find_replace` in an edit plan.
- Edit a line as one when Word or macOS split words across compatible text runs.
- Choose *Double-click text to edit* to open the editor directly on a text run.
  Double-clicking selects a word by default.
- The window, menus and command palette are available in Turkish. Choose *Language: Türkçe*
  in the command palette or let the window follow the system language.
- Text boxes use the bundled Noto fonts for letters Helvetica lacks, including Greek,
  Cyrillic, Turkish, Chinese, Japanese and Korean.
- With `"font":"auto"`, a `tpdf edit` operation of type `replace_text` can set
  `"installed":true` to try the local copy of the document's font.

### Fixed

- Edit text in Word PDFs where a text box owns the text directly or a footer
  contains an empty artifact. The footer remains read-only ([#19](https://github.com/tstone-1/tpdf/issues/19)).
- A line with unusual spacing can stay read-only while other lines remain editable.
- Empty highlights from macOS Preview with out-of-range coordinates survive a save.
  Redaction removes recovered annotations on marked pages. Verification withholds
  a clean verdict when it needs a repaired copy to read the file.
- The text editor reads Word's lists of Unicode mappings and more of the letters in
  macOS PDFs, including accented letters in MacRoman and letters in symbolic subsets.
- Text edits embed only the glyphs used from each bundled Noto Sans style.
- Windows: the reading position, the open tabs and the settings kept with them are saved
  even while the session file is being read. tpdf gave up after about an eighth of a
  second, and that save was lost. A program that locks the file, as some virus scanners
  do, can still hold a save up. A session file that is missing for only a moment is no
  longer taken for an empty one when the next change is saved.

### Changed

- Updated frontend and Rust dependencies, including Svelte 5.63.0 and Tokio 1.55.0.

## [26.12.6] - 2026-12-23

### Security

- Windows: tpdf no longer takes Microsoft Edge WebView2 settings from the program that
  started it. A program that opens a PDF in tpdf passes on its environment, and its
  `WEBVIEW2_*` variables could open tpdf's window to any program on the computer through a
  remote debugging port, choose which WebView2 runtime runs it, or make tpdf keep its
  settings in that program's folder, where they were lost on the next start. Settings an
  administrator makes by Windows policy still apply.

### Changed

- Type checking runs on TypeScript 7.1.
- Routine dependency updates, Tauri 2.13.1 and rustls 0.23.49 among them.
- The type check of the interface fails when `svelte-check` stops without saying that it
  finished. Its exit code alone could report such a run as passed.
- The macOS update archive on the release page now carries the version in its name,
  `tpdf_26.12.6_aarch64.app.tar.gz` instead of `tpdf_aarch64.app.tar.gz`, and an installed
  tpdf downloads updates through GitHub's API address for the file. Both come from the newer
  release tooling; the update itself and its signature check are unchanged.
- The report after a redaction that is not verified is readable. An object under several
  marks is reported once instead of once per mark, objects left for the same reason share one
  sentence, and the reasons run across the window on a plain background, with the buttons
  below them. Before, they stood in a narrow red column that could cover the page.

## [26.12.5] - 2026-12-14

### Fixed

- Windows: when the window's web view (Microsoft Edge WebView2) ends under a running tpdf,
  tpdf says so in a message and closes. Before, the window stayed black and its close button
  did nothing, so only Task Manager could end it. A program that opened a PDF in tpdf could
  cause this by ending its own WebView2 processes, which tpdf had inherited along with that
  program's settings.
- A comment's note no longer opens on top of the text it belongs to when the mark spans
  the page's width. With no room beside the mark, the note now opens under it, or over it
  near the window's bottom edge. The note can also be dragged aside by its header, as the
  note of your own marks already could, and it follows the page from where you put it.

### Changed

- Several comment notes can be open at once: clicking another comment opens its note beside
  the ones already open instead of replacing them. A thin line runs from each note to its
  mark, so a note dragged aside still shows which text it belongs to. Edit, Reply and Delete
  act on the note you opened or clicked last; Escape closes that note, and a click on the
  page away from the comments closes them all.

## [26.12.4] - 2026-12-12

### Changed

- Dependency updates within their ranges: `serde` 1.0.230, `jiff` 1.1.1,
  `unicode-segmentation` 1.14, `combine` 4.6.10 and, on Windows, `schannel` 0.1.31; in the
  frontend `knip` 6.55.
- The checks that drive the window now cover every phase they declare, and the shell
  completions are tested in bash, zsh, fish and PowerShell themselves. The README names
  what the standalone `tpdf timestamp` command sends to the timestamp authority.

## [26.12.3] - 2026-12-11

### Changed

- PDFium 8195-tpdf.2, from `chromium/8195`, the branch Chrome 160 ships. It is built with the
  supplier's patch for that branch's `fpdf_deleters.h`, and its zlib is 1.4. It carries the
  branch's fix for a use-after-free in PDFium's interactive form filler, a path tpdf does not
  call.
- When the PDFium pin falls behind, the candidate build now uses the supplier's builder and the
  upstream test counts that fit the new branch, checked in seconds before the build starts.
  Three branch moves in a row had failed on the old branch's values.
- PDF writing uses `lopdf` 0.48 (from 0.46). A whole-number real in a saved file is now
  written as `72.0` instead of `72`; readers treat both alike. Other numbers keep the
  digits they had.
- Dependency updates. Signature checks use `rsa` 0.10 (from 0.9), whose arithmetic is
  constant-time, with `sha1` 0.11 (from 0.10). The Linux certificate-file reader uses `pkcs5`
  0.8, `des` and `rc2` 0.9, `cbc` 0.2 and `hmac` 0.13. On Windows the print, OCR and sandbox
  code uses `windows` and `windows-sys` 0.101 (from 0.62 and 0.61). Also `parking_lot` 0.13,
  `moxcms` 0.9, and within their ranges `crypto-bigint` 0.7.12, `pdfium-render` 0.9.7,
  `hyper` 1.13.1 and other crates; in the frontend Vite 8.4.2, `typescript-eslint` 8.75 and
  `knip` 6.53.

### Security

- `ecdsa` 0.17.1, a security release that fixes P-521 signing and verification; 0.17.0 was
  yanked with it. tpdf uses the crate for P-256 and P-384 only.
- The update check and timestamp requests use rustls's `aws-lc-rs` provider, which offers
  post-quantum key exchange (`X25519MLKEM768`). rustls 0.23.48 deprecated the `ring` provider
  used until now because it has none. On Linux the certificate trust check verifies with the
  same library.
- `lopdf` 0.48 bounds the field widths of a cross-reference stream before it sizes a buffer,
  so a crafted 358-byte file can no longer end the process that parses it (residual risk 21
  in the threat model). tpdf already parsed such files in a worker process; now the file
  opens and saves normally.

## [26.12.2] - 2026-12-09

### Changed

- A second press on the mark whose note is open puts the keyboard back in the note. What has
  been typed there stays, as before.

### Fixed

- Returning to a tab keeps how far the page was scrolled sideways. Zoomed in past the width
  of the window, the view used to come back at the page's left edge, at the right height. The
  sideways position is also remembered for the next launch.

### Security

- Updated `serde_json` to 1.0.157 to address RUSTSEC-2026-0649, RUSTSEC-2026-0650 and
  RUSTSEC-2026-0659: a deeply nested value could overflow the stack while parsing, and two
  error messages could carry bytes that are not UTF-8.

## [26.12.1] - 2026-12-06

### Added

- **`tpdf timestamp`** adds a document timestamp over the whole of a PDF that holds no signature
  and no timestamp yet, from the authority `--timestamp` names. No identity and no key are used.
  The authority's answer is checked as `sign --timestamp` checks it, an authority this computer
  does not trust for timestamps is refused, and the written copy is read back. `--long-term`
  goes on to what `tpdf long-term` adds, validation data and an archive timestamp (PAdES
  B-LTA), in the same run and with one file written. A document that already holds a signature
  or a timestamp is refused and pointed at `long-term`. Before this, the first timestamp on an
  unsigned PDF had to come from another tool.
- **`tpdf verify --strict --accept-timestamps`** passes a document with no signature when every
  document timestamp in it passes as a signature would (intact, trusted now or at an attested
  time, not shown revoked) and nothing after the first of them changes a page. What
  `timestamp --long-term` writes passes. Plain `--strict` still fails a document with only
  timestamps, since a timestamp names nobody, and a document with neither still fails with the
  flag. The Python client has `timestamp()` and `verify(..., accept_timestamps=True)`.

### Changed

- Routine dependency updates: in Rust `rustls` 0.23.47, `http` 1.6, `jiff` 1.1, `muda` 0.22.1
  and the WebKitGTK bindings 3.1; in the frontend Svelte 5.60 and Vite 8.4.1.

## [26.12.0] - 2026-12-04

### Fixed

- Updated the Rust dependency `pin-project-lite` to 0.2.19, which fixes a
  memory-safety bug in the withdrawn 0.2.18 release.

### Changed

- The PDF engine is PDFium 8154 at the head of its branch again. The one upstream commit
  since the last build adds a limit check to glyph drawing. It leaves the compiled engine
  unchanged: the macOS and Linux libraries are byte for byte the same.
- Tauri 2.13. On Linux it moves the window toolkit bindings to GTK 0.19 and GLib 0.22,
  which leaves the unmaintained `proc-macro-error` and the unsound GLib 0.18 iterator
  behind.
- Dependency updates within their ranges: `tauri-plugin-dialog` 2.9.0, `zip` 9.9.0,
  `sha2` 0.11.3, `svelte-check` 4.7.9 and other packages. The Rust toolchain is 1.100.1.

## [26.11.18] - 2026-11-29

- Windows has a separate offline installer for the Microsoft Store with the WebView2 runtime included.

- Linux AppImages for x86-64 and ARM64 support delta updates with AppImageUpdate.

## [26.11.17] - 2026-11-29

- Changing the zoom turns off *Scroll wheel turns pages*, so you can scroll within the current page or pair.
- Linux builds now include a native ARM64 Debian package and AppImage. The x86-64 AppImage runs on Ubuntu 22.04 and includes English and German text recognition without a separate Tesseract installation.
- Copied page links keep their destination across an in-place save. Signing a PDF with shared annotation and field lists adds the signature once.
- In-place saves verify the proposed revision before appending it and recheck the destination on Windows rename retries. Split files use one private copy of the source, and Save a Copy protects documents supplying inserted pages.
- Inserting a layered PDF reports the unsupported visibility settings immediately. Redaction reports account for inherited page resources and distinguish a shared reference from visible text.

- Saving immediately after a multi-page highlight or a Cut and Paste keeps the complete edit. A refused paste preserves Redo, and copied internal links follow their target when pages move.
- Existing-text controls display physical points on scaled pages. Editing text in a half-turned table respects its column boundaries.
- External file-open requests survive a window reload until each request has been handled.

- Page commands in continuous view act on the page shown in the header. Saving immediately after pasting several annotations keeps the whole group.
- Each split pane keeps its own form field tool and radio group. Full screen and presentation hide the editing toolbar and Find, and restore them on exit.
- A PDF opened from outside tpdf while its window reloads stays queued with its requested page and zoom.

- A form preview that cannot draw a pending field change keeps displaying the original page. Reloading the window releases documents that were still opening.
- Editing tagged table text respects column boundaries, including when the next cell is empty or spans several rows.
- Compression previews and 2D code checks use the page's physical size on PDFs with custom page units.

- After in-place redaction, tpdf checks that the reopened PDF matches the verified output. Undo removes all regions from one text selection or search action together.
- Pending page links keep their destination when pages move or are extracted. Saving explains when a link points outside the output.

- Opening a saved redacted copy keeps the original verification report with its source. Split views now agree on the selected redaction color and explain when another view has a draft that prevents saving.
- Reopening the text editor keeps the current draft. Text beside images with named palettes can be edited. Shift+Tab reaches the option picker in editable dropdowns.
- Timestamp trust checks the certificate's signing permission. A certificate with reversed validity dates is reported as unreadable.

- Wrapping text preserves footers, bounded figure labels and Fill & Sign marks, and checks every fragment of a clipped line for collisions. Editing respects PDF 2.0 paragraph alignment.
- A trailing comment inside an embedded form no longer prevents editing surrounding text. The editor detects an unclosed optional-content layer.
- Tab and Shift+Tab reach visible signature fields in page order. Hidden fields remain available for invisible signing.
- Imported signatures and pictures retain fine strokes when scaled by a fractional amount.

## [26.11.16] - 2026-11-28

- Switching tabs keeps unfinished drawings and navigation history. Keyboard navigation stays within its split pane, and closing other documents leaves the current document's form draft alone.
- On Linux, long-term signing recognizes a directly trusted signer and reports which signature lacks verification data before contacting a server.
- Signing checks the intended field is readable before writing. Invisible signatures preserve a field's print setting, and the chooser identifies certificates by their issuer.
- Text editing checks standard-font glyph overhangs, keeps visible trailing-space glyphs inside the text box, and preserves inserted nonbreaking spaces when using automatic font selection.

- Signature cards identify the signer only when the certificate matches. Signing respects certifications that omit the permission level, and Remember saves an appearance only after its preview succeeds.
- Properties distinguishes unreadable signature fields from empty ones, reports linearized PDFs and subsequent signing changes more accurately, and shows effective form-fill permissions. Long metadata alone no longer triggers a signature warning on save.
- Links follow moved text before saving. Screen readers pick up text edits and undo immediately and announce headings whose text is split across inline spans.
- Hidden-text highlights stay within the current page crop. Signing an existing field previews the appearance at the field's dimensions.

- Editing text preserves partial underlines and refuses to push a partly clipped word into the replacement. Rotating the view while drawing preserves the ink and corners already placed.
- Open comment editors follow undo and color changes while preserving drafts. Escape closes a mark opened from the keyboard. Saved fields hide color controls and locked signature fields are excluded from signing choices.
- The German palette accepts English layout, color and nib names. German hidden-text reports translate every inspection limit, and formal text-edit messages use the selected form of address.

- Reply drafts stay with their parent when pages move. Links between highlighted lines remain clickable, and a clipped reply shows its preview notice inside the thread.
- Signature verification enforces RSA-PSS certificate restrictions. Signing checks the RSA size limit and anchored placement before requesting a key. Attachments encoded as ASCIIHex accept all PDF whitespace.

- CLI signing checks that the PDF still matches the revision used to place the signature and protects the selected Linux key file. Form exports also protect JSON read from redirected standard input.
- Pasted text boxes keep their physical font size, short thick arrows keep both ends of the head, and underlines turn with their pages. Page labels check the painted glyphs against the visible page.
- On Windows, PowerPoint copies preserve labels inside stroked table borders and the width of condensed text. Nested artwork stays in one bitmap when the slide is ungrouped.

- Extract and Split omit new answers when all widgets for a field were removed or left on other pages. CLI signing protects the selected signature image even with `--force`.
- Text edits keep gradient underlines fixed and account for mitered corners on stroked letters. Invisible and stroke-only text remains editable when its unused fill is a gradient.
- Fine arrowheads keep their physical size on scaled pages. Save shortcuts work with Caps Lock, and keyboard focus follows the next mark after removal. Redaction results group legible and unchecked pictures under a neutral heading.

- In-place Save preserves pending redaction work by asking you to apply or remove the regions first. Extract and Split write new form answers only when the output keeps a widget for that field. Adding long-term validation data protects a newly chosen output name while waiting for the authorities.
- New form fields are checked as you place or resize them, including their default text and physical size. Pen strokes keep their selected thickness on scaled PDF pages. Panning and the scrollbar follow the pointer that started the drag.
- Editing after undoing a page import releases the discarded document's renderer. The message for a comment on an imported page now explains how to edit it.

- Signing preserves files created at a new output name while a PIN or timestamp is pending. It refuses unsupported mandatory timestamp and certificate constraints on signature fields. The CLI rejects a directory selected as an output before signing or archiving.
- Text redaction, drawing and annotation moves follow the pointer that began the gesture through its release. Redacting across lines preserves bookmarks and form answers made up of surviving words.
- Editing tagged text preserves the position of boxed list labels and honours a paragraph’s direct alignment over its style class. The password dialog explains locked files and incorrect passwords in the selected language.

- Redaction preserves unmarked image placements, bookmarks and form values when removing part of a line. It refuses a text edit inside a PDF Form when the following text would move. Comments can be redacted on pages without a content stream.
- Redaction reports describe where surviving words were found and account for omitted page locations and hidden widgets. Certificate verification and long-term signing distinguish incomplete evidence from a checked result and respect the issuer selected by the trust store.

- Image-only redaction checks repeated form answers on surviving pages, preserves password protection on AES-128 and AES-256 files, and refuses pages beyond the supported physical size.
- Signature Properties reads standard embedded OCSP responses and reports incomplete revocation evidence. Historical checks distinguish temporary certificate holds from permanent revocation.
- Long-term signing uses intermediate certificates already in the document, counts shared revocation data once and reserves room for the archive timestamp. Duplicating an open form field reserves its pending name and radio value.
- Comments and replies support bold, italic, underline, strikethrough, subscript and superscript. Formatting survives saving and reopening the PDF.
- Copy mark and Duplicate preserve edits to an open comment. Refused drafts stay available for correction, and soft line breaks and formatting from indented PDF rich text survive editing.
- Print and Add Text refuse a source that changed while opening. Page imports reuse identical files after a timestamp change and reject a source over the save limit before copying it.
- Signing checks the destination before requesting a key, and concurrent Linux Python signings cannot share a PIN prompt.
- On macOS the main window reopens at its saved position and size and remembers when it was maximized.
- The View menu can turn whole pages or facing pairs with the scroll wheel at any zoom. Each document remembers the choice.
- Removing an annotation now requires a completed button activation and works from the keyboard. Finish becomes available when a polygon or polyline has enough corners.
- Strict verification requires a readable, attested document timestamp. Linux smart-card signing supports per-signature PINs and the certificate chooser lists each certificate once.
- Unix workers use aligned storage for document handover. Worker diagnostics preserve split Unicode characters and keep each log record within the file size limit.

## [26.11.15] - 2026-11-26

- Crop to content preserves the physical margin on scaled pages and asks you to save pending page artwork before measuring. Tall pages receive size-bounded previews.
- Form placement and radio properties account for pending renames, removals and choices before saving.
- Signing accepts timestamps with fractional seconds. Linux certificate files accept compressed EC public keys, reject multiple private keys and attach only the selected signer's issuers.

- Image-only redaction preserves physical page dimensions on PDFs with a custom page unit. Verification accounts for cropped text and reports findings against the saved page order.
- Bulk redaction checks that the requested search is complete and still current. Find reports when a page could not be searched.
- Duplicating a renamed radio button preserves its group and uses the next available value.
- Text editing preserves displacement-based word gaps in embedded WinAnsi fonts with an unusable space and accepts validated nonbreaking spaces in Latin Identity-H fonts.

- Extracted pages preserve artwork painted through inherited soft-mask resources. Partial imports refuse ambiguous image dependencies.
- Comment edits preserve spacing and respect annotation locks. Comments marked NoView no longer intercept clicks.
- Fill Form skips fields removed or cropped away. Text editing preserves accessibility text shared with nested spans.

- Properties and CLI info keep conformance claims within a single XML root and recognise equivalent RDF subject spellings.
- Keyboard link navigation includes links clipped at the top of the viewport and uses a consistent reading order for overlapping rows.
- Original-font text edits accept equivalent character codes in Type 3 fonts. German signing errors preserve field names.
- Windows print failures report how many sides were already sent. Linux Print to File offers PDF output.

- Graphic export follows unsaved page rotations and preserves small SVG transforms.
- Link hit regions, keyboard focus and the focus outline respect multiline links, visibility flags and page crops. A document at the link limit reports omitted links only if more were found.
- Document properties and CLI info distinguish document-level conformance declarations from nested metadata, read CDATA and legacy PDF/X identifiers, and report incomplete XML.

- Reload clears redaction results attached to an earlier version in every view. Confirmed reload holds the target document while opening its replacement. Closing another tab leaves the current draft alone.
- Automatic reload respects a message or preference that changes while drafts settle. CLI text comparison accepts Flate streams with explicit no-op parameters.
- Signature verification accounts for removed layer settings, distinguishes repeated free entries from new removals, and follows each page's effective inherited resources.

- Redacting consecutive text runs preserves the position of surviving text. Redaction leaves a capped rule intact and reports it when the cut would erase ink outside the selection.
- Hidden-text reports distinguish equal-brightness colours and split passages at uncertain letters or digits. Compare stops when extraction drops part of a declared text replacement.
- Split can publish new files on exFAT and still refuses occupied filenames. The structural redaction check follows font changes selected through extended graphics states.

- Redaction checks match canonically equivalent names in decoded codes. Text comparison recognizes explicit ActualText and flags unmapped Adobe-KR characters.
- Save a Copy warns when its source changed before fingerprinting. Split preserves occupied numbered filenames, including files created during the split.
- Text boxes and form appearances refuse unsupported soft hyphens. Wrapping a long pasted word now takes linear work.
- CLI JSON preserves DEL in filenames. Page commands distinguish failed workers from document refusals, and signature verification help describes changes after signing.
- Windows uninstall preserves pre-existing PATH entries. macOS reports the actual state of command-line links after removal.

- Edge watermarks rotate about the text center. Added text preserves narrow no-break spaces, reports unsupported combining accents before writing, and keeps CJK headers in position when other pages use a different font.
- Pasted marks retain their displayed orientation across rotated pages. Imported pictures preserve their stated proportions, and valid long picture notes survive cut and paste.
- On macOS, document dialogs block native editing shortcuts and text fields accept keyboard paste. Split-view menu labels describe both directions of each command.
- JSON edit plans refuse extra fields on Undo and Redo. Text replacements refuse a soft hyphen that would appear as an ordinary hyphen.

- Anchored signatures keep the selected occurrence when another match has no measurable rectangle. Visible signing checks that the field is visible on its page. Hidden signature metadata can use Unicode, and duplicate registrations of one certificate count as one CLI choice.
- A graphics-only figure can contain font setup without blocking nearby text edits. Reusing an image within a figure counts its decoded bytes once.
- Context menus take keyboard focus. Web-link confirmation keeps focus until dismissed, and links in the accessible reading tree can be activated directly.
- A remaining macOS window takes over positioned document launches when the first window exits. The Linux signing prompt follows the selected interface language.

- Signature reports name the signer only when the certificate matches. The desktop and CLI describe the B-B signing time as unattested, including when a timestamp is present.
- Bookmarks and saved positions respect combined page and view rotations. Find reveals offscreen hits horizontally, and its Results panel explains invalid patterns and scanned pages.
- Wrapped text edits preserve no-break spaces, recognize rotated columns and place the hit target of a moved, previously clipped line at its saved bounds.
- Plain-text redaction preflight includes shared-picture notes and concerns. The CLI submits bulk redactions in one batch. Compression can preview another placement of the same image.
- Inserted blank sheets count as rendered immediately. Visible page previews and sharp tiles share the concurrent request limit.

- Compressing a shared photo preserves its resolution at the largest placement when a PDF references the Form subtype indirectly. The preview tries other affected pages when the first looks unchanged. The CLI reports when it cannot produce a requested PNG.
- Palette questions stay with their document. Keyboard selection survives recent-file refreshes and scrolls into view. The palette respects text composition, primary clicks, exact command titles and supplementary Unicode characters.
- macOS reports failures that prevent the print panel from opening. Changing the print range releases preview images for pages outside the displayed group.

- Repeated imported pages keep their internal links when saved. Insert Pages flags tagged sources before asking which pages to insert.
- Editing, deleting, undoing and redoing a file comment refresh the page popup and the sidebar. Links and comments stay clickable after cropping, and keyboard and screen-reader navigation use the corrected positions.
- Certificate signing offers named fields, keeps the preview and saved signature choice current, and suggests saving beside the original. Archiving a signature also suggests the source folder.
- Render warnings clear after a successful retry. Rendering status messages follow the interface language.

- The viewer honors inherited crops on pages that declare their own paper size. Fit Content skips inserted blank sheets, and imported pages remain available if the original file is truncated.
- Editing a saved tpdf text box updates its visible words. Marks stay on the selected page when pages share an annotation list, stamps carry their font, and deleting a note also removes its popup.
- Long-term archiving checks that there is room for the archive timestamp before contacting responders or replacing the output. Revocation lookup errors identify the affected signature fields.

- Refreshing Windows certificate trust uses the same document bytes throughout. Signature properties distinguish unreadable key usage and invalid byte ranges, and report how many certificate chains still lack a trusted root.
- Incomplete signature and attachment lists now explain their limits. Attachment export results stay with the originating pane. Properties keeps keyboard focus while open, and shortened page labels no longer produce exact-match hints.
- Concurrent Linux certificate imports preserve both entries, and the command line explains when an imported certificate cannot sign.

- Signature verification follows the cross-signed authorities on the trusted path. Archive timestamps receive credit for sealing validation data only when the timestamped revision contains it. Embedded timestamps can use issuer certificates stored in the PDF.
- Adding fields preserves an author's tab order. Explicit sorting follows the final page rotation and includes fields with indirect rectangles and mixed heights. On-page signing buttons now follow the same eligibility rules as the command palette.
- Windows Explorer integration checks the active PDF handler and preserves other programs' registry settings on removal. Its confirmation and results follow the interface language.
- The Mac build declares macOS 13 as its minimum, matching the bundled PDF engine. The command palette refreshes keyboard labels after an input-source change, and Finder instructions include the final step to restore the default PDF application.

- Editing a caption refuses a deletion that would move the next edit to a different position. Text wrapping keeps columns separate when a label ends with a cursor movement across the gutter.
- Windows tabs distinguish case-sensitive file names and still reuse filesystem aliases. Comparison and side-by-side commands accept the exact case of each displayed name.
- Linked scrolling advances through facing pages in order and keeps its alignment when a background tab closes. Resizing a pane preserves the reading position on tall pages.
- Presentation restores each tab's own layout and zoom after switching documents. A refused fullscreen request preserves the previous mode.
- Selecting a new tool cancels pending picture placement. Clipboard pictures over 50 MiB are refused before reading. Selecting hidden text on a deleted page clears the previous highlight, and password dialogs allow input-method composition to finish.

- Comparing long, repetitive passages beside a blank or scanned page keeps the result incomplete when their reading order cannot be established. The CLI returns exit 1.
- Find in Selection includes spaces inside the selection when it starts partway through a run of whitespace.
- Text edits keep the original font when the replacement can be spelled with overlapping ligatures.
- Windows print previews show grayscale for monochrome-only printers. Copy requests above the driver's limit use software copies. Print failures after submission follow the interface language on Windows and Linux.
- Signature verification reads each incremental save's own stream lengths when checking metadata updates made after signing.
- Text-based CLI redaction identifies pages whose character mapping could hide matches and refuses the operation before writing.
- Shared form fields keep their new name and properties when a widget is removed or a single page is extracted. Renaming checks the full field name, including through unnamed groups.
- Moving a form control respects the page's unit scale. Keyboard navigation follows moved fields, appearance changes refresh every widget of the field, and an existing maximum text length no longer blocks an unrelated property edit.
- Find in Selection can match at the start of the selection even when another match would overlap it. Search counts each source character once and reports unreadable pages in the chosen scope, including imported pages. The screen reader updates when a visible page's character mapping becomes known.
- A document can reload while another pane has an unfinished edit. A deferred file-change notification reuses the comparison for the same file revision.
- Switching away from Comments pauses text extraction. Returning resumes it, and screen readers resolve replies to the parent comment in the correct pane.

## [26.11.14] - 2026-11-24

- Editing a tagged word made of several fragments keeps it editable after saving. Correcting a centred heading preserves its position when the PDF includes spacing after the final glyph.
- Switching tabs during Copy keeps the selected mark and its draft note. Zooming in continuous view and resizing in one-page view preserve the reader's place.
- Pasted marks keep their physical size across pages with different units. Text comparison accepts empty text shows and inherited fonts in forms with null resources.
- Password-protected PDFs accept equivalent Unicode spellings across the raw byte-length boundary.
- Large print previews show consecutive groups of sides. Printer setup errors follow the interface language, encrypted jobs explain when printing is possible, and Windows CLI printing reports worker failures separately from printer refusals.
- Timed-out copy checks release documents whose background open completes late.
- Merging or inserting pages from a tagged PDF refuses the import before replacing the output, preserving accessibility structure ownership.
- Fitted PNGs retain physical scale when written to stdout and when imported, including densities outside the manual DPI range. Rendering to stdout exits quietly when the reader closes the pipe.
- Tab drags follow the initiating pointer across focus changes. Closing a recovered Windows tab removes it from the next session across alternate path spellings.
- Annotation-plan searches accept a literal double dash as the search text. Release checks protect the saved session and verify the relaunched updater's answer and both control rotations.
- Thumbnail menu edits use the selected page in facing-page layouts. Blank thumbnails
  keep their paper colour after scrolling, and split-view tabs label their own panels.
- OCR refuses unreadable page geometry and handles scans with null font resources.
  Exported PNGs carry their physical resolution for conversion back to PDF.
- The Python client supports interactive Linux certificate signing and raw annotation
  plans. Its schema-1 signing types accept reports from older CLI versions.

- Signature reporting and form-fill preflight recognise signatures in hierarchical fields.
  The CLI reports a damaged form dictionary as unreadable.
- CLI printing preserves the requested order and repeated pages and distinguishes a failed
  worker or print-job read-back from a refused input.
- The compression dialog keeps keyboard focus, releases the document when dismissed and
  describes resolution changes to image opacity masks.

- Cut and copy now refuse threaded replies so they stay attached to their comments. Paste reports when
  a group of annotations cannot fit on the destination page.
- Page favourites work when reopening a PDF through an equivalent path. A refreshed
  link list preserves keyboard focus, and tab switches discard search ranges based on
  temporary recognised text.
- Windows print preview focuses the custom range, labels preview sides consistently
  and refits the page when resized. Print progress and Stop stay available across panes.

- Copy page for PowerPoint omits words that cross the visible crop or an unsupported clip,
  and words on optional layers. Labels with accessibility descriptions keep their painted
  glyphs. A failed Windows text write stops the copy.
- Back and Reveal current keep their place as document scans finish. A newer page request
  supersedes an earlier source jump, and a TeX rebuild cannot mix two source maps.
- Cancelling administrator approval on macOS reports the state of both command-line links.

- Closing several tabs protects edits entered after the first discard prompt. A Windows
  update holds comment editing during installation. Checking again on macOS keeps the
  installed update ready to restart.
- Clicking layered artwork selects the visible drawing. SVG export follows the saved page
  rotation, and favourites follow a saved reorder when a file is reopened through an alias.
- Desktop launches skip document paths the window cannot represent exactly.

- Long-term signing checks the final archive timestamp after reopening the file. Signature
  reports identify the signing certificate by its SHA-256 fingerprint.
- Page import keeps a private preview copy and detects changes to its source before saving.
  Replacing a signature image disables placement until the selected image is ready.
- Attachment export preserves filename extensions within the filesystem byte limit and reads
  optional null attachment parameters. Picture and attachment exports retry brief Windows file locks.

- An incomplete native OCR read leaves a redaction unverified. Saving a copy rejects
  conflicting crops on positions that share a page object. Printing a selection keeps the
  requested number of occurrences, and turns follow the orientation displayed in the viewer.
- Reopening a document keeps the saved position on its page if the sheet has become shorter.
  Page editing accepts null optional page labels, label fields, user units and bookmark destinations.
- Redaction verification isolates the selected OCR control word and measures its print
  size in physical points, including after a page turn.
- Text comparison checks indirect font subtypes and treats a null Unicode map as absent.
- Repeated placements of an imported page keep their own text crop and rotation.
  Jumping to a field or other marked location on a rotated page scrolls to its displayed position.
- Crop to Content measures the current crop. Extract Pages withholds ambiguous
  printed-label hints when a displaced numeric label could be a range endpoint.

- Graphic export preserves drawing bounds on rotated pages. Selections with optional layers use PNG
  to preserve visibility, and repeated drawing exports keep objects owned by the worker page.
- Page extraction removes excluded bookmark titles even with a null action.
  Local links with numeric destinations keep their targets when pages move.
- Comparison checks the fonts that draw text inside placed pages and stops if
  it cannot verify their character mapping. Unused fonts do not prevent comparison.
- Startup honors successive requests for different locations in the same PDF.
  Out-of-range session numbers recover on load. Updates wait for session writes
  before exiting and display preflight errors. Right-clicking a bookmark leaves it in place.

- Removing a form field clears its calculation-order entry. Removing a radio button
  preserves the selected answer when the remaining widget stores its state indirectly.
  Changing options or a character limit now accounts for the field's reset value.
- Picture compression preserves color at transparent edges and uses bounded resampling
  memory. Lossless desktop estimates count the pictures in the working document.
- Compare identifies pages with guessed character encodings before reporting word
  changes. The desktop word limit handles words continued across a page break.
- Watermark and page-number dialogs allow Enter to confirm composed text. Attachments
  with a blank Unicode filename use their ordinary filename.

- Renaming radio buttons preserves other fields' appearances and the selected and
  default answers, including inherited answers. A button can reuse a value freed
  in the same save. Removing a selected dropdown option also clears an inherited answer.
- Merge accepts a null optional-content entry and widgets whose selected appearance
  name is indirect. Text extraction keeps staggered margin notes and body lines separate.
- The Linux print dialog refuses an empty page range. On macOS and Linux the print
  command accepts queue names regardless of case and applies local CUPS printing
  preferences while keeping the chosen pages.

- Merge and Reverse preserve artwork inherited through a null page attribute. Merge
  and Insert Pages refuse to flatten a field whose stored appearance may show an old
  answer. Extract preserves bookmarks whose final sibling link references null.
- OCR checks the opening fingerprint before recognition and verifies bilingual text
  layers even when a typed stamp overlaps a scanned word.
- Picture-to-PDF conversion preserves unitless pixel proportions and PNG sRGB rendering
  intent. The images command reports a worker failure with exit 4 and invalid input with exit 3.
- Go to Page shows the position of a unique printed label containing a comma.

- Protected copies are reopened before publication. Compatible Unicode spellings open
  revision-6 PDFs, and unsupported new passwords can be corrected before choosing a file.
  Password changes use the bounded PDF loader throughout.
- Page numbers and watermarks refuse unresolved page geometry and accept null resource
  entries. Extracting pages drops unsupported bookmark trees and preserves outlines with
  exactly 20,000 entries.
- Text comparison joins words broken by a discretionary hyphen across pages, counts only
  unmatched words beside a scan, and keeps excerpts within their character limit.

- Page numbering and watermarks preserve inherited artwork and refuse unreadable page
  resources. Blank padding no longer makes an off-page label pass the visibility check.
  The dialog explains the first-number limit and identifies soft hyphens before saving.
- In-place redaction keeps its verification result visible if reopening the file fails.
  Form fields retry the visible answer after overlapping refusals.
- Lossless compression estimates count drawn pictures. Saved signatures can be loaded
  again after a temporary storage failure. Windows Jump List entries work for network shares.
- Reopening a forgotten file restores its recent entry. Quit and update relaunch wait
  for pending changes to inversion, OCR language and tab restoration.

- Clearing an optional radio button survives a refused edit and can be retried. Placing
  a JPEG on an existing page honours its embedded colour profile.
- The Redact tool marks selected running headers and footers. Region previews preserve
  tagged body order alongside running matter. CLI line breaks agree with the viewer at
  decimal rounding boundaries.
- Extract pages suppresses ambiguous hints for printed labels containing commas.
  Attachment export accepts null optional file entries, protects hard-linked names
  for the source document and warns about macro-capable binary Office formats.

- OCR preserves inherited page resources and refuses to save if it cannot read them.
  Linux OCR reports an unavailable language as a refused request. Placing a calibrated
  PNG on a page preserves its colour and transparency.
- Editable dropdowns retry a refused choice even when two options have the same label.
  Bookmarks preserve omitted scroll coordinates, accept Unicode web addresses, and
  retain the counts of deeply nested outlines after page edits.
- CLI search flags pages with unreliable character mappings and prints one line per match.
  The text command enforces its limit on the final output in both formats. The Python
  client accepts verification reports from older schema-1 releases.
- Release publication verifies that the updater manifest points to the tested packages
  and that both packages match their updater signatures.

- Saving a form preserves untouched multiline answers and empty dropdown labels. Editable
  dropdowns distinguish options with the same label, and optional radio buttons can be cleared.
  The CLI lists and fills fields with indirectly stored names.
- PNG pages preserve colour calibration and use EXIF resolution when no physical pixel
  density is present. Placing a PNG on an existing page also honors its EXIF rotation.
- Windows print preview lets readers choose another printer after setup fails, keeps each
  printer's paper and duplex settings, and previews black-and-white output.
- A later forward search takes precedence over an earlier reply. Desktop launch errors
  use the window language, and Linux forwards validated filenames to an open window.

- Cropping clips pending marks, redactions and ruler lines to their page. Region and ruler
  drags use the release point. Closing Find cancels pending jumps, and Previous after
  tab restoration starts at the last match.
- Picture import preserves JPEG colour profiles and PNG EXIF orientation. Multiline
  form appearances retain indentation and spaces-only lines. An empty custom dropdown
  answer clears the choice, and JSON annotation refusals include the process exit code.
- Extract Pages withholds ambiguous printed ranges. Crop to Content reports measurement
  errors. Linux startup skips unrepresentable filenames and Windows PATH setup reports
  installation directories that contain a semicolon.

- Desktop search redaction checks the visible characters of every match before adding any marks.
  Returning to a tab keeps the reading position with Find open. Cross-page hits scroll to their start.
- Opening another PDF preserves form input entered while the previous document is still visible.
  Temporary OCR refreshes accessible text and the search status. Windows places OCR boxes on tilted pages.
- PDFs made from PNGs retain their embedded colour profiles. Bookmarks with same-spelling PDF names
  and strings resolve to their respective pages, and extraction preserves indirect page and outline counts.
- Python search annotations report locked and unreadable inputs as file errors. Recent documents
  and recovery preserve literal backslashes in POSIX filenames.

- Document comparison joins words split by discretionary hyphens and preserves literal hyphens.
- Windows PowerPoint copy asks for a save when the open document has edits, so words
  under an unsaved cover cannot enter the clipboard as editable text.
- Scaled pages retain physical coordinates in CLI comparisons, graphic exports and
  Windows print layouts. Search keeps the positions of small visible punctuation.
- Python search annotations use the CLI's checked plan. Turned text accepts highlights
  and refuses underline, strikeout and squiggly marks.
- Reopening a file restores its latest reading position. Canceling a reopen preserves
  it for retry, and invoking Save attachment twice keeps the chooser usable.

- Marking all search results for redaction applies the entire set together. Duplicate,
  Arrange, Undo and comparison navigation keep their original document and page across views.
- CLI edit coordinates, matching blank pages and form font sizes honor the PDF's page scale.
  Editing form choices and deleting radio buttons preserve the surviving answers and defaults.

### Added

- **Reverse page order** puts every page of a document in reverse order in one step, for
  a stack scanned the wrong way round. It is in the palette, the Page menu and the Pages
  toolbar group, and one undo takes it back. `tpdf reverse <in.pdf> -o <out.pdf>` does
  the same from the command line.

### Fixed

- Compression preserves shared image resolution across inherited resources and print alternates, keeps classic cross-reference tables for PDF/A-1, and shows thin image changes in the preview. Supported single-filter predictor arrays now compress like their dictionary equivalents.
- Text boxes, visible CLI signatures, OCR, hidden-text reports and the ruler honor the physical scale of each page. Inserting a matching blank includes pending rotations.
- Stopping OCR during verification preserves the destination. OCR names oversized pages in mixed results, ignores repeated observations when checking for existing text, and can recover searchable text when native extraction fails.
- Redaction previews include selected header and footer text. Bookmarks and links follow rotations and pending crops, sideways text keeps its reading order, and Extract omits ambiguous printed-label hints.

- Queued page edits keep their original page and destination across a reorder. Completing one redaction drag preserves the next selection.
- Saving keeps the same page visible in the second view and clears cached mark text for the replaced document. Returning to an earlier tab just before quitting keeps it first in the recent list.
- Text reflow accounts for mitered stroke tips and ignores unpainted movetos. A clip that hides all of a run's ink also removes its edit target.
- The CLI groups paper sizes in physical points. Rendering a page or an Explorer thumbnail loads only that page's geometry.
- Radio fields report and accept their declared export strings when these differ from their PDF appearance names.

- Multi-page marks load the entire text selection before highlighting or redacting. Reordering pages during Copy cancels the operation, and a delayed Select All preserves a newer selection.
- Compression preserves images shared with Type 3 glyphs or transparency mask groups. Form creation honors physical page units and checks the options and answers of existing dropdowns.
- A second text edit keeps tagged PowerPoint words editable and ordinary paragraphs wrappable. Table rows with large gaps inside grouped text remain separate. Undefined bytes in alternate text keep the span read-only.
- Extract suppresses printed-label hints that would point to the wrong numeric endpoint, including after insertion of a blank page.
- Updated `url` to 2.5.9 to address RUSTSEC-2026-0592 in URL origin handling.
- Adding page numbers or watermarks preserves tagged reading order. The window and
  CLI verify the added lines before publishing, including typographic ligatures.
  Copies declare the PDF version their new content requires.
- Compression preserves pictures shared with tiling patterns and can preview
  images with indirect dimensions. Enter respects the focused dialog button and
  commits custom compression settings before saving.
- Print includes unsaved annotation deletions and uses a private snapshot when
  another application can update the open file in place.
- Tagged text keeps its reading order when an inline element sits between two text runs.
- Filling a form preserves transparent backgrounds, fits selected list entries and
  refuses custom dropdown answers that would change meaning on reopening.
  Field creation and editing apply the same tooltip rules.
- Print preparation uses the verified source file even if its path is replaced.
  Preview errors remain visible after a layout change. Windows print progress counts sides.
- The release publication check verifies macOS notarization and the tagged package
  version. Remote Mac window checks isolate concurrent runs and regenerate their fixtures.

## [26.11.13] - 2026-11-22

### Fixed

- Screen readers announce the printed page number when it arrives after first paint.
- Merging preserves the base page labels and accepts indirect page-child arrays.
  Incoming named links cannot jump into the base document. Layered inputs are
  refused, and partial insertion removes unused pictures in shared page resources.
- The Windows print preview counts physical sheets for duplex jobs and source
  pages for posters. Multi-page layouts ignore an inactive scale percentage.
  Unattended printing refuses queues that prompt for an output file.
- On Windows the Python client selects the native CLI executable.
- Session updates preserve the previous record after a read failure. Concurrent
  Windows saves retry a briefly busy session file. A protected
  foreground tab no longer delays automatic restore, and favourites follow their
  pages through reordering and deletion.
- Compression preserves the resolution of images shared with stamps, previews
  changes to transparency masks, and measures encrypted copies before quoting a size.
- Document Properties discards late certificate results after a document switch
  and identifies rejected signature ranges.
- Reload keeps a form answer entered while the replacement opens. Tab restore
  recognises aliases and respects a tab closed during launch. Folder navigation
  skips aliases and keeps edited tabs. Quit waits for the last session writes.
- Replacing an attachment or page image on Unix preserves private access.
  Exports and PDF rewrites support full-length filenames. Incomplete attachment
  listings are identified in Properties and return an unknown total in CLI JSON.
- Search refuses annotation plans for off-page matches and offers highlights
  for turned text that a directional mark cannot follow.
- Cut preserves mixed selections that include a saved form field. Copy and Cut
  keep the words currently visible in an annotation editor.
- Text wrapping preserves double-space indents and checks the painted bounds of
  neighbouring letters and tab leaders. Patterned drawings are offered as PNG.
- OCR accepts a line-end hyphen on a mixed-direction page. The picture-count
  limit is checked before reading files, and recent documents show the correct
  folder for POSIX filenames containing a backslash.
- CLI redaction verifies a private copy before replacing the destination, and
  reports when the input signature count is incomplete.
- Compare with waits for accepted drafts and retains definite word changes
  beside textless pages. Both comparison interfaces enforce input limits
  while reading. Single-document print and copy commands settle only their PDF.
- Graphic export includes unsaved caption edits. Drawings with blend states or
  miter joins that SVG export cannot preserve can still be exported as PNG.
- Print preview keeps Print disabled until the current settings are valid. It
  recovers when a remembered printer disappears and finishes drawing the new
  page range. Windows keeps the driver's copy count and starts each software
  copy on a fresh sheet when printing double-sided.
- Saving in split view lets another document keep its unfinished edit. Changing
  field properties preserves multiline defaults, tooltips and imported font sizes.
- CLI printing on Unix accepts staging directories with non-UTF-8 names.
- Save writes the first form answer while the cursor is still in the field.
  Reselecting a mark keeps its draft, and a refused edit stays available when
  switching panes. Confirmed Reload discards work only in the replaced document.
- Exporting a file protects PDFs open in other tabs, including paths through a
  directory alias. Favourites report the list and name limits before adding an entry.
- Form properties preserve selected labels and export values when editing a
  tooltip. Radio groups and dropdown suggestions stay independent in split
  view. Reordered lists retain their selections, and Enter on Cancel dismisses
  the properties dialog.
- CLI form creation protects its definitions file. Field discovery identifies
  ambiguous names, and fill checks the selected option when labels share an
  export value.
- Saving keeps a refused text or comment draft open for correction. An untouched
  required form field can be left blank when closing the document.
- Reload checks for new edits when the disk-change notice is clicked. The file
  must keep the same stamp for a full second before the viewer acts.
- Text layout checks new lines from different edits against one another at every
  page rotation. The preview includes shifts caused by earlier edits, and an exact
  installed font can supply characters missing from the bundled fonts.
- Merging a filled appendix preserves its saved appearance behind either a plain cover
  or an editable form. A missing appearance stops the merge before it writes.
- Page numbering and watermarking refuse a placement entirely outside a selected page.
- Repeated text edits can reopen at the decoded byte limit. Layout edits count the
  operators actually written.
- CLI search and redaction stop collecting at their match limits. Annotation plans
  require complete placement. Blank-page messages identify the selected pages, and
  document information qualifies incomplete signature counts.
- Compression estimates use the opened source revision and report the target image
  resolution. The preview receives the same final destination check as the PDF.
- Automatic JPEG page sizing uses EXIF resolution when JFIF supplies no physical units.
- Opening a file through another path returns to its existing edits. Favourites and
  external page requests use the same tab lookup.
- Text comparisons go stale when recognised text changes and close when a partner is
  lost during reopen. Overlapping page insertions keep the newer range question usable.
- Windows PATH changes recognise expandable entries. Python accepts read-only edit
  mappings, single OCR language tags and command help, and bounds timeout cleanup.
- Redaction review shows the marked words under a crop and keeps keyboard focus on the selected region. OCR verification follows the crop and rotation of the saved page and checks the writing system of its control word.
- Clipped comment previews can still receive replies and can no longer overwrite the original body. Cleared form choices stay cleared on reopen. Long text answers and indirectly stored widget rectangles remain readable.
- Windows printing honors Stop during the final render. Page-range hints accept printed labels beginning with a hyphen.
- Extracting and moving pages handle indirect and positional bookmarks. Blank and imported pages retain their intended crop and rotation, and imported links to missing pages stay unresolved.
- CLI search highlight plans verify the source revision. Crop and render honor the physical page scale, and fitting a narrow page to one pixel produces a usable image.
- Text reflow checks underline clips, stroke widths and individual painted subpaths before moving text. Tabs restore the page being read after a reorder and discard measurements when the document is replaced.
- Saving a smaller copy includes unsaved edits in the estimate and checks the final size before replacing a file. Compression respects physical page scale and shared transparency masks. The preview shows a visibly changed picture, and the CLI rejects a preview path that also names the output PDF.
- OCR excludes comments and editable fields from permanent page text. Its Unicode map covers the characters actually written. Right-to-left words are checked for reading order and position, and a page-only operation refuses to change another slot that shares the same page object.
- Cut keeps the original selection and clipboard intact when the selection changes or some of its pictures cannot be read. Clipboard refusal messages follow the interface language.
- The OCR language prompt handles repeated requests and suggests installed languages. Timestamp presets discard invalid custom addresses before storing a choice.
- Attachment extraction resolves indirect filters and refuses incomplete data or files over the decoded size limit.
- Changing an opening password preserves permission restrictions on documents that open without prompting. Password prompts keep keyboard focus and respect the focused Cancel button.
- Creating a document from pictures or adding OCR refuses to overwrite an open destination. SVG export directs clipped graphics and device hairlines to PNG.
- The CLI reports which password opens the output. On macOS, removing the command-line tool reports a retained alias accurately.
- Saving an attachment checks that it came from the document open in the viewer.
- Page labels follow their pages after a save. Deleting pages preserves bookmarks
  to surviving named destinations, and bookmarks on cropped pages land at the correct height.
- Refreshing the outline preserves expanded branches. Collapsing the current entry
  leaves a visible bookmark reachable by keyboard. Recent-file labels distinguish POSIX
  filenames containing literal backslashes.
- Document comparison reports an extraction failure, distinguishes unread text from
  matching text, and shows shared context and replacement counts consistently.
- Type 1 text editing respects the encoded byte's spacing and width, measures the start
  of flex curves, and reads fonts whose comments mention private dictionary entries.
- CLI signing and long-term validation preserve a destination created while the command was running unless `--force` was supplied. Signing respects field locks set by earlier approvals and checks that a visible signature has words or an image. Linux certificate import reports why a certificate cannot sign.
- Print preview and Windows printing use print visibility. Windows keeps software copies on separate sheets and Stop applies to the active job. Linux reports delayed print failures in the window. Unix print staging preserves files left by earlier jobs.
- Growing text respects the writing direction and fixed annotations of neighbouring runs. Wrapping text on rotated pages keeps labels and drawings aligned with their rows.
- Documents opened by relative filename are saved with their launch directory for session restore. Bash completion preserves spaces in filenames.
- Redaction verification accounts for the font inherited each time a shared form is
  drawn. The font reader enforces its token limit while reading. The window also gives
  usable advice when retained content has no page or a redaction was saved in place.
- Zoom in accepts the Shift needed to type a plus sign. Copying selected interface
  text reports a clipboard failure.
- The Python client's redaction error contract, Windows process cleanup, and the
  documentation for partial split results and mixed-page OCR have been corrected.

## [26.11.11] - 2026-11-20

### Changed

- **A redaction that is not verified now says what to do about each reason.** The reasons
  are grouped under three headings, each with its next step: *Still in the file* (a copy
  was found: mark it where named and redact the original again), *Not read in pictures*
  (check them yourself; an image-only copy removes everything inside the marked regions)
  and *Could not be checked* (the marked regions were removed, but the check cannot read
  that part of the file). After a copy the reasons are shown above the offer of an
  image-only copy; until now the offer replaced them and they were folded under
  *Technical details*. The command-line tool's report is unchanged.
- Dependency updates within their ranges: `svelte` 5.58.1 and `uuid` 1.29.3.

### Security

- **`SECURITY.md`, the README and the release notes say what to redo for a redaction made
  with 26.11.10 or earlier**: the five kinds of document below that could read *verified*
  with a copy left, and that the original is to be redacted again with 26.11.11.

- **A redaction is no longer called *verified* when an LZW or ASCII85 stream in the written
  file stops before its end marker.** lopdf returns what it decoded up to the cut as success,
  so the rest of such a stream was never searched. Flate streams have been checked this way
  since 26.11.10. A complete stream that leaves out its end marker is withheld too, since the
  bytes cannot tell the two apart.
- **A font whose `/Differences` encoding writes a removed word as other bytes now withholds
  *verified*.** That covers a letter of the word placed at another code, a ligature such as
  *fi* inside it, and a glyph name nothing can resolve. It is asked per removed word, so an
  encoding that only renames punctuation or adds accented letters changes nothing. Over 83
  local test documents it withheld no verdict that was not already withheld.
- **A document whose text uses a composite (Type0) font can now be *verified*.** Until now
  any such font withheld the verdict, because its text is stored as glyph numbers. The check
  now decodes each piece of text through the font that draws it, using the font's own
  character map, and searches the result. The verdict is still withheld where that map is
  missing, incomplete or uninformative. Over 82 local test documents, 7 more are *verified*,
  5 of them real-world, and none that was *verified* before is withheld now.
- **The check after a redaction now finds a removed word however its text is stored**: in
  hex, with octal escapes, split across a kerned `TJ` array or across several shows, through
  a font's own character map, and with accented letters in WinAnsi or MacRoman bytes. Before, a page still drawing `Müller` in an ordinary
  font could be called *verified* for `Müller`, because the word was looked for only as UTF-8.
- **An image-only copy is no longer called *verified* when the original still shows a removed
  word as text on a page no region marks.** The copy turns that page into a picture, and
  nothing read it. The reason names the page.

## [26.11.10] - 2026-11-20

### Security

- **`SECURITY.md` says what to do about a redaction made with 26.11.5 or earlier**: which
  documents could keep a copy of what was redacted while the result read *verified*, and
  that the original is to be redacted again with 26.11.6 or later. 26.11.6 fixed the
  defects but told nobody to redo earlier work.
- **The same notice is on the paths users take**: at the top of the README's Download
  section, in its Security section, and in the release notes from 26.11.10 on. Both say that
  updating tpdf does not change files it has already written. A notice only in `SECURITY.md`
  reached nobody who opened the page to download.
- **`SECURITY.md` has a second notice, for redactions made with 26.11.9 or earlier**, and
  the README's Download section and the release notes name that version now. The three
  entries below are what it covers.
- **A redaction no longer reads *verified* over a picture nobody read.** A picture stored
  losslessly or without compression, and an inline image in a page's content, are now
  treated as a JPEG already was: their pixels were not read, so the result is *not verified*
  and says that text visible only as pixels needs text recognition. Until now such a
  picture's samples were searched as if they were text, nothing matched, and the file
  passed. The consequence is visible: a document that holds a figure or a logo on any page
  now reads *not verified* for a redaction anywhere in it, because pictures are not read.
  Measured over 40 real documents, 19 hold a picture; a one-word redaction on a page
  without one was verified in 4 of 12 before and is verified in none now.
- **A stream the verifier could not decode as a viewer does withholds the verdict.** That is
  a stream whose decoding parameters are given by reference or in a form the decoder does
  not read, one that names a predictor it does not know, and a deflated stream whose data
  stops part way. Each was searched as if whole. A composite font named by reference counts
  as composite, and a document title written straight into the file's trailer is searched.
- **The image-only redaction copy has a real verdict.** It always reported success. It now
  reads the 2D codes on the written file, as the other two redaction commands do, and reads
  *not verified* with the reason when a code still holds a removed text.
- **A redaction removes more of what repeats the removed words**: the replacement text
  (`/ActualText`, `/Alt`, `/E`) of a span inside a form XObject and around a removed
  picture, a document information dictionary written straight into the trailer, a form
  field written inline in the field list, and an inline reply or popup of a removed note. An
  outline too large to read through is taken whole, and a bookmark whose title is its own
  object is compared.
- **A sentence about a document's links no longer replaces a redaction's verdict.** It
  arrived about a second after the verdict and took its place in the message bar, on any
  document with more links than are read. A report nobody asked for now goes to the line in
  the header while a message is on screen.
- **`tpdf verify --strict` fails a document whose list of signatures may be incomplete**, and
  its JSON entry gains `signatures_complete`. A signature past the 32 that are read was
  not judged, and the run passed.
- **The signature panel says what it could not read**: timestamp tokens and revocation data
  that did not parse, which showed as a signature without them. The outline says when a
  title is shown only in part.
- **The Python client no longer runs a `tpdf-cli` found in the current directory** on
  Windows.

### Changed

- **The PDF engine is PDFium 8154**, the branch Chrome 159 ships, built from its head
  without patches. It compiles in Brotli, whose MIT notice is in the third-party notices.
  Upstream's text tests gained one, `ArabicActualTextOrdering`, and all pass; the two known
  mixed-direction limitations are unchanged.
- Dependency updates within their ranges: `tauri` 2.12.6, `jiff` 0.2.46, `zip` 9.6.1,
  `svelte` 5.58.0 and seven other packages.

### Added

- **A redaction reads the QR codes in the file it wrote.** A payment code beside a marked
  name holds the name too (an EPC "GiroCode" carries the payee and the IBAN), and neither
  the byte scan nor text recognition could see it. When a QR, Aztec, Data Matrix or PDF417
  code on any page still holds something the redaction removed, the result is *not
  verified*, and the reason names the page, the kind of code and the removed text. It never
  shows what else the code holds. A code whose content is not text cannot be compared and is
  a reason as well. Every page is read, not only the marked ones: a code read costs 16 to
  48 ms a page, measured on Windows. A code tpdf cannot decode (damaged, too small, partly
  covered) adds no reason, so a verified result says how many codes were read, for the
  reader to hold against the codes the pages show. Linear barcodes are not read. The codes
  are decoded in the sandboxed worker, and `tpdf redact` reports them the same way.

### Fixed

- **A Windows update whose download fails now says so.** Until now the *Downloading update*
  button disappeared and nothing was said, and the menu's install item went with it. The
  message gives the reason, says the documents are still open, and names *Check for updates*
  as the way to try again.
- **A redaction, crop, drawing or eraser drag that ends on the next page stays on the page
  it started on.** The far end was measured on the page under the pointer, so the rectangle
  landed in another part of the first page, and one eraser move across the page edge could
  take every mark above it.
- **A drag ends cleanly when it is cut short.** Deleting or moving pages during a drag
  cancels it and forgets Back and Forward; a drag the system cancels marks nothing, a
  selection with the redaction tool armed included. Arming another drawing tool no longer
  carries unfinished ink strokes into it.
- **Print, Save a copy, a redacted copy, Extract, Split and Merge include a form answer
  still being typed.**
- **A save or redaction in place whose reopen fails no longer leaves a tab that cannot be
  closed**, and Reload and the other buttons on a message are greyed while a document task
  runs, as the menu already was.
- **A note or comment typed while an update downloads is no longer lost without a word**;
  the window says it was not added and quotes it.
- **Saving over the open file refuses a file that cannot be replaced before closing the
  document**: one marked read-only or held open by another program on Windows, and one that
  cannot be written before an appended save. The edits used to be lost with the refusal.
- **Importing pages of a filled form no longer brings another page's answers through a
  button's action.**
- **A smaller copy shrinks pictures stored with a PNG predictor**, which were counted and
  left at full size, its own earlier output included. It leaves a picture drawn where the
  page's content could not be followed, and a JPEG with decoding parameters, as they are.
- **A page whose box is too large to measure reads as a page without one**, where its
  comments and links used to become unreadable for the whole document.
- **A signature answer this version does not know shows as *not known to this version*,
  with a warning**, where it used to break the panel, and in the list of signatures where it
  read *no reason given* or *undefined*. Text with a character code no
  character has no longer breaks copying or a double-click.
- **On Windows, AltGr no longer triggers Ctrl+Alt shortcuts** while typing in a field.
- **Explorer's preview pane ends the page it was rendering when the reader moves to another
  file or closes the pane.** It left `tpdf-cli` and its worker running for up to 20 seconds
  for each file passed.
- **Links into a large table of named destinations resolve**, and such documents scan
  faster: a name stored late in the table read as a broken link.
- **`tpdf` exits 3 with one line when its report could not be written to standard output**;
  a closed pipe, as in `| head`, ends quietly. `redact` names a match it could mark only in
  part. With `--force` and no match over an output that is already there it is refused
  (exit 3) and says the file is not this run's copy, where it exited 0 and left the earlier
  file under the name. A file that changed on disk is asked about, or reloaded, only once
  the message on screen has been dealt with, so it cannot replace a redaction's verdict.
  `--color` refuses a part it cannot read, `render -- -` reads a file named `-`, and
  `comments` prints one line per comment.

### Internal

- **`scripts/update_edit_check.py` checks unsaved work through a real Windows update**, which
  `update_check.py` never edits: the question naming the document, *Keep open*, edit
  commands disabled while a local proxy paces the published download, the reader saving after
  the proxy cuts it, and the update on a second start keeping the saved file.
  `run_on_windows.py --update-edits` runs it on another machine, and `--check-arg` passes
  arguments to the installer checks. First run, 26.11.8 to 26.11.9: 32 of 33, the one failure
  being the silent failed download fixed above.
- The update checks end with the first launch's result beside the count of checks. A run
  that passes because the old copy was started a second time, after its first launch was
  told it is current, now says `first launch MISSED` instead of only that it passed.
- The Rust toolchain pin moves from 1.97.1 to 1.100.0. The Explorer handler uses
  `try_update`, the new name of the deprecated `fetch_update`, which raises its minimum
  Rust to 1.95; the application stays at 1.86. Four test imports that 1.100 reports as
  unused, because `use super::*` already brings the same traits in, are gone.
- **The three redaction commands take their verdict from one function**
  (`redaction_steps::read_back`), which replaces a source-text test that held two of the
  three bodies equal by five substrings.
- **Two gates**: `appstate` refuses a new top-level `Map` or `Set` in `App.svelte`, and the
  words kept for marks, comments and redaction regions moved out of it into `CoveredWords`,
  `CommentWords` and `RegionWords`; `diskrequests` holds the page and the script of the new
  window phase to one request line.
- **A window phase, `tabs_check.py --phase disk-change`**, checks that a change on disk
  waits while the message bar holds a message, in ask and in reload mode.
- `textedit::layout::prepare` lost its 281-line closure to `Edit::wrapped`; named
  destinations are read into one bounded map per scan; `check_mutation_anchors.py` counts
  only the anchors it checked.

## [26.11.9] - 2026-11-15

### Changed

- The PDF engine is PDFium 8127 at the head of its branch again. The one upstream commit
  since the last build is in the JavaScript runtime, which tpdf does not compile, so the
  engine's code is unchanged.
- Dependency updates within their ranges: `zip` 9.6.0, `nix` 0.32.0, `jiff` 0.2.45 and
  eleven other crates.
- **Extract pages says what it wrote**: "Wrote 2 pages to report 3-4.pdf." Until now a
  finished extraction said nothing, and the window looked as it had before the save.
  *Save a copy* stays silent: it writes the whole document, so there is nothing to report.
- **A printed page number typed where a position is asked is answered with the position.**
  `ii` in *Extract pages*, *Split document* or *Go to page* was refused as "not a page
  number"; tpdf now answers "Printed as ii: type 2". The value is still refused, so `5`
  always means the fifth page.

### Fixed

- **Typing `extract` finds Extract pages first.** It found *Save an attachment...*, because
  "extract" was one of that command's keywords, and Enter ran it. A test now checks every
  keyword in both languages against the first words of the other titles. It found 13 more
  keywords that hid a command, among them `insert`, `compare` and `remove` in English and
  `grafik`, `bild` and `inhalt` in German.
- **VoiceOver hears the page at launch, the palette's question and the report of an
  extraction.** It drops what is announced while tpdf's window is not the active one or has
  just become it again, so such a text now waits until the window has settled. VoiceOver
  also does not read the new name of the palette's field, so on macOS the question is
  announced as well.
- **Split document and Merge documents report their result in green.** Their reports were
  drawn red and read out by a screen reader as an alert, as a failure is.

- **A screen reader hears what the palette asks for.** After a command that takes a value
  was chosen, the field kept the name "Run a command", so NVDA said nothing; it is now
  named by the command and its question, such as "Extract pages: Pages, e.g. 1-3,5".
- **A screen reader hears the preview of a value and the reason one is refused.** The line
  under the field (`Extract 2 pages · printed as 1–2`, `"ii" is not a page number`) was a live
  region built anew on every keystroke, which NVDA does not announce. It is now one region
  whose text changes.
- **A screen reader hears the printed page number.** The counter has shown `8 / 8 (App-B)`
  since 26.11.8, while the page was announced as "Page 8 of 8". It is now "Page 8 of 8,
  printed as App-B", in the announcement and in each page's name.

## [26.11.8] - 2026-11-13

### Changed

- **The message after signing is laid out in rows.** It was one paragraph holding the
  result, the timestamp, the authority, both revocation answers and the archive timestamp.
  Now the result is the first line, and each of the others is a row with its label in a
  column of its own and its explanation in a lighter style after the verdict. `tpdf sign`
  prints the same parts on lines of their own, and the `summary` of its `--json` report
  carries them separated by line breaks.
- **An instruction is drawn amber, not red.** "Drag a rectangle where the signature should
  appear" was shown in the red of a failure. The message bar now has three colours: red for
  a problem, green for a result, amber for something to do now. The instruction also goes
  away once the rectangle is dragged or Esc cancels; after Esc it used to stay on screen.
- **A screen reader hears the message bar.** A problem is announced at once, and a result
  or an instruction when the reader is free. The bar had no role before, so a screen reader
  read a failure and a finished signing alike, and only when the reader went looking.

### Added

- **The page number printed on a page is shown beside its position.** A report with a
  cover and roman-numbered front matter prints "1" on its fifth page, and "5" typed into
  *Extract pages* means the fifth page of the file. Where a document states its page
  numbers (`/PageLabels`), the page counter reads `5 / 20 (1)`, and the previews of
  *Extract pages*, *Split document* and *Go to page* add "printed as i–ii, 1–3". The
  numbers typed stay positions. A document that prints numbers on its pages without
  stating them shows nothing new.

## [26.11.7] - 2026-11-12

### Changed

- **The document can be scrolled while the palette asks for a value.** Choosing pages to
  extract, or where to split, no longer means remembering their numbers first: while the page
  box is open the wheel and the scroll bar reach the document, Page Up and Page Down turn
  pages from the box, and the box sits at the bottom of the window without dimming the
  pages. A click on the document no longer closes the palette while it asks; Escape does.
- The PDF engine is PDFium 8127 at the head of its branch again. The two upstream commits
  since the last build are in the JavaScript runtime, which tpdf does not compile, so the
  engine's code is unchanged.

## [26.11.6] - 2026-11-10

### Security

- **A redaction is no longer reported as verified over bytes the check did not read.** The
  verdict is now *not verified*, with the reason stated, for a file that names a stream's
  filter indirectly, draws text through a composite (Type0) font, carries embedded files, or
  carries an application's private data (`/PieceInfo`). Before, the first was scanned as raw
  compressed bytes and the others were not looked at, and the result could still read
  *verified*.
- **A redaction removes an annotation written inline over the region, and the page's
  thumbnail.** Both could keep a copy of what was redacted.
- **A long-term signing no longer seals a timestamp from an authority this computer does not
  trust.** The authority is now asked about before the seal, with or without long-term data;
  before, *Sign without long-term data* could write the signature with that timestamp in it.
- **A compromised worker can do less to the app.** It can no longer crash the app by
  truncating a shared buffer, claim an impossible page count, change the host the link dialog
  shows, or send a text recognition reply of unbounded length. On Linux a worker can no longer
  change a file's mode, owner, extended attributes or times. On Windows a worker can no longer
  read or replace the clipboard; it can still empty it.
- **Saving a changed form answer or an edited comment no longer leaves the earlier answer or
  the old rich-text body in the file.**
- **Inserting pages from a form no longer brings the other pages' answers along.**
- **An attachment that is a program or holds macros is recognised by more file endings**, and
  saving one that holds macros warns.
- **The print preview opens only a printer this computer lists**, and forward search refuses
  a SyncTeX file naming more than 65,536 inputs or 16 MiB of input paths, or with a scale
  that is not a number.

### Fixed

- **On Windows, edits made while an update downloads are no longer lost.** The edit commands
  are unavailable from the question about unsaved work until the installer has started or
  the step has come back.
- **Removing unused resources no longer drops what a form draws** when the form shares the
  page's resources object.
- **A centred line that is kerned or tracked, or ends in a space, stays centred when it is
  edited.** Before, it moved off centre by half the kerning.
- **Text that a growing edit pushes along its line no longer slides out from under a
  highlight, note or link.** The push stops there, and a plain link over the pushed words
  moves with them. A page whose annotation list cannot be read refuses the push.
- **`tpdf replace-text` without a font, on a run that another edit on the same line pushes,
  is refused** instead of being written at its old place.
- **Renaming a form field refuses the name of a field under a group with no name**, which
  would have given two fields one full name.
- **Selecting a graphic and then turning the view no longer leaves its outline where the
  graphic was.**
- **A comparison is marked out of date when either document is reloaded or saved.**
- **Tabs from last time that cannot be opened at launch are named in a message and kept for
  the next launch**, instead of disappearing. Two tabs changed within a moment of each other
  now both keep their place.
- **On Windows, choosing a file name in a print driver's Save dialog for over a minute no
  longer brings the message that the print queue may be stuck.**
- **Cancelling a render no longer waits on a busy worker**, and the Explorer preview runs
  one render at a time and waits for key repeats to settle.
- **An in-place save reads the file back through a read-only handle that must be the file it
  wrote.**
- **Checking for updates while a check is running no longer starts a second one**, and the
  second caller is given the first one's answer.
- **Closing a tab or the window whose unsaved drafts cannot be committed says why**, instead
  of failing silently.
- **`tpdf sign --long-term` with an untrusted timestamp authority names a flag combination
  the command accepts.** It advised `--allow-untrusted-timestamp`, which is refused beside
  `--long-term`.
- A number field in *Add Text* refuses an exponent or a hex number, and sizes read "1 byte",
  not "1 bytes".

### Internal

- The `mutations` gate measures which suites a mutation is aimed at and refuses a suite that
  runs with none; rows were added for the ten suites that had none.
- Every `TPDF_*` environment variable is listed in `docs/build/running.md`, held to the code
  by a new `environment` gate.
- The two Linux-only cargo-audit exceptions state why they are acceptable on the shipped
  Linux target.
- `prepare` in the text editor's layout is split into validation, a first-fit search and the
  finish, with no change in behaviour; the scroll-lock follower and the tab-press listener
  moved out of `App.svelte` into tested modules.
- Dependency updates within their ranges: vite 8.3.7, and the crates `cargo update` moves
  in both lockfiles.
- `scripts/run_on_mac.py` hides the other Mac's visible apps for the run and shows them again
  after it, so a window left covering the screen no longer stops the window checks.
- The test of a save over a file another process holds open no longer depends on timing: it
  failed four times in one day on a loaded machine, and once stopped a mutation run at its
  control. It holds the file until the commit has answered.
- The command-line tool no longer imports from the window's command layer: the shared ends
  of signing, validation data and redaction are modules of their own (`sign_finish.rs`,
  `validation_data.rs`, `redaction_steps.rs`, `render_reply.rs`). Six hand-written
  bytes-to-hex loops are one helper in `encoding.rs`.

## [26.11.5] - 2026-11-07

### Fixed

- **Copy page for PowerPoint no longer keeps a covered word under its cover.** In 26.11.4 a
  word under a white box or an annotation, such as a redaction mark, stayed in the copy as
  letter outlines beneath the cover. After *Ungroup* the cover is a shape of its own, so
  moving it showed the word. A covered word is now left out of the copy, as a clipped word
  already was, and fully transparent text is treated as invisible text. A word that is only
  partly covered loses its visible letters too, and the notice says so.
- **A stalled update check no longer blocks *Check for updates* for the rest of the session.**
  The updater's request had no time limit, so a launch check that stalled stayed in progress,
  and asking again did nothing while it was. A check now fails after 30 seconds with the
  reason, and asking again starts a new one. A download now ends after an hour.

### Added

- **Copy a graphic and Save a graphic... take a logo or figure out of a page on its own.**
  Drag around it, and the pictures and drawings lying wholly inside the drag are exported
  without the page behind them. *Copy a graphic* puts them on the clipboard on a transparent
  background, at 600 dpi up to about 63 cm² and at 3.5 million pixels above that, ready to paste into a picture editor. *Save a graphic...* saves
  them as SVG, which stays sharp at any size, as PNG, or, for a single JPEG photo, as the
  JPEG the document stores. A drawing that holds text or a gradient is saved as PNG only.
  Both commands are in the palette, the File and Edit menus, and the page's context menu.
- **A click on a picture or drawing selects it.** The graphic under the pointer is outlined,
  and *Copy* (Ctrl+C), *Copy a graphic* and *Save a graphic...* then take it without a drag.
  A click on text, on a link or on the page's own background selects no graphic, and a press
  anywhere else ends the selection.
- **Copy page for PowerPoint says when the copy leaves text out.** A word the page cuts off
  at the edge of an area, or covers with something drawn after it, is left out of the copy,
  because after *Ungroup* PowerPoint could show all of it. The notice after copying now says
  how many pieces of text are missing, so a label lost from a diagram is not a surprise on
  the slide.
- **Each update check is written to `tpdf.log`**: whether it was the launch check or one you
  asked for, how long it took, and whether it found an update, found none or failed, with the
  reason.

## [26.11.4] - 2026-11-06

### Fixed

- **Copy page for PowerPoint no longer puts hidden words into the picture as text.** Each
  word was written on top of the page, so a word under a white box, under an annotation such
  as a redaction mark, cut away by a clip, or fully transparent became a text box after
  *Ungroup* in PowerPoint, where anyone could read it. A covered or transparent word now stays
  where the page draws it. A word a clip cuts, even partly, is left out of the copy, because
  *Ungroup* drops the clip and would show the whole word; the copy then lacks the part the
  clip let through. Clipped pictures and shapes still show whole after *Ungroup*.

### Changed

- The PDF engine is PDFium 8127, the branch Chrome 158 ships.
- The PDFium build follows the supplier's newer licence collector, which the move to
  `chromium/8127` needs, and the dependency audit stays red until the app ships the engine the
  build is pinned to.
- Dependency updates: Vite 8.3.6, `zip` 9.4.1, `flate2` 1.1.11 and four other crates.

## [26.11.3] - 2026-11-04

### Fixed

- **Other programs can overwrite a document while it is open in tpdf on Windows** (#7). A
  script that regenerates a report into the same path failed with `Invalid argument` until
  the tab was closed, because tpdf kept the file mapped. tpdf now reads the file into memory
  when it opens it and lets go of it. The open document stays as it was opened, also when
  another program rewrites or cuts the file in place, instead of mixing pages from two
  versions. Opening a file now reads it once in full, and its size counts against memory.
- **A file another program rewrites before your first edit is noticed** (all platforms). tpdf
  reads what a file holds only when you first edit or save it, and a file rewritten before
  then could be taken for the one you opened: no notice that it changed, and a save would
  write your edits into the other version. tpdf now records the file's size and time when it
  opens, and a file that changed since then is reported as changed and is not saved over.
  Reopen it to save.

## [26.11.2] - 2026-11-03

### Added

- **Copy page for PowerPoint** (Windows, in the command palette and the page's right-click
  menu): the page in view goes to
  the clipboard as a picture that PowerPoint's *Ungroup* turns into shapes and text boxes.
  An org chart printed to PDF from PowerPoint pastes back as its boxes and lines plus a text
  box for each piece of text, umlauts included, in the document's font where it is
  installed. Text tpdf cannot read as characters stays a drawing; invisible text, such as a
  scan's OCR layer, is left out. Each piece of text the PDF draws separately is its own text
  box, so a name and its superscript are two, and PowerPoint draws a thin outline round the
  boxes it converts.

### Fixed

- **Text with curly quotes in documents exported from Word can be edited.** Word embeds
  its fonts as WinAnsi subsets without a Unicode map, and tpdf read only plain ASCII from
  them, so a single “, „ or ’ refused text editing on the whole page. Those fonts now read and
  write WinAnsi punctuation and Latin-1 letters, where the subset has the glyph.
- **A page with Word's Symbol bullets is no longer refused for text editing.** The bullets
  are set in a font tpdf cannot read; they now stay as they are, and the rest of the page
  can be edited.
- **`tpdf-cli edit` says how to type a letter the document's font subset lacks.** The
  refusal now ends with the hint to add `"font":"auto"`, as it already did for a character the
  font cannot encode. In the window, automatic font mode already set such a letter in the
  installed copy of the font, or in Noto Sans when none is installed.

### Changed

- `zip` 9.3.0 (from 9.1.3). Only the updater names it, and only for an update delivered as a
  `.zip`; tpdf's Windows update is the `-setup.exe`, so its update path never reaches it.

## [26.11.1] - 2026-11-02

### Added

- **Measure a distance.** Drag along something on a page and the line shows its length; Shift
  keeps it straight. **Set the scale** takes the real length of the last line, such as
  `195 cm`, and the page's other lines then read in that unit, with as many decimals as the
  scale was typed with and at least one. Each page has its own scale. In the View menu, the
  Draw menu and the palette. On screen only, until the document is closed, saved or reloaded:
  nothing is written to the file, so a measurement cannot disturb a digital signature.
- **A signature field that locks other fields can be signed.** A form's author can ask that
  signing a field locks the form's other fields (`/Lock`); tpdf refused every such field, so a
  review form whose signature field locks all the others could not be signed at all. The
  signature now states the lock the field asks for, as a `/FieldMDP` transform it covers, so a
  validator such as Acrobat reports a later change to a locked field. A lock tpdf cannot read,
  or one in a certified document, is still refused and says so.

### Fixed

- **Text fields made in Acrobat with "Allow rich text formatting" can be filled.** Acrobat
  marks such a field as rich text even when it holds no formatted text, and tpdf refused every
  one: on a review form with seven text fields only its dropdown could be filled. A field is
  now refused as rich text only when it holds formatted text (`/RV`), since writing the plain
  answer would leave the formatted copy saying the old one.

## [26.11.0] - 2026-11-01

### Added

- On Windows, a signature that reads as not trusted because a root may be missing now says so, and
  the properties dialog offers **Ask Windows for the root**. `tpdf verify --fetch-roots` does the
  same. Windows fetches a root on Microsoft's list and tpdf reads the document again; nothing of the
  document is sent. Opening or verifying a document still goes online for nothing by itself.

### Fixed

- On a new Windows computer, signing with a DigiCert or GlobalSign timestamp stopped with "not
  trusted by this computer", and trying again did not help: Windows fetches most roots only when
  they are needed, and tpdf never asked it to. tpdf now lets Windows fetch a root on Microsoft's
  list for the authority of a signing that asked for a timestamp, then judges it as before.
  Sectigo, the preselected authority, worked only because its HTTPS connection fetched the same
  root.

## [26.10.28] - 2026-10-31

### Added

- German comes in two forms of address. **Language: Deutsch (Sie)** in the command palette
  and the menu addresses the reader with "Sie"; **Language: Deutsch (Du)** keeps "du", which
  is still what a German system gets. The 223 window texts and backend messages that address
  the reader have a "Sie" wording, and a test fails when a new "du" text has none.
- The landing page shows how to search a scanned page: a sample scan, the invoice number to
  search for, and the find bar's *Recognize this page*. A German landing page is at `/de/`.

### Security

- `verify --strict` fails more forged appends. A new signature counts only when it is in the
  document's form, so that it is judged, and was made over the append; a copy of the earlier
  signature does not count. A document timestamp no longer answers for a page rewritten before
  it, fails a document holding nothing else, and counts only when its field has nothing to
  draw. A change to a page's dictionary is found by comparing it value by value, and a change
  reached through a reference naming another generation is found too. A document with a page
  written before a timestamp, or only a timestamp, now exits 1 where it exited 0.
- A certificate added to a signature's or a timestamp's unsigned certificate set no longer hides
  a revocation. Where the operating system vouches for the chain, revocation is judged along that
  chain, so a certificate above the signer's that the document shows revoked now fails
  `verify --strict` even with a look-alike issuer added. A document changed this way exited 0, and
  now exits 1.
- `verify --strict` is documented as what it is: a check that compares two readings of the
  file with `lopdf`, not proof that a signed page looks as it did.
- A timestamp from an authority this computer does not trust is no longer written into a signature,
  since over `http://` anybody on the path can answer with one. `sign --timestamp` exits 3 and
  writes nothing unless `--allow-untrusted-timestamp` is given; the window stops and offers what it
  offers when an authority does not answer. A private authority's root can be added to the
  system's store instead.
- A certificate whose key usage forbids signing no longer reads as trusted for signing documents,
  so `verify --strict` fails it.
- `verify --strict` fails an append that changes `/OpenAction`, `/AA`, or the scripts or attached
  files in `/Names`.
- An attachment's name loses text-direction and zero-width characters and trailing dots, by which
  `report.exe.` or a reversed `fdp.exe` could read as another type and skip the program warning.
- The PIN and password prompt on the terminal no longer passes on escape sequences from a token's
  label or a certificate file's name.
- `--force` keeps a replaced file's mode, so a private file does not come back readable by others,
  and what is staged beside it is in a directory private to the user.
- The web-link dialog ignores Open for half a second after appearing, so the second press of a
  double-click on a link cannot confirm it unread.
- `verify --strict` also fails a timestamp that blanks a signature field's existing appearance,
  annotations put in another order beside a new field, and a change to `/OCProperties` or
  `/NeedAppearances`. A timestamp with a compressed empty appearance counts as drawing nothing, and
  a value written differently, such as `612.0` as `612`, is not a change.
- `verify --strict` fails an append that is not written plainly enough for two PDF parsers to
  have to read it alike, such as stray bytes, a very long number, a name byte past ASCII or a key
  given twice, or a table entry that names another object than the one at its offset. It reads
  as *something was appended that tpdf could not read*. So does a `/Prev` or `startxref` that does
  not name an earlier section, a table or a stream saying it is a cross-reference stream, and more
  than 1 KiB after the last `startxref`. Another root for the page tree touches
  every page.
- A line break in a signature's field name or a certificate's name can no longer print rows that
  read as `verify`'s own.
- Forward search no longer opens a path named in a `.synctex` file to compare it. On Windows that
  could connect to a host the file chose, and send the reader's credentials to it.
- Long-term signing refuses an archive timestamp from an authority this computer does not trust,
  which somebody on the path could answer with over `http://`. It used to be sealed and attest
  nothing.
- A sandboxed worker on macOS or Linux no longer holds the terminal when stderr is one: it gets a
  pipe, and what it says is printed with anything a terminal acts on replaced.
- `--render-worker` means a worker only directly after the program's name.
- `--help` or `-h` beside other words on a command's line, which may be a file of that name from
  a shell's `*`, is refused with exit code 2. It used to print help and exit 0 with no document
  read, which is what `verify --strict` exits for a pass.
- A save over a file with execute bits no longer gives the document those bits.
- Saving an attachment or a page region no longer writes through a file planted at the name
  it stages under.
- A word reading `--ocr-worker` anywhere after the first word of the `tpdf` command line, such as a file of that
  name after `--` or the value of `--text`, no longer turns the process into an OCR worker.
  The command did not run, and a script read the exit code as its answer; for
  `verify --strict` that code could be 0. The word now means what its place on the line says.

## [26.10.27] - 2026-10-28

### Added

- The window is translated into German: menus, toolbar, command palette, dialogs, panels and
  messages, with German key names (Strg, Umschalt, Entf). It follows the system language, and
  **Language: Deutsch**, **Language: English (US)**, **Language: English (UK)** and
  **Language: follow the system** choose one; the choice takes effect at the next start.
  Messages from the document worker and the application's own checks are German too. The
  command-line tool stays English.
- The command palette finds a command by its English title in the German window too.

### Security

- The updater refuses an update whose signature does not name the version on offer. Before,
  whoever could serve the update file could offer an older genuine release under a newer
  version number and the installed copy would install it.
- The updater is 2.14.1, which brings `zip` 9.1.3. The three `zip` 4.6.1 advisories excepted
  in the audit since 2026-10-17 no longer apply.

### Changed

- The window uses American spelling ("Color", "Favorites", "Recognize") unless the system or
  the Language setting asks for British English.

### Fixed

- **Save a copy with page numbers** and **Save a copy with a watermark** take a size and an
  opacity typed with a decimal comma ("10,5"). They were refused as not a number.
- **Recognise this page** in the find bar was disabled on every document since 26.10.26.
  It is now enabled whenever the same command in the Document menu is.
- Searching a scanned document now says "no text: scanned pages" and puts **Recognize
  text and save as...** in the find bar, so the reader is shown what to do next.
- The page-recognition command, its find-bar button and its messages are spelled "Recognize"
  in US English. They were British on every system.

## [26.10.26] - 2026-10-24

### Added

- **Recognise this page** in Find and the command palette recovers searchable text
  from scans and pages with unusable font mappings. Recognition stays in the current
  view, leaves the PDF unchanged, and clears after edits or reopening. Highlights
  cover whole recognised words.

### Fixed

- Update ECDSA arithmetic to fix the timing side channels in
  `crypto-bigint` (RUSTSEC-2026-0387), including Linux certificate-file signing.
- Verified redaction and successful signing messages use a green banner. Failures
  and unverified results retain the red problem style, including across tabs.

### Changed

- Update `smallvec`, `tao`, `uuid` and `wry` in both Cargo lockfiles. Pin the existing
  updater hold at 2.13.3 explicitly until its separate upgrade verification is run.

## [26.10.25] - 2026-10-23

### Changed

- **The PDF engine is PDFium 8103**, the branch Chrome 157 ships (`pdfium-8103-tpdf.1`, the
  head of `chromium/8103`), built as before without patches to PDFium's text code. It
  compiles in libyuv, whose BSD-3-Clause notice is now in `THIRD-PARTY-NOTICES.md`. The two
  known mixed Hebrew and Latin limitations extract exactly as on 8078.
- **Dependency updates.** `tokio` 1.54.1 replaces 1.54.0, which was yanked and is
  RUSTSEC-2026-0384; Tauri 2.12.5 with its build crates, `rfd` 0.16.1, `plist` 1.10.3,
  the ICU 2.4 crates and other patch releases in both Cargo lockfiles; the Tauri CLI 2.12.4
  and Vite's bundler 1.2.15 in npm. `tauri-plugin-updater` stays at 2.13.3 in Cargo and npm.
- `.cargo/audit.toml` no longer lists the five `unic-*` advisories: `urlpattern` 0.6
  does not use those crates, and neither lockfile holds one.

## [26.10.24] - 2026-10-21

### Added

- **Print preview on Windows and Linux.** *Print* first shows every page as it will be
  printed, with your marks, crops, deleted pages and turns, and the paper each page is on;
  *Print...* then opens the system print dialog, and *Cancel* prints nothing. The pages are
  drawn as you scroll to them. The print dialogs on Windows and Linux show no preview, so
  until now the first picture of a print job was on paper. macOS is unchanged: its print
  panel already shows the pages.
- **On Windows the print preview is the print dialog.** Choose the printer, the pages,
  copies, paper, orientation, two-sided printing and colour beside the sheets, and two
  choices the Windows dialog never had: the scale (shrink large pages, fit to the printable
  area, actual size, or a percentage) and 2, 4, 6, 9 or 16 pages to a sheet. The preview
  shows each sheet of paper as it will print, inside the area the printer can reach.
  *Printer settings...* opens the printer's own settings for anything else, such as trays.
  On Linux the system dialog that follows the preview offers the same choices. Also in the
  Windows print preview:
  - **Pages turn to fit the sheet.** A landscape page on a portrait sheet prints a quarter
    turn round, as large as the sheet allows, and the same for each page of several to a
    sheet. On by default; untick *Turn pages to fit the sheet* to print every page as it
    lies.
  - **The current page**, chosen under *Pages*, without typing its number.
  - **Odd or even pages only, and last page first**, to print both sides by hand on a
    printer that prints one.
  - **Comments and marks can be left out**: highlights, notes, stamps and drawings do not
    print, and form fields still do.
  - **Posters**: *Poster, across several sheets* prints a page at its real size, or a
    percentage of it, over as many sheets as it takes, each repeating a quarter of an inch
    of the next so the sheets can be trimmed and taped together.
  - **The settings are kept** for the next print: the printer, paper, two-sided, colour,
    pages per sheet, scale, turning and marks. The pages and copies start afresh.
- **A Windows print can be stopped.** *Stop* beside the progress line ends the print
  after the band being drawn, and the printer drops the sheets it was sent but has not
  started. The line counts sheets of paper now, not pages, since one sheet can hold several.

### Changed

- **A comparison with unread pages no longer opens with "the same words".** When a page of
  either document has no text and no word changed, the *Changes* tab now begins "Incomplete:
  no change in the words that were read", and two documents with no text at all begin
  "Neither document has any text, so nothing was compared." Two scans used to open with
  "The two documents have the same words", with the pages that were not compared named only
  below it.
- **Words beside a scanned page are not compared, rather than listed as removed.** When one
  document has a page with no text, the other document's words that stand in its place used
  to be listed as removed or added, although the scan may hold every one of them, and the
  real change on that page went unmentioned. They are now counted as not compared: the
  *Changes* tab says how many and that the change may be on that page, and `tpdf compare`
  says so on stderr, reports `words_not_compared` for each document in `--json`, and exits 1.
- **`tpdf compare` refuses a document with no text on any page**, with exit 3. It exited 0,
  which a script reads as "the same words", for two scans. The Python client's `compare()`
  raises `CommandError` for it. *Compare with…* refuses the same pair and says why, where it
  used to list every word of the other document as removed or added.

- **Printing on Windows shows how far it has got.** tpdf draws each page itself before the
  printer gets it, and a dense drawing can take minutes a page, with nothing on screen
  meanwhile. The toolbar now says *Printing page 2 of 5...* and then *Sent 5 pages to the
  printer.*, and you can go on working while it prints.
- **Printing a dense drawing on Windows is about six times faster.** tpdf now draws each page
  with the same engine that shows it on screen, in the protected process every other page is
  drawn in, where it used Windows' own PDF reader before. One A0 sheet of 200,000 lines took
  148 s to prepare and now takes 25 s; ordinary documents take the same time as before.

### Fixed

- **Printing on Windows says when it failed.** A job the printer refused after you pressed
  Print was written only to tpdf's log, and nothing appeared; now a message says the
  document was not printed, and why, as on Linux.
- **A stuck print queue on Windows is reported instead of waited on in silence.** When no
  page has reached the printer for a minute, tpdf says the queue may be stuck and where to
  look; the job still prints if the queue starts again. Time tpdf spends drawing a page is
  not counted, so a slow page does not set it off. `tpdf print` says the same on stderr.
- **Certificate chains through the distrusted emSign intermediates are refused.** Their
  private keys are public. `rustls-webpki` 0.103.16 rejects them in the update check's
  connection and, on Linux, in the check of whom a signature chains to (RUSTSEC-2026-0382).

## [26.10.23] - 2026-10-18

### Added

- **Compare two documents.** *Compare with…* puts another open document beside the one you
  are in and lists every change in the words between them, in a new *Changes* tab of the
  sidebar on both sides. Removed words are washed red on the older document and added
  words green on the newer one; choosing a change, or *Next change* and *Previous change*,
  moves both documents to it. Only the words are compared, so text that moved to another
  line or page is no change, and the tab says that pictures, drawings and formatting were
  not compared. After an edit to either document the tab says the comparison is out of
  date.
- **`tpdf compare old.pdf new.pdf`** prints the same changes, one line per change in
  `wdiff`'s notation, or as JSON with `--json`, and exits 1 when the words differ. The
  Python client has `compare()`.
- **Page numbers, headers, footers and watermarks.** *Save a copy with page numbers…*
  writes *Page 1 of 3* at the bottom center of every page unless you change it: the text,
  with `{page}` and `{pages}` in it, one of nine positions, the size, the first number and
  which pages. *Save a copy with a watermark…* writes a line of text across every page, grey,
  at 45 degrees and a third opaque. A page shown turned gets its text upright as displayed.
  Latin text is set in Helvetica, which adds nothing to the file. Greek, Cyrillic, Chinese,
  Japanese and Korean are set in the Noto Sans fonts tpdf carries, with only the letters
  used embedded, about 10 KB for a mixed line. Scripts whose letters join or change order,
  such as Arabic, Hebrew, Hindi and Thai, are refused rather than drawn wrong. The text is
  marked as a page artifact, so screen readers skip it. Each copy
  is read back and kept only when every page holds its line.
- **`tpdf page-numbers`** and **`tpdf watermark`** do the same from the command line, and
  the Python client has `page_numbers()` and `watermark()`.

### Fixed

- **Text set at an angle no longer scrambles the page's reading order.** A watermark turned
  across a page, from tpdf or any other program, used to join the body lines it crossed
  into one, so copying the text, *tpdf text* and the screen reader got merged lines with
  the watermark's letters mixed in. Text turned more than ten degrees from upright or
  sideways is now read on its own, after the rest of the page.
- **Saving over a file on Windows waits briefly for a virus scanner.** When a scanner or
  the search indexer was reading the file being replaced, the save failed with *Access is
  denied*; tpdf now tries again for up to about a second and a half.
- **Copy a region as a picture on Linux no longer depends on the web view.** WebKitGTK
  refused the web view's clipboard write in testing; tpdf now puts the picture on the
  clipboard itself, as on macOS.

## [26.10.22] - 2026-10-17

### Fixed

- **Windows: the print dialog no longer says "This app doesn't support print preview".**
  Windows 11 showed its newer print dialog for tpdf, and that dialog cannot show pages from
  a program that prints the way tpdf does, so its preview pane carried that sentence. tpdf
  now asks for the classic print dialog, which has no preview pane and offers the same
  printer, pages, copies and printer properties.
- **Windows: uninstalling no longer leaves an empty `.pdf` entry behind.** On an account
  that had no program of its own for PDF files, the uninstaller left
  `HKEY_CURRENT_USER\Software\Classes\.pdf` with an empty value, which can hide the
  computer's own choice of program for PDF files. A program you had chosen before tpdf is
  still put back.
- **Windows: `winget uninstall` removes tpdf without asking.** The installer now records a
  silent uninstall command. Without it, winget opened tpdf's uninstaller window, even when
  told to be silent, and reported tpdf as uninstalled before anything had been removed.
- **Cropping a page of a long document keeps you on it.** Cropping a page changed where every
  page not yet shown was placed, and the view stayed at the old position. After cropping
  the last page of a long document, the next drag on it could do nothing; cropping a page
  in the middle could move you about twenty pages on. The view now stays on the page you
  cropped and fits it at once.

## [26.10.21] - 2026-10-16

### Added

- **Sideways scrolling.** A trackpad's sideways swipe, a tilt wheel, Shift with a wheel, and
  the left and right arrows now move the view across a page wider than the window. Until now
  only dragging with the middle button did. `j` and `k` scroll a line, as in SumatraPDF.
- **Facing pages and book view.** *Pages: facing* shows two pages side by side, *Pages: book,
  with the cover alone* shows the first page alone and then pairs, and *Facing pages: read
  right to left* turns each row round. Fit width and fit page fit the pair, next and previous
  page move a row, and each document remembers its layout. In the View menu, and in the
  header menu on Windows and Linux.
- **One page or pair at a time.** *Pages: one page or pair at a time* shows only the page (or
  pair) you are on; the wheel, Space and the arrows scroll inside it and go on to the next at
  its end. *Pages: scroll continuously* goes back.
- **Full screen and presentation.** *Full screen* (F11) hides everything but the document.
  *Present one page at a time* shows one page at a time on black; a click, Space or an arrow
  goes on, and `b` or `w` blanks the screen. Esc leaves either.
- **Close other tabs, Close tabs to the left and right, and Reopen closed tab.** From the tab
  in front or from a tab's right-click menu; unsaved changes are asked about once. *Reopen
  closed tab* (Ctrl+Shift+T, ⌘⇧T on macOS) opens the document closed last, where you left it.
- **Pictures.** *Add a picture from a file* takes a PNG or JPEG and places it by a drag, at
  its own proportions; a photograph stored on its side is turned upright. It is saved as a
  stamp whose appearance is the picture, and can be moved, made larger or smaller, removed
  and copied. The file is decoded in a sandboxed worker, and a
  picture larger than 4 megapixels is scaled down to that. *Paste a picture from the
  clipboard*, or ⌘V on the page, does the same with the picture on the clipboard, decoded in
  the same worker.
- **A region as a picture.** *Copy a region as a picture* (also on the page's right-click
  menu) and *Save a region as a picture* take the part of a page you drag across, as sharp
  as it is on screen and never under 144 pixels an inch, to the clipboard or to a PNG file.
  A sandboxed worker renders it; marks not yet saved are not in it.
- **Open at a page and a zoom from a command line.** `--page 12` and `--zoom fit-width`
  (or `fit-page`, `fit-height`, `fit-content`, or a percentage) after the file open it
  there. When tpdf is already running the document goes to that window at that place. On
  macOS that is new: a launch with either option goes to the running window, where it used
  to open a second one; a launch without them still does.
- **LaTeX forward search.** `--forward-search chapter.tex:42` after the PDF shows the page
  that line is on and marks it, from the `.synctex.gz` file beside the PDF; with tpdf
  running, the window it is in moves there.
- **`tpdf print`.** Prints a document, or the pages listed with `--pages`, to the printer
  named with `--printer`, with no dialog. The job is built and read back as the window's
  Print builds it; a printer name nothing knows is refused with the names there are.
- **PDF thumbnails and the preview pane in Explorer, on Windows.** *Show PDFs in Explorer
  with tpdf* makes Explorer show each PDF's first page as its thumbnail and the document a
  page at a time in the preview pane (Page Down, Page Up and the wheel turn pages). It is
  off until you turn it on, and is your own setting: no administrator is asked. If another
  program shows PDF thumbnails or previews, tpdf asks before replacing it, and *Stop showing
  PDFs in Explorer with tpdf* puts it back; uninstalling turns it off. The handler Explorer
  loads reads no PDF itself: it hands the document to tpdf's sandboxed renderer with a time
  limit, and Explorer shows its own icon when that fails. `tpdf explorer --add` and
  `--remove` do the same from a script.
- **`tpdf render` makes thumbnails and works in a pipe.** `--fit 256x256` makes the page as
  large as fits in the box, in place of `--dpi`; `-` reads the document from standard input
  and `-o -` writes the PNG to standard output.
- **Save an attachment.** Saves a file the document carries to a place you choose; with
  several, the command palette asks which. The properties dialog lists them with the kind
  of file each name claims. A sandboxed worker decodes the file; tpdf never opens it, and
  says so when a name claims a program.
- **⌘V pastes text in the find field, the palette and every other text field on
  macOS.** It pasted nothing there, because a web view pastes only when a Paste menu item's
  action reaches it and tpdf's menu has no such item; ⌘V now sends that action itself.
- **Links.** *Add a link* is dragged out like a box, and where it goes is typed in the box
  that opens on it: a page number, or a web address starting with `http://`, `https://`,
  `mailto:` or `www.`. It is saved as a `/Link` with no border, and a save with a link that
  goes nowhere, or to any other kind of address, is refused and says which link.
- **Copy, cut and paste marks.** *Copy mark* and *Cut mark*, also on a mark's right-click
  menu, copy the mark whose note is open or the picked ones; *Paste mark* puts them on the
  page in front, in this document or another tab, a step down and to the right when they
  land on their own page. Highlights and the other marks made over words, and form fields,
  are not copied, and a cut that includes one does nothing.
- **Lines, arrows, polygons and connected lines.** *Add a line* and *Add an arrow* draw one
  by a drag from end to end; *Add a polygon* and *Add connected lines* take a corner per
  click, and Enter or a second click on the last corner finishes. They take the chosen
  colour and line width, move like the other marks, and are saved as `/Line`, `/Polygon`
  and `/PolyLine` annotations that other readers show and can edit.
- **Fit height and fit content.** *Fit height* makes the page as tall as the window. *Fit
  content* leaves out the blank margins and fits the printed part of the page, or of the two
  facing pages, measured on the rendered page so that it works on a scan too.
- **Favourites.** *Add this page to favourites…* marks the page you are reading; each
  favourite is then in the command palette and opens its document at that page. Next and
  previous favourite step through a document's, and the list is kept between launches.
- **The next and previous PDF in the folder**, in the order the file manager shows them. The
  tab moves on, unless it has unsaved changes.
- **A link says where it goes.** With the pointer over a link, its tooltip names the page or
  the web address.
- **The outline in one step.** *Open every entry of the outline*, *Close every entry of the
  outline*, and *Show this page's entry in the outline*.

### Changed

- **The Sign document dialog is easier to read.** It has four labelled sections:
  certificate, appearance, timestamp, and whether anyone else still signs. Each choice is a
  short line with its explanation smaller and grey under it, and Sign is a blue button. A
  self-signed certificate says so instead of printing its name twice. The timestamp
  authority is a list, and the address field shows only when *Another authority* is chosen.
  The other signing dialogs (the signature picture, the signature appearance, the warning
  before saving a signed document, the questions after a timestamp or long-term data did not
  come, and *Add long-term validation data*) now share the same look. Nothing any of them
  asks or does has changed.

### Fixed

- **A page cropped by dragging is drawn cropped.** Its tiles were rendered from the
  uncropped page, because a crop moves no page and the viewer passed new pages to its
  renderer only when the order moved. Found by *Copy a region as a picture*.

## [26.10.20] - 2026-10-15

### Changed

- **The README and the download page offer the Linux packages.** Both still said there was
  no Linux build after 26.10.19 shipped one. They now list the `.deb` and the AppImage, how to
  install each, and what differs on Linux: no built-in updates, Tesseract from the system for
  the AppImage, the signing that works, and no kept drawn signature. `SECURITY.md`, the
  package description and the Python client's notes say Linux too.
- **Signing asks whether anyone else still needs to sign, instead of locking by default.**
  The signing dialog had *Lock the document after signing* ticked until you unticked it, so
  a colleague who received the copy could find it would take no further signature. The
  dialog now asks *Does anyone else still need to sign this document?* with no answer
  selected, and *Sign…* waits for one. *No, I am the last to sign* locks the document as
  before; *Yes* leaves it open. The answer is asked again for every document and is not
  remembered. `tpdf sign` is unchanged: it locks only with `--lock`.
- **Text recognition reads a scan that already has a little text.** A page with a typed fax
  line, a stamp or a page number was left alone because it had text, so the scan behind it
  could not be searched. A page is now read when pictures cover at least half of it, and a
  word the page already has in the same place is not written again. A scan is left alone
  when at least half of the words read are already on the page, so a scan that another
  program already gave a text layer gets no second one where the two programs read a word
  differently. A picture inside a form inside another form counts as a picture. Born-digital
  pages are not read.
- **CI starts the application and opens a document in a real window,** in the Ubuntu job
  under Xvfb: a debug checks build and `viewer_check.py` on `links.pdf`. Every gate stayed
  green when a change on 2026-10-13 left the window empty on both platforms; that change,
  put back, fails this step with *The page threw while it was being built*. On macOS and
  Windows the window checks stay a release step.
- **A new gate, `platforms`, refuses a platform arm written as "not these platforms",** and
  holds the README's list of Linux differences equal to the markers in the code it describes.
  Arms of that shape had quietly become Linux's code path for installed fonts, "Show in
  folder" and `tpdf path`. Arms no build could reach since Linux became the third platform
  were removed.
- **The large check files are split.** The Rust and frontend mutation tables moved into row
  files per area under `scripts/mutation_rows/`, and the window check `viewercheck.ts` into
  one file per phase under `src/lib/viewercheck/`, each move proved byte for byte. No harness
  file may pass 3,000 lines. A test stops the number of suites that read `App.svelte` as text
  from growing, and three decisions the window made while mounting a document moved to
  `documentmount.ts` with tests.

### Fixed

- **"Redact every search result" no longer marks only part of the matches.** It marked the
  matches found so far while the search was still running, and treated a page whose search
  failed as searched, so occurrences on the other pages stayed in the file while the
  redaction read as verified. It now refuses in both cases and says how many pages could not
  be searched; the results panel shows that count too.
- **`verify --strict` no longer passes a document where a signature field nobody signed was
  added after the last signature.** Its appearance can paint over the page, so the page now
  counts as changed. Only a field holding the signature that append wrote is excused.
- **Signing refuses when it cannot tell whether an earlier signature locked the document**
  (a form too large or too deeply nested to read), and finds a lock whose field type is
  stated on the field's parent. After signing, a lock that was asked for and not written is
  reported even when the read-back ran out of time to check the signature's hash.
- **The signature card's *Covers* row** no longer says "everything up to the signature" when
  the signed range skips the start of the file and bytes were also appended.
- **Holding down h, c, t or e acts once,** instead of laying a new highlight or arming the
  tool again for every key repeat. The single-letter shortcuts h, c, t, e, n and p work with
  Caps Lock on and on keyboards that print a different letter on those keys.
- **The prompt asking whether anyone else still needs to sign goes away once it is
  answered.**
- **A Linux worker is also refused io_uring and x32 system calls.** io_uring can make a
  socket without the `socket` call, so the threat model's "no socket of any family" was not
  true on Ubuntu 24.04's own kernel; it is now, and the threat model says what that kernel's
  Landlock version leaves open. The diagnostics log names the Landlock version in force.
- **A worker on macOS and Linux starts with only the descriptors it was handed.** Any other
  descriptor the application holds, such as one a PKCS#11 module opened, is closed at
  `exec`.
- **On Linux, text editing finds a document's font among the installed fonts,** through
  fontconfig, as it already did on macOS and Windows.
- **The command-line PIN prompt on Linux cancels on Ctrl+C** instead of leaving the terminal
  with echo off, and its copies of the PIN are zeroed. Adding a certificate file when the
  saved list is damaged is refused and the list is left as it was; before, the list was
  replaced and earlier entries were lost.
- **"Show in folder" works on Linux.** tpdf asks the desktop's file manager to select the
  file, through the freedesktop `ShowItems` call, and opens its folder if no file manager
  answers within 5 seconds. Before, Linux answered that the command was supported on Windows
  and macOS only. `tpdf path` on Linux says that the `.deb` puts `tpdf-cli` on your PATH,
  instead of pointing to a macOS menu command, and `tpdf sign` and `tpdf identities` name the
  Linux key sources in their help.
  The tab menu on Linux says *Show in Folder*, where it said *Show in Explorer*.
- **Text recognition and verified redaction work on Fedora.** tpdf opened Tesseract only as
  `libtesseract.so.5`, the name Debian and Ubuntu install. Fedora's `tesseract-libs` installs
  `libtesseract.so.5.5` instead, so on Fedora with the AppImage no scan could be read and every
  redaction was reported as not verified, since the check that a removed area is unreadable
  uses Tesseract. tpdf now tries each Tesseract 5 name. The README names Fedora's package and
  says that without Tesseract no redaction is verified, where it said only scanned pages.
- **A missing text-recognition engine is reported as missing.** On Linux without Tesseract,
  and on Windows without an OCR language pack, every region said "the engine crashed: the OCR
  worker stopped listening: Broken pipe". It now gives the reason, such as which library could
  not be loaded and which package provides it.
- **The README and the download page say which Linux tpdf runs on.** The Linux build needs
  glibc 2.39 or newer: Ubuntu 24.04, Debian 13, Fedora 40 and later. On Ubuntu 22.04 and
  Debian 12 it stops at once with "version `GLIBC_2.39' not found", and both pages had offered
  the `.deb` to "Debian, Ubuntu and their relatives". CI and the release now check that the
  binaries need the glibc the README states, so a newer build machine cannot raise it unseen.
- **Publishing the Python client works again.** Its workflow required exactly two green CI
  jobs and CI has run three since the Ubuntu job was added; the release workflow had the same
  count and ran its gates again instead of skipping them. A check now holds both to CI's job
  list.

## [26.10.19] - 2026-10-14

### Fixed

- **Dimmed text is readable on a light background.** Seven texts were drawn at half opacity,
  which is a contrast of 3.98:1 on white where 4.5:1 is the least that text should have: the
  shortcut beside each row of the command palette, the page numbers in the four sidebar
  lists, and the two lines under the start page. They are at 0.6 now, 5.74:1.
- **A search result shows its match.** At the sidebar's default width a row was filled by the
  forty characters before the match and cut off before reaching it, so the list of results
  showed none of them. A row now begins a few whole words before the match.
- **A failure is said without the operating system's number.** A document that was no longer
  there was reported as `could not open "...": No such file or directory (os error 2)`. The
  number is gone and the sentence begins with a capital.
- **In the dialog for a smaller copy, *Your own numbers* stands beside its radio button.** It
  stood two thirds of the way across the dialog, pushed there by the three fields of its own
  row. The fields are under it now.
- **The zoom control has a chevron,** as every other menu in the window has. It showed the
  browser's own marker, a triangle pointing right, which read as a play button.
- **On Windows, `scripts/screenshots.py` fails when the window reaches past the screen.** A
  picture there is a copy of the screen, and on a machine with no monitor the screen was
  640 x 480 after a restart: all 19 pictures of a 1016 x 739 window were more than half
  black, and every check passed.

### Changed

- **Linux is on the roadmap, and the application runs there.** It is not packaged yet. The
  window opens on WebKitGTK and passes all eleven window checks under Xvfb on Ubuntu 24.04,
  with documents parsed in sandboxed workers as on macOS and Windows. The tests that read a
  print job back with the system's own PDF parser say `[SKIP]` on Linux, which has none
  that fits the licence rule.
- **On Linux a document prints through GTK's print dialog.** The job is the PDF itself,
  handed to CUPS unchanged, as on macOS; it is read back by PDFium in a sandboxed worker
  before the dialog opens, so the application process parses no document to print. The
  dialog's page range goes to CUPS as its `page-ranges` option, since GTK applies a range only
  to pages it draws itself; *Print to File*, which copies the file and applies none, refuses a
  range or odd/even pages, and a print that fails after the dialog closes says why in a
  message.
- **On Linux tpdf joins the desktop.** A PDF opened from a file manager reaches tpdf (the
  package's desktop entry now passes the file, which Tauri's own entry did not), and one opened
  while tpdf is running goes to the running window. Opened documents appear in the desktop's
  recent files, web links open in the default browser, and *Make tpdf the default PDF app*
  works through GIO for the installed package.
- **Releases carry Linux packages**, a deb and an AppImage, beside the macOS and Windows
  ones. They do not update themselves: install the new package. An installed Linux copy
  does not check for updates.
- **The Linux packages work as installed.** The deb's `tpdf-cli` looked for the PDF engine
  beside itself in `/usr/bin` and could read no document; it now finds it in
  `/usr/lib/tpdf`, where the window finds it. The deb also depends on `libtesseract5` and
  `p11-kit-modules`, which tpdf opens at run time for OCR and smart cards.
- **A document named with a relative path in a second launch opens.** `tpdf report.pdf` typed
  in a terminal while tpdf was running looked for `report.pdf` in the running copy's folder;
  it is now resolved in the folder the command was typed in, on Windows as on Linux.
- **On Linux a document is signed with a smart card or token, through PKCS#11.** tpdf
  loads p11-kit's proxy module, which brings every module the system has registered, such as
  OpenSC for smart cards; the card signs and its key never leaves it. Linux has no system
  prompt for the PIN, so tpdf asks in a dialog of its own that the page's scripts cannot
  reach, and the command-line tool asks on the terminal; the chooser says so, where macOS and
  Windows say the system asks; a wrong PIN or a locked token is said in those words rather
  than in the library's. Linux keeps no saved signature picture yet, so a visible
  signature is drawn or imported each time and the picture dialog offers no *Remember*.
- **On Linux a certificate file (`.p12`, `.pfx`) with an ECDSA key signs too.** *Add a
  certificate file for signing…* asks the file's password once and remembers the file, not
  the password or the key; each signature asks the password again. `tpdf identities --add`
  does the same from a terminal. A file with an RSA key is refused and pointed at a smart
  card, because tpdf performs no RSA private-key operation of its own.
- **On Linux text is recognised with Tesseract**, for redaction verification and for a text
  layer over a scanned page. tpdf opens the system's `libtesseract` in the OCR worker only,
  under the Linux sandbox, and ships the English and German language data
  (tessdata_fast 4.1.0). Tesseract reads in its sparse-text mode, which found every word of
  the test pages where its automatic mode missed a line under a rule; a multi-column scan
  therefore copies out with its columns interleaved.
- **On Linux the signer's certificate is checked against the system's CA bundle,** offline
  and without revocation, as on macOS and Windows. `--json` reports name that store
  `linux`, and the sentence says "this computer".
- **A Linux worker drops its authority as a macOS one does:** Landlock lets it read only the
  system's font folders and nothing else, start no program and, where the kernel has it,
  reach no network and no abstract Unix socket; seccomp refuses it any socket at all. A
  kernel without Landlock gets a refusal, not an open worker.
- **The PDFium build script builds for Linux x64** against Chromium's Debian system root;
  its 63 upstream text tests pass there.
- **A command's question in the palette says what is being asked.** While a command waits for
  a value, the palette shows the command's name and what it wants above the preview. It
  showed only the typed value and the preview, and the hint in the field was gone at the
  first character.
- **The Redact menu has lines between its kinds:** marking, reviewing, and writing a file.
- **The frequent edits have a letter each:** `h` highlights the selection, `c` adds a
  comment, `t` a text box, and `e` edits existing text. They work anywhere but in a text
  field, and the toolbar's row names the tool a letter armed. Redaction has none: it is the
  one workflow that removes content, and a stray key before a drag would mark text for
  removal.
- **Editing existing text says so in the toolbar's row,** with *Done*, as every other tool
  does, and *Edit text* shows as pressed. It said so in a box over the top of the page,
  which covered the first lines a reader might want to edit, while *Select* stayed pressed.
- **`scripts/run_on_windows.py --pictures FOLDER` takes the Windows pictures from a Mac,** as
  `run_on_mac.py --pictures` does: it sends the tree, builds the checks binary, attaches a
  disconnected or locked session to the screen and locks it again afterwards, and copies the
  pictures back. It took four scripts written by hand before.

- **The command palette finds a command by the words other programs use for it.** Typing
  `compress` finds *Save a smaller copy...*, `ocr` finds *Recognise text and save as...*,
  `combine` finds *Merge documents...*, `bookmarks` finds *Show outline*, and `encrypt`,
  `save as`, `strikethrough`, `dark mode` and about 140 more find theirs. The other
  spelling works too: `recognize`, `colour`, `center`, `counterclockwise`. Until now the
  palette matched a command's title only, and of 135 such words measured on 2026-10-13
  about 70 found nothing. A row found this way shows the word beside the title.
- **Spelling follows the system's language, and the palette finds either.** Command titles
  with a word that American and British English spell differently are now written in the
  reader's own: *Recognize text and save as...*, *Arrange: align center* and *Rotate page
  counterclockwise* under American English, *Recognise*, *centre* and *anticlockwise* under
  British. Until now only *Color* followed the language and the rest were British for
  everyone. Typing the other spelling finds the same command. Sentences outside the command
  titles are still British.
- **The Document menu in the toolbar carries the File menu's commands for the open document,**
  in the File menu's order and with lines between the kinds: *Save a smaller copy...*, *Save
  a copy with a password...* and without one, *Recognize text and save as...*, *Sign in the
  signature field...*, *Add long-term validation data...* and *Find text the pages do not
  show* are new there. On Windows, which has no menu bar, these could be reached through the
  command palette only. *Place a signature picture, without a certificate...* is in the Draw
  menu, beside the stamps.
- **On Windows the header has a menu,** *Menu*, beside *Commands*. Windows has no menu bar,
  and what the tool row's menus do not carry could be reached there through the command
  palette alone: *New document from pictures...*, closing and reopening tabs, the side-by-side
  commands, every setting, and *About tpdf*, *Check for updates* and *Make tpdf the default
  PDF app*. They are in this one menu, under four headings. macOS has them in its menu bar
  and does not show it.
- **The palette matches a word where it stands in a title.** It took each typed letter at the
  first place it fitted, so `text` matched *Edit existing text...* through the t of *Edit* and
  three letters of *existing*, emboldened those, and ranked the command lower than a title
  with the word in it deserves.
- **A toolbar menu calls a command what the palette calls it.** Six items said something
  else: *Move page earlier* and *later* are *Move page up* and *down*, and the four in the
  Redact menu that said *mark for removal* and *review* now say *Redact text or regions by
  dragging*, *Redact selection*, *Redact every search result* and *Show redactions*. In the
  Draw menu *Freehand drawing* is *Draw freehand* and *Rectangle* is *Box*.

## [26.10.18] - 2026-10-13

### Added

- **A signature can lock the document.** *Lock the document after signing* in the signing
  dialog, ticked until you untick it, and `tpdf sign --lock`. The signature then states that
  nothing may change after it: every form field is locked and no change to pages or comments
  is permitted. Nothing stops another program from writing to the file; a program that checks
  signatures reads the lock and reports a later change as one the signer did not permit.
  Long-term validation data and archive timestamps can still be added. A locked document
  takes no further signature, and tpdf refuses to add one. The written copy is read back for
  the lock, the properties dialog and `tpdf verify` show it, and saving a locked document
  warns in its own words. A certified document is not locked: its certification already says
  what may change.

### Changed

- **Signing opens on a visible signature, with a timestamp and the lock.** *Sign document…*
  opened on an invisible signature with no timestamp. It now opens on a visible one, with a
  timestamp from Sectigo selected for anybody who has never chosen an authority, and with the
  lock ticked. Each can be changed in the dialog, and a choice of *No timestamp* is remembered.
  **This changes what leaves the computer by default**: a signing now sends a hash of the new
  signature to Sectigo unless you choose another authority or none. The dialog names the
  authority before anything is sent, and the document itself is never sent. `tpdf sign` is
  unchanged: it draws, stamps and locks only when its flags say so.
- **The toolbar's signature button signs with a certificate.** It is called *Sign*. It used to
  place a picture of a signature with no certificate behind it, which looked like signing and
  protected nothing. That command is still in the Edit menu and the command palette, and is
  now called *Place a signature picture, without a certificate…*. Somebody with no certificate
  is told where it is.

- **A redaction that took only one or two characters says why it cannot be verified.**
  The check reads the whole file for what a region took, and a single digit or a comma is
  in every page's own numbers and sentences, so such a copy is always *not verified*. The
  answer is the same; it now names the piece, says that it is too short to be told apart
  from the rest of the file, and says to mark the whole word or number. When every piece
  found is that short, the report no longer adds that *the removal did not take it there*,
  which nothing had established.
- **The description no longer promises Acrobat's capability.** The README said "SumatraPDF's
  speed with Acrobat's capability". tpdf has no preflight, no conversion to PDF/A or to Word
  and no form scripting, and none is planned. The line now names what it does: redaction that
  is verified, signatures, forms and comments.
- **The landing page says find, remove and verify.** The first section's heading named only
  the finding of hidden text; removing it and checking the written file is the part other
  checkers leave to another program.

## [26.10.17] - 2026-10-11

### Fixed

- **An amount with a thousands separator, redacted by search, was reported "not verified"
  although it was gone.** A comma hangs below the baseline, so beside digits it overlaps
  them by less than half of its height, and a hit on `4,250.00` became three regions that
  took `4`, `,` and `250.00`. The check afterwards looked for each piece and found a comma
  elsewhere on the page. Nothing was left in the file; the answer was wrong on the safe
  side. A short mark now joins the run it touches, in the window and in `tpdf redact`, so
  the amount is one region and one thing to look for. A comma after a word with a letter
  that reaches below the line, such as *Sample Street, Example Town*, never showed it.
  Found by redacting the sample letter of the landing page.

### Added

- **A sample letter to try the check for hidden text on**, linked from the landing page:
  a made-up letter with four black boxes drawn over words that are still in the file.
  `testdata/make_sample_pdf.py` writes it.

### Changed

- **A stale PDFium pin opens an issue and starts the build of the newer engine**, and the
  Windows signing client is fetched from a release of this repository and checked by
  digest (`BUILD.md`).

## [26.10.16] - 2026-10-10

### Changed

- **The PDF engine is PDFium 8078, the branch Chrome 156 ships.** It was 8066. The newer
  branch carries what Chrome merged into it since, among them a fix in the code that
  draws shapes, *Correctly initialize current cell in agg::outline_aa*.

## [26.10.15] - 2026-10-10

### Added

- **Long-term validation data for a document that is already signed.** *Add long-term
  validation data…* in the File menu takes a document somebody has signed, with tpdf or
  with anything else, and writes a copy that can still be checked after the certificates
  expire. tpdf asks the certificate authorities whether each signature's certificate, each
  timestamp authority's and the ones above them are revoked, adds the answers to the
  document, and asks a timestamp authority you choose for a timestamp over the whole. No
  key is used and no signature is made. The original is not changed. Run on a document
  that already has such a timestamp, it adds a further one and the data for the earlier
  one's authority. That works while the certificates involved are still valid, so it has
  to be done before they expire.
- **Every signature in the document is covered, or nothing is written.** The message names
  the signature and the reason: a signature that does not verify, a signer or timestamp
  authority this computer does not trust, a certificate that publishes no revocation data,
  has expired or is revoked, an authority that does not answer, an encrypted document, a
  document that needs a password, a document that already carries as much validation data
  as tpdf reads, or a document certified with no changes permitted. Nothing is fetched for a signer this
  computer does not trust.
- **`tpdf long-term signed.pdf -o kept.pdf --timestamp digicert`** does the same from a
  terminal, with `--json`. The Python client has `long_term()`.

### Fixed

- **A certification that states its level as `1.0` was read as no certification.** A
  document certified against any change, whose level was written as a number with a
  decimal point, could be signed, which breaks its certification. It is now read as
  level 1 and refused.
- **Windows: uninstalling tpdf after an update left `.pdf` assigned to nothing that exists.**
  The installer remembers what opened PDF files before tpdf so that the uninstaller can
  put it back. An update ran the installer again, and the second run remembered tpdf
  itself. Uninstalling then assigned `.pdf`, for this user, to the file type the
  uninstaller had just removed. The installer now keeps what it remembered the first
  time. On a copy that was already updated the earlier program can no longer be
  recovered, so the entry is cleared and Windows falls back to its own choice.

## [26.10.14] - 2026-10-10

### Added

- **Two documents side by side.** *Show side by side with...* asks for the other open
  document by name, and a tab's right-click menu has *Move to right side* or *Move to left
  side*, beside *Move to start* and *Move to end*. Each side has its own row of tabs. The
  toolbar, the sidebar, the find field and every command act on the side last clicked into,
  which its row of tabs marks. The divider between the sides is dragged to resize them and
  double-clicked for equal halves. *Switch sides* exchanges them, *Go to other side* moves
  between them, and closing or moving away a side's last tab ends the split. A split
  starts with each side fitted to its width.
- **A tab can be dragged onto a side.** Carried over the pages, it is dropped on the half
  it is over, which is marked while the tab is held: the right half shows it on the right,
  and the left half shows it on the left with every other tab on the right. With two
  sides showing, a tab is dragged from one to the other. Esc, or letting go anywhere
  else, drops nothing.
- **The two sides come back at the next launch** when *At launch: reopen all tabs* is
  chosen: the tabs of each side, the tab in front of each, the side last worked in and
  the place of the divider. A side whose documents no longer open is left out, and the
  window then shows one document. Scrolling together starts off.
- **One document on both sides.** *Show this document on both sides* opens a second view
  of the document being read, on the other side and at the same page: the text on one
  side and its figures, notes or another chapter on the other. Both views are the same
  document. An edit made in either is drawn in the other at once, undo works from both,
  and a save or a reload leaves both where they were. Closing one view asks nothing and
  closes nothing, since the document and its unsaved changes stay open in the other. A
  document shown twice comes back once at the next launch.
- **The two sides scroll together** when the button on the divider is on, or *Scroll both
  sides together* is run. The documents are locked at the places they are in, so one stays
  as many pages ahead of the other as it was, whatever each side's zoom and page size. A
  document that reaches its end waits there and is back in step when the other returns. A
  zoom step on one side is made on the other. Holding Alt while scrolling moves one side
  alone and keeps the new distance.

### Changed

- **A signature field that asks something of its signer is no longer signed.** A form's
  author can ask the signer of a field to lock other fields (`/Lock`), or set requirements
  the signature has to meet (`/SV` with a requirement marked as required). tpdf does
  neither, and until now it signed such a field as any other, so the field read as signed
  while the request was not met. *Sign in the signature field…* and `tpdf sign --field`
  now refuse it and say which of the two it is. A field with preferences only is signed as
  before, and so is the document with a signature field of its own.
- The redaction list says in plain words what a region covers and a removal leaves: a
  drawing that also limits where later things are drawn, a drawing tpdf could not find in
  the page's content, a colour gradient, a reusable block of content, text it cannot
  measure. It printed internal names such as "a clip-path". The second line of a row
  shows its full text on hover. `tpdf redact` and the message after a redaction use the
  same words, where they said "of kind form" and "of kind shading", and both say
  "picture" where the list said "image".

### Fixed

- **A page changed after a signature was reported as not rewritten, in two cases.** When a
  page's content was replaced by content of the same length, and when a later
  cross-reference section removed an object a page drew from, document properties and
  `tpdf verify` said that no page was rewritten and `verify --strict` passed. Both are now
  counted: removed objects are named in the *Appended* row and are `removed` in
  `verify --json`, the pages that drew from them count as rewritten, and a cross-reference
  section tpdf cannot follow makes the row read as unread. An independent read-only review
  found both.
- **A second signature could hide a change to what a page draws with.** A page that was
  rewritten only to list a new signature field does not count as rewritten. Only its
  content stream was compared for that, so a revision that replaced a form, picture, font
  or graphics state the page draws with, or changed a field the page already had, and
  added a signature field beside it, passed `verify --strict`. Such a page now counts as
  rewritten.
- **`verify --strict` failed an honest second signature in two cases.** A signature put in
  an empty signature field the document already had, as in a form prepared for two
  signers, was reported as a rewritten page. It now reads "no page was rewritten" when
  nothing changed on the field but the signature, its appearance, its flags and its date.
  And a second signature in a new field was reported as a rewritten page when the page
  keeps its list of annotations as a separate object.
- **Redacting a page that shares its content with another page changed the other page too.**
  Where two pages name one content stream, as a repeated page does, the redacted text went
  from both, with no box on the second and no line about it in the report. The redacted
  page now gets a stream of its own.
- A redaction that cuts the end of a line no longer moves the text after it when the line
  is followed by spacing alone.
- **Text after a removed run moved.** When a redaction removed a whole run of text and more
  text followed it on the line, that text moved left by the width of what went, could end
  under the black box, and the copy then ended "not verified". It now stays where it was.
  A removed line written with `'` or `"` no longer pulls the lines after it up by one, and
  the same holds inside a reusable block.
- Text whose width cannot be measured, such as vertical or right-to-left writing, and that
  is followed directly by more text on its line, is now left in place and reported as not
  removable. It used to be removed with the following text moved.
- When the check of a saved file does not answer in time, tpdf waits up to two seconds for
  the checking process to let go of the file before putting the file back. On Windows the
  file could not be put back while it was still held.
- A form's controls and the text being edited follow the page when it is scrolled a short
  way. They were put in place only when the page number, the zoom or what is drawn
  changed, so after a small scroll that changed none of these a control could sit beside
  its field.
- **A line in two parts is read left to right.** A line with a wide gap in it, such as
  `Date:        12 March`, could be copied, read aloud and extracted by `tpdf text` as
  `12 March Date:` when the right part stood slightly higher than the left. A right-to-left
  line in two parts is read from its right end.
- **A new signature field no longer repeats a name the document already uses.** A field
  named `Signature1` in UTF-16 was not recognised as taken, so signing added a second
  `Signature1`. The check after signing now looks at the signature just written; an older
  intact signature with the same field name could stand in for it.
- **Signing a large document that already has several signatures no longer calls a correct
  copy one not to rely on.** tpdf checks at most 1 GiB of signed data per document. When
  the new signature was past that, the window said "Do not rely on that copy" and
  `tpdf sign` ended with exit code 4. The window now says the signature was intact when
  checked before writing and was not checked again, and `tpdf sign` ends with exit code 1.
  `--long-term` on such a document is refused with exit code 3 and that reason.
- **A document that marks one of its own objects as part of the file's layout is refused
  where a copy would lose that object.** A `/Linearized` key on a comment, a field or the
  form made tpdf write the saved revision, a rewritten copy, a merge, a print selection or
  the preview of a text edit without that object, with no error, and the page or form went
  on naming it. Linearized documents and documents with object streams are copied as
  before.
- A new signature field, or a field added to a form, could be given the name of a field
  that sits under a group with no name. Signing a document whose form is larger or nested
  deeper than tpdf reads is refused instead of being given a guessed field name.
- Choosing to retry a signature with long-term data and no timestamp authority no longer
  discards the signature being held.
- **A search confined to a selection stayed confined after pages were deleted or moved**,
  to pages and text that were never selected, and *Redact every search result* could have
  marked those. The search covers the whole document again after such a change.
- A reload that failed and went back to the document as it was now says why.
- Tab in a form goes to the next field that is shown; it used to stop at a hidden one and
  the keyboard went nowhere. An arrow key in a group of radio buttons no longer answers
  with a button that is not shown.
- A press on the page ends a selection of interface text, and copying takes the page's own
  selection where both exist.
- File sizes no longer read "10.0 KB" or "1024 KB".
- A record of the open tabs that could not be written is written again at the next change,
  and the failure is logged.

## [26.10.13] - 2026-10-08

### Added

- **Find text the pages do not show, in the window.** The check `tpdf hidden` makes is
  now a command of the palette and the File menu. It compares the text in the saved file
  with what each page looks like and lists every passage a page does not show in a new
  sidebar tab: words under a black box, under an annotation, in the colour of the
  background, or outside the page. Choosing a passage goes to its page and rings the
  place. The tab says what was not compared (pages without text, characters that could
  not be judged) and what is never looked at (comments, form values, attachments,
  metadata, earlier versions kept in the file), also when nothing was found. Unsaved
  changes are not part of the check, and the tab says when there were any. A line in the
  toolbar shows the page being compared and has a Stop button; a stopped check has no
  result.
  `tpdf hidden` prints the same sentence about what is never looked at as the last
  line of its plain output; `--json` is unchanged.

### Changed

- **The Python client is imported as `tpdf_client`.** It was `tpdf`. PyPI has a project
  of another author with that name whose module is also `tpdf`, and with both installed
  one writes over the other's files. Scripts change `from tpdf import Tpdf` to
  `from tpdf_client import Tpdf`; nothing else in the client changed. The package name
  `tpdf-client` stays.
- **The Python client is on PyPI**: `pip install tpdf-client`. It still needs the tpdf
  application, which brings the command-line tool, and does nothing on Linux.

### Fixed

- **After an update on Windows, a document in a folder with spaces in its name is opened
  again.** The update restarts tpdf with the document it was started with. When the path
  had a space in it, the restart handed it over cut at the spaces, and tpdf showed
  *could not open* with the last part of the path and *The system cannot find the path
  specified*. tpdf now puts such a path back together when the parts are a file only
  together. A path with two spaces in a row is not repaired.

## [26.10.12] - 2026-10-08

### Fixed

- **An image-only copy has its boxes in the colour chosen.** It painted them black
  whatever the *Redactions* panel said. The copy is still rendered back before it is
  saved, and a pixel inside a box that is not the chosen colour refuses it.
- **Messages about a redaction no longer call the fill black** when it is red or white.
- **The Windows uninstaller is signed.** In 26.10.11 the installer and the program were
  signed and `uninstall.exe` was not: the sign command failed for that one file while the
  installer was built, and the build went on. The release build now installs what it made
  and fails unless the uninstaller is signed too.

## [26.10.11] - 2026-10-07

### Changed

- **The Windows installer is code-signed.** The publisher reads *Open Source Developer
  Timo Stein*, from a Certum Open Source Code Signing certificate. `tpdf.exe`, `tpdf-cli.exe`
  and `pdfium.dll` inside it are signed too. The certificate is new, so SmartScreen can
  still warn on first launch until enough people have installed a signed release. Not
  established: whether `uninstall.exe` is signed. The build's signing log has no entry for
  it.

### Removed

- **There is no `.msi` any more.** The tool that signs a release without a person at the
  keyboard signs executables only, and an unsigned package beside a signed installer would
  be the one a careful reader should not take. If you installed tpdf from an `.msi`,
  uninstall it once in Windows *Settings*, *Apps*, and install the `-setup.exe`: the
  update offered inside tpdf does not remove the `.msi` copy and would leave two.

## [26.10.10] - 2026-10-07

### Added

- **`tpdf hidden` lists text that is in a document and not visible on its pages.** It is
  the check for a document redacted somewhere else, where a black rectangle was drawn over
  the words and the words stayed in the file. tpdf compares where each character is with
  what the rendered page shows there, so it also finds words under an annotation, words in
  the background's colour, words never painted, and words outside a cropped page. The
  answer is one-sided: a listed passage is in the file, and when nothing is listed the
  last line says which pages had no text to compare and how many characters could not be
  judged. It exits 1 when it finds anything. `--json` gives each passage with its page and
  its place, and the Python client has `Tpdf.hidden()`. Measured on 400 PDFs that ship
  with macOS and installed programs, 7,748 pages and 8.7 million characters compared: 31
  passages in 13 files, 21 of them outside the page and 10 inside it. All 10 were looked
  at on the rendered page and none is visible there: a line under a photograph, and white
  text. That sample is mostly program resources and not office documents. The window does
  not have the check yet.

### Changed

- **Install command-line tool… and Uninstall command-line tool… are greyed when they have
  nothing to do.** Both were always live. Now *Install* is greyed in the tpdf menu, and
  left out of the command palette, once `tpdf` and `tpdf-cli` in a terminal already run
  this copy's tool, and *Uninstall* is greyed when neither is there. On Windows the same
  holds for the tool's folder and your `PATH`. tpdf looks again after either command, and
  each time its window comes to the front, so a change made in a terminal is picked up.
  When another copy of tpdf is installed, *Install* stays live and points the links at this
  copy. A file at either path that tpdf did not put there leaves both commands live:
  running one says the file is there and was left alone. If tpdf cannot find out what is
  installed, both stay live, as before. What each command does when it runs is unchanged.
- **The message bar under the toolbar is one row with real buttons, and can be dismissed.**
  A message such as "changed on disk" was red monospaced text with *Reload from disk*
  below it as bare text. The message is now in the window's own font and colour on a
  tinted bar, its buttons have an edge and follow the sentence they answer, and a close
  button at the end of the bar takes the message away without running any of them.
- **Deleting a page keeps the bookmarks of the pages that stay.** A saved copy lost the
  whole table of contents as soon as one page was deleted, and so did the pages you
  extracted. Now only the bookmarks that led to a deleted page go. A bookmark under one
  of those, leading to a page that is still there, moves up a level and keeps its place
  in the order; the removed bookmark's title is not kept as a heading, because it is the
  title of a page that is no longer in the file. A heading that led nowhere goes when
  nothing is left under it. The outline is still dropped whole when tpdf cannot vouch for
  the result: an outline that loops or shares an entry, a bookmark that names its page by
  number, which a deletion would shift to another page, or a named destination the
  bounded lookup cannot reach. Merging still brings no bookmarks across.
- **The README opens with what a new reader asks first.** Which file to download for which
  computer, what Windows shows for the unsigned installer and what to do about it, who
  makes tpdf, why it is free, and the three cases in which it contacts the network. A list
  names what the five pictures do not show: merging, text recognition, compression,
  passwords, creating form fields. A table compares price, licence and platforms with
  SumatraPDF, Acrobat, PDFgear and Stirling-PDF. The sentence counting the command-line
  tool's commands said twenty and now says twenty-six.
- **Redacting part of a line removes that part and leaves the rest of the line.** Marking an
  account number used to take the whole line it stood in whenever the document drew the
  line in one piece, which most do. Now the marked characters are cut out and a gap as wide
  as they were is left, so the words before and after stay where they were. The review
  panel and the report name what goes, which is now the marked text and not the line.
  tpdf does this only where it can prove which characters an instruction draws; where it
  cannot, the whole instruction still goes and the panel says so before anything is
  written. That is the case for text written right to left or down the page, a font whose
  codes it cannot count, a letter the engine gives no outline for, and text inside a
  reusable block. A bookmark or a form answer that repeats a line you cut from is still
  removed whole. Measured on a phone company's invoice with every run of six or more
  digits marked, 33 places on four pages: all 33 are gone from the copy's text, and of the
  827 words left, 814 are at the same place to a twentieth of a point and none moved.
- **The redaction tool stays on until you press Esc, and marks text as well as regions.**
  *Redact region by dragging* marked one region and switched itself off, so a page with a
  dozen things to take out meant choosing the command a dozen times. It is now *Redact text
  or regions by dragging*, and it stays on. Dragging across words marks those words, a
  double-click marks a word, and dragging on blank paper marks a rectangle; the cursor shows
  which a press will start. *Redact selection* marks what is selected and leaves the tool
  on too. Nothing is removed while you mark, every mark is still its own undo and its own
  row in the review list, and a right-click on one still removes it. Cropping is unchanged:
  one drag, because a page has one crop.
- **The boxes a redaction draws can be black, white or red.** They were always black, and
  black is still what you get unless you choose. The Redactions panel has three swatches
  under its list, and the choice is kept for the next time. `tpdf redact` takes
  `--fill black|white|red` and the Python client's `redact()` takes `fill=`. While white is
  chosen the panel says what it means: a white box cannot be seen on white paper, so a
  reader of the copy does not see that anything was removed. The image-only copy still
  draws black.
- **A right-click on selected text offers *Redact selection*.** It sits after the three
  marks. Before, the only routes were the toolbar's Redact menu and the command palette,
  once for every passage.
- **The row of document tabs shows no scrollbar.** With more tabs open than fit, a bar
  appeared under the row. The row still scrolls with a sideways swipe, and now with a
  mouse wheel turned over it. The active tab is brought into view as before.

### Fixed

- **A page with text instructions that draw nothing can be redacted.** Some programs write
  an empty text instruction between the real ones; a phone company's invoices have between
  two and seven on every page. tpdf counted them, the engine it compares against does not,
  and every redaction on such a page stopped with "the page has 83 text-showing operator(s)
  and PDFium reported 77 text object(s) ... so nothing was removed". Nothing wrong was ever
  written: the refusal is the guard doing its job on a count that was wrong. tpdf now counts
  only the instructions the engine makes text of, and leaves the empty ones where they are.
  Checked on eight such invoices of four pages each: all eight are now written, and no
  account number or long digit run that was marked is left in the text of the copy.

## [26.10.9] - 2026-10-06

### Fixed

- **Text in a numbered or bulleted list of a LibreOffice document can be edited.** A
  tagged PDF exported from LibreOffice Writer with a list in it showed no text to edit at
  all, on any page: *Edit existing text* and `tpdf text-runs` answered *unsupported or
  inconsistent tagged text structure*. LibreOffice writes each list item's paragraph as a
  block of its own inside the item, and tpdf read only items that hold their words
  directly. Such a paragraph is now read, under its own name or the name of its paragraph
  style, also with a sublist beside it. The item's number or bullet, its bold first words
  and the rest of its paragraph are edited like any other text, and the structure of the
  document is written back as it was.
- **One bullet in a footer no longer makes the page's body text read-only.** LibreOffice
  embeds each font with a list of its own of the characters it shows. When that list held
  one character tpdf does not write in such a font, a bullet between the parts of an
  address for example, every word set in that font could be read and not edited. Only the
  text that shows that character stays read-only now; the rest of the font's text is
  edited.
- **A page signed with Acrobat's Fill & Sign can be edited.** A signature picture put on a
  page that way was a reason to refuse the whole page, twice over: for the mark Acrobat
  puts around what it adds, and for the way it writes the picture's frame. The picture is
  kept as it is and the page's own text is offered.
- **A full line in a LibreOffice document takes more words.** Typing past the end of a
  line that already reaches the right-hand side was refused on every page LibreOffice
  Writer exports, with *the document clips the space after it*: such a page is drawn
  inside a frame the size of the sheet, a hair smaller, and tpdf took that frame for
  something in the way. It is now read as the edge of the page, so the paragraph wraps
  onto a new line and the text below moves down, as it does in a document from Word.
- **Text that cannot be edited moves down with the text around it.** When a paragraph
  gains a line, what is below it has to move, and some of that tpdf does not rewrite: the
  bullets of a list, a hyphen LibreOffice added at the end of a line, a justified
  paragraph, the words of a link, and text that carries a description of itself for screen
  readers. Such text used to stay where it was, and the edit was refused because the new
  line would have been written on top of it. It now moves with its line or its paragraph,
  unchanged. A header, a footer and a table that states its own size still do not move,
  and an edit that would run into them is refused as before.
- **A list item of one line wraps under its own text.** Its second line started under the
  number or the bullet; it now starts where the item's words start.
- **A paragraph of one line wraps at the right margin.** It ran its first line as far as
  the edge of the page before it broke, because one line does not show where lines end.
  It now breaks where the page's paragraphs of several lines end theirs, and sets its
  new line as far below as the nearest of them sets its own.
- **A few words too many wrap at the right margin.** Words that took a line past the
  right margin and not as far as the edge of the page were set on that line, through the
  margin, because only a line full to the page wrapped. On a tagged page they now go to a
  new line. Where the paragraph cannot wrap they stay on their line as before.
- **A wrapped line breaks one word earlier where its last letter would not fit.** A line
  was broken by the width of its letters' spacing and then refused when the last letter's
  shape reached a little further, with *it reaches the edge of the page*.

What still cannot be edited on such a page: the bullets themselves, a hyphen LibreOffice
added at the end of a line (a shorter word before it leaves a gap before the hyphen), a
justified paragraph, and the header and footer. A line that ends at such a hyphen takes no
more words than fit before it. A list item made of two paragraphs still
keeps the document's text from being edited. A font whose no-break space is drawn the way
Liberation Sans draws it still has all its text read-only when the document uses that
space. A centred line is edited in the window, where it stays centred; `tpdf edit` needs
`"font"` on that operation.

## [26.10.8] - 2026-10-06

### Changed

- Updated Vite to 8.3.3 and three small Rust crates (`want`, `zerocopy`, `zerocopy-derive`).
- **`tpdf ocr --json` has a new list, `refused`,** with the pages the recogniser would
  not read, beside `nothing_read`. Nothing was renamed or removed, so the schema number
  stays 1. The Python client's `OcrReport` has the list too. A script that took exit 4
  to mean "a page in another script" now sees exit 0 and that list, or exit 3 when no
  page got text.
- **`tpdf help ocr` and the README say which scripts are not read.** A Greek or Armenian
  scan still gets a copy with wrong Latin letters in it and no warning. A check for that
  was measured and not built: the recogniser's own confidence, the only signal there is,
  is as low on clean Ukrainian, Belarusian, Bulgarian, Serbian and Icelandic pages that
  it reads correctly as it is on Greek, so a rule that refused the Greek page would have
  refused those. Search such a copy for a word you can see on the page before relying on
  it.

### Fixed

- **One page the recogniser refuses no longer costs the whole document its text.** On a
  Mac, a scan with an Arabic, Persian, Hindi, Bengali or Tamil page among its pages made
  *Recognise text and save as* and `tpdf ocr` stop with an error and write no copy, also
  when every other page could be read. Such a page is now left as it is and named, and
  the other pages get their text. The closing line in the window and the tool's report
  both say: "The recogniser refused page 2, which usually means a script it cannot read
  or a scan too unclear to tell the script." A very poor scan in any script can be
  refused in the same way; in the measurements that was 5 of 238 pages, four of them
  scanned far worse than an office scanner does and one a poor photocopy. If no page at
  all gets text, no copy is written: the window says so and `tpdf ocr` exits 3, and the
  message names the refused pages. A recogniser that stops working, does not answer in
  time or is not there still ends the run with an error.
- **Commands come back after a copy that could not be made.** When *Recognise text*, a
  smaller copy or another copy ended with a message and no new tab, Print, Comment, Text
  box and other commands stayed grey in the tool row and the menus until you switched
  tabs. With one tab open there was no tab to switch to. They are now live again as soon
  as the task ends.

## [26.10.7] - 2026-10-06

Built and tagged, and not published. Letting the recogniser work out the script, the fix
below, also lets it take a very poor scan for a script it cannot read, and in this version
one such page cost the whole document its text. 26.10.8 has the repair and is the first
version to offer what is listed here.

### Added

- **You can choose the language text is recognised in.** *Recognise text and save as*
  lets the recogniser work the language out, and that is right for most pages. For a
  page it gets wrong, *Recognise text: language...*, in the File menu and the command palette, lists the
  languages your computer offers and takes a tag such as `de-DE`, a name such as
  `German`, or `automatic` for the recogniser's own choice, which stays the default.
  The choice is remembered, so it is set once. On Windows a language has to be
  installed before it is offered, in Settings under *Time & language*, then *Language
  & region*, and the command says so; a stock install has English only. If a
  remembered language is no longer on the computer, the text is recognised with the
  recogniser's own choice and the line that reports the copy names the language that
  was missing.

### Changed

- Updated `objc2` to 0.6.5.
- **On Windows, `tpdf ocr --language` now chooses the recogniser.** The option was
  accepted and had no effect there. The first language named that is installed is now
  the one the page is read with, and the report's `engine` names it. With none of them
  installed the recogniser reads with its own language, as before. The tests
  pass on Windows 11; reading with a second installed language was not tried.

### Fixed

- **A scan in Japanese or Chinese is now read.** *Recognise text* and `tpdf ocr`, with
  no language named, asked the Mac's recogniser in a way that reads Latin and Cyrillic
  letters only. A Japanese page came back as a few wrong characters and a Chinese
  page as nothing, so no copy was written. With no language named the recogniser now
  works out the script itself. Measured on pictures of invented sentences: Japanese and
  Chinese pages are read whole, and Russian and German pages are read as before.
  Korean, Thai and Vietnamese are read too. Not read on a Mac, in this version or any
  earlier: Greek and Armenian, which come back as wrong Latin letters in a copy that is
  written all the same; Hebrew and Georgian, which are reported as not recognised; and
  Arabic, Persian, Hindi, Bengali and Tamil, where the command stops with an error.
- The command palette's input no longer shows the system's spelling and capital-letter
  suggestions, which covered the first line under it.

## [26.10.6] - 2026-10-05

### Added

- **The blank window lists the documents you read lately.** With no document open, the
  window showed one sentence. It now has an *Open a PDF…* button and, under it, the
  eight most recent documents, the same ones the command palette offers: the file name,
  its folder (with the home folder written `~` on macOS) and the page you left it on.
  A click or Enter opens one where you left it; Down enters the list, and Up, Down,
  Home and End move in it. The × on a row, or Delete or Backspace on a focused row,
  takes that document off the list. tpdf does not check at launch whether the files are
  still there; a document that will not open shows the usual message, and its row then
  says *could not be opened* and can be removed.
- ***Clear recent documents***, in the File menu and the command palette, takes every
  document off that list. The open tabs, the inverted-pages setting and the choice to
  reopen tabs at launch are kept. A document that is on screen is put back on the list
  at once, because it is being read.

- **A bar with the arrangements appears beside several picked marks.** With two or more
  form fields, boxes, ellipses or text boxes picked, a small bar appears above them with
  a button for each alignment (left, centre, right, top, middle, bottom), for spacing
  them evenly across and down, and for same width and same height. Until now these were
  only in the *Arrange* menu and the command palette, and nothing on the page said so.
  Each button is the command of the same name. One that cannot be used yet is greyed
  and says what is missing when the pointer rests on it: *Distribute horizontally needs
  three picked*. The bar follows the marks when the page scrolls or they are dragged,
  goes below or beside them where there is no room above, never covers them, and does
  not take the keyboard, so the arrow keys still move what is picked. It goes while the
  name box of one of the picked marks is open. Same size, duplicate and the two
  commands that centre on the page stay in the menu and the palette.
- **The box beside a field says how to pick a second one.** A plain press on a second
  field picks that one alone, and nothing said that Shift keeps the first. The box of a
  form field, box, ellipse or text box that is the only one picked now says *Shift-click
  another to arrange them together*, when its page has another one to pick.
- **The status line says the same with one picked.** A single press picks a field
  without opening its box, so the line beside the tools now reads *1 picked. Hold Shift
  and click another to arrange them together.* when the page has another one. The line
  about several picked marks used to stay after fewer were picked; it now goes when it
  stops being true.

### Fixed

- **Recognising text failed on a page where a line ends in a hyphen.** `tpdf ocr` and
  *Recognise text and save as* write the recognised words and read the page back before
  they publish it. PDFium reads a hyphen that ends a line as a mark of its own, the check
  dropped the mark, and the page came back one character short: no copy was written, with
  "did not read back with the text that was recognised". Hyphenated line ends are common
  in justified text and in German; 9 of 46 real picture pages measured failed this way.
- **A word the recognition reported twice was written twice.** Vision sometimes reports
  one word two times in one place. The page then did not read back and no copy was
  written. Such a word is written once, so a search finds it once.

### Changed

- Updated the compatible dependencies: Tauri 2.12.1 with its plugins, Vite 8.3.2,
  Vitest 5.0.3 and seventeen smaller Rust crates.
- **The form commands have a menu and a button of their own.** Filling a form, the six
  kinds of field to add, the line round new text fields, changing a document's own
  fields, a field's properties and the tab order were thirteen items spread through the
  Edit menu, and the tool row had none of them. They are now a *Form* menu between
  *Arrange* and *Page*, and a *Form* button in the tool row with the same list. In a
  narrow window the button's commands are under *More*. *Sign in the signature field*
  stays in the File menu.
- **A menu on the tool row is as wide as its longest item**, up to 310 px. It used to
  take the least width it could, so *Rotate page counterclockwise* and other long
  items broke over two lines and a long menu had to be scrolled.
- **The box beside a mark can be dragged aside.** The box that opens beside a form field,
  a note or any other mark, with its name or note, its colours and its Remove button,
  could cover the next field or the text being worked from. Its heading now drags it. It
  stays inside the window, goes on following its mark when the page scrolls, and opens
  beside the mark again the next time.
- **Text in a table that states its bounds can be edited.** LibreOffice writes the
  bounds of every table into the document, and so does Acrobat for some. Until now that
  kept the text of every cell in such a table read-only. It is now edited like any other
  text, as long as it stays inside those bounds, which are kept as they are: longer text
  has the room up to the edge of the table. An edit that would leave the bounds is
  refused and says so: *the table states its bounds, and the text would leave them*.
  Nothing grows a row or the table, so text that needs another line is refused where the
  table has no room below it. Text beside the table is edited as before. With `tpdf
  edit`, a `replace_text` that names a `font` can grow in the same way.
- **A text box shows its words while you type them.** The words of a text box are typed
  in the box beside it, and until now the rectangle on the page stayed empty until that
  box was closed. The page now draws them with every keystroke, broken into the same
  lines the saved file will have. The name of a form field you placed follows your
  typing in the same way. Nothing else changed: the note is still recorded once, when
  the box closes, so one undo takes back the whole of it, and Escape still keeps what
  you typed. If the document refuses the text when the box closes, for example a
  character a text box cannot hold, the page shows the words it had before.

## [26.10.5] - 2026-10-05

### Added

- **Text size and default value of a field.** The properties panel sets both, for a
  field placed in this session and for one the document already has. The text size is
  in points, or empty for one that follows the field's height; an answer too long for
  the field at that size is drawn smaller. The default value of a text field is what it
  holds after a reader resets the form, and a field that holds nothing is answered with
  it at once. `tpdf form` takes both as `text_size` and `default_value`.

- **Signature fields.** *Add a form field: signature* places an empty signature field: a
  place somebody signs with a certificate. It is at least 24 points a side. `tpdf form`
  makes one with `"kind": "signature"`. `tpdf sign --field NAME` signs such a field, in
  a form tpdf made or any other: the signature goes into that field, and with
  `--visible` it is drawn in the field's rectangle. In the window an empty signature
  field has a *Sign* button over it, and *Sign in the signature field…* signs the first
  empty one: a visible signature is drawn in the field, so nothing is dragged.

- **A key for duplicate.** ⌘D, or Ctrl+D on Windows, copies what is picked, as *Arrange:
  duplicate* does.

- **CI reads what tpdf signs with pyHanko and OpenSSL.** `sign-probe` ran only by hand, so
  the pipelines checked tpdf's signatures with tpdf's own reader. Both workflows now run it
  on the macOS leg for one RSA and one P-256 key; `TPDF_PYHANKO_PYTHON` points the probe at
  an interpreter that already holds pyHanko.
- **`tpdf verify` says what was appended after each signature.** `--json` gives every
  signature an `appendix`: how many objects were added and replaced, what the file calls
  them, how many pages were touched and which of those only list a new signature or
  timestamp field, and whether tpdf could read it at all. It is `null` when nothing was
  appended. A script can now see why `--strict` failed a document whose signatures all
  hold. `info --json` and `sign --json` carry it with their signatures. Plain `verify`
  and `info` print the same as an *Appended* row under the signature, in the properties
  dialog's words.

- **The value of a saved radio button.** The properties panel shows the value a radio
  button already in the file gives its group, and takes a new one. Before, the value
  could be set only until the first save. A value another button of the group has is
  refused.

- **Fields on a turned page.** A field can be placed, moved and resized on a page the
  document turns, in the window and with `tpdf form`, and on a page you have turned
  yourself. Its text reads upright as the page is displayed. Before, the save and
  `tpdf form` refused it.

### Changed

- **A field's own text size is used.** A form made elsewhere that declares a text size
  for a field is answered at that size where the answer fits. Before, every answer was
  drawn at twelve points or less whatever the field declared.

- **A changed field is drawn where it will be.** A saved field that is moved, resized,
  removed or given other properties is drawn that way on the page at once. Before, the
  page kept drawing it where the file has it until the save, under the rectangle that
  showed where it would go. A change the save would refuse is still drawn where the
  file has the field.

- **New choices and a new alignment are offered at once.** After you change a saved
  dropdown's choices or a field's alignment in the properties panel, the box you fill
  it in shows them. Before, it kept the file's until the save. What was chosen stays
  chosen where the new choices still have it. A choice the file does not have yet is
  listed and can be chosen after the save.

- **What the command-line tool says when the source changes.** A command that finds its
  source changed while it was writing now says so and adds "no output was published".
  The sentence about edits that are "still here" is gone: it was written for the window.
  `tpdf fill` says a copy "was not written" where it said "was removed".

- **The release script checks the dependency audit.** `scripts/publish_release.py`
  refuses to publish when the audit run for the tag's commit is missing, unfinished or
  failed. `BUILD.md` leads its release section with the twelve steps as one list, and
  the per-feature verification records moved to `docs/VERIFICATION.md`.

### Fixed

- **An answer in a field that says it is turned was written on its side.** A form made
  for a page displayed a quarter or a half turn round declares that turn on each field.
  tpdf ignored it, laid the answer out for the wrong side of the rectangle and drew it
  lying down. The answer is now drawn the way the field is read.

- **A redaction could leave the removed text in the file.** On a page whose content is
  stored as several streams, redacting text or a drawing wrote the old streams out
  beside the page that no longer drew them, and the check could still say verified.
  Every redaction now writes only what the document still uses, and a page whose
  content cannot be replaced is refused.

- **A copy of a removed line in a note or bookmark could be missed.** The check after a
  redaction compared text as bytes, so a copy stored as UTF-16 or with an accented
  letter read as clean. It is now found and reported.

- **A redaction was reported clean over a script the check had not shown it can read.**
  The check proves the recogniser reads a control word on the page. A Latin control
  said nothing about Chinese, Japanese, Korean, Arabic, Thai, Devanagari or Hebrew
  left in the region. The result is now *not verified* unless the control word is
  written in every script the region held. On macOS the check also asks the recogniser
  to detect the language, which reads Chinese, Japanese, Korean and Thai.

- **Redacting beside a removed or added form field failed at the black fill.** The fill
  asked for the field change a second time and was refused after the content had gone.

- **A page whose content cannot be read to its end is no longer redacted in part.**
  Removing something from such a page could drop everything after the unreadable
  point. The redaction is now refused and nothing is written.

- **A form field renamed to a name outside ASCII** was stored so that every reader,
  tpdf included, showed other letters, and `tpdf fill` no longer found it. The name is
  now stored as it was typed.

- **Signing with an answer still being typed.** *Sign document…* chosen from the menu
  while the caret was in a form field, or while a comment was being rewritten, signed
  the file on disk without those words and reported the signature intact. The words
  are now committed first, and the document is then said to need saving.

- **Reload, with a draft open.** A file that changed on disk was reloaded over a form
  answer or a note still being typed when *reload automatically* was chosen, and the
  *Reload* command did the same. tpdf now asks, as it does for any unsaved edit.

- **Redact all matches after a page was moved or deleted.** Matches read while the
  pages changed could be marked on the page that took their place. The command now
  stops and marks nothing.

- **A drawing finished after a page above it was deleted** went onto the page that
  moved up. It stays on the page it was drawn on, and goes with that page if that is
  the one deleted. Picked rectangles follow their page the same way.

- **Field properties after switching tabs.** The panel stayed open and its Save could
  change a field of the other document. It closes with the document.

- **The eraser over a field of the document**, while the fields are being changed,
  removes the field as Delete does. It used to ask for a mark that does not exist.

- **`tpdf fill --force` could lose an existing output.** The filled copy was written
  under the output's name before it was read back, and removed when the read-back
  disagreed. The copy is now staged and checked before it takes the name, as every
  other command does it.

- **`--force` on `fill` and `text -o`** no longer writes through a link or onto a
  directory. `--force` replaces a regular file only.

- **Plain command-line output** no longer passes terminal control characters from a
  document's strings: a title or a field name holding one is printed with U+FFFD in
  its place. `--json` carries the string as it is in the file, escaped.

- **`--help`, `-h` or `--json` given as an option's value** is that value. Before,
  `tpdf redact in.pdf -o out.pdf --text -h` printed the help and redacted nothing.

- **After `--`, `-` names a file** and not standard input. `compress --preview` and
  `edit --plan` refuse the output's own name.

- **Long-term signing asked about a certificate somebody added to the timestamp.** A
  timestamp carries certificates outside its signature. One added on the way, with the
  authority's name and key and addresses of its own, was asked for revocation data and
  written into the document. tpdf now takes no certificate above the authority's from
  outside the chain this computer vouched for, and refuses the signing otherwise.

- **`tpdf verify --strict` passed a document whose pages were rewritten after the
  signature.** It now exits 1 when something appended after the last intact signature
  or document timestamp touches a page or could not be read, and plain `verify` says so
  in a line beginning *After the last signature:*. Validation data and an archive
  timestamp do not count. The *Appended* row in the properties dialog counts a page
  whose content was replaced, where it counted only a page object written again.

- **A signed copy whose timestamp or long-term data did not read back** was reported as
  signed in the window, where the command-line tool refused it. Both now refuse it in
  the same words.

- **A signature naming another certificate than the one it carries** read as intact. It
  now reads as not checked.

- **A malformed range from the worker while adding an archive timestamp** stopped the
  application. It is now a refusal.

- **Text in a LibreOffice document with a table could not be edited.** LibreOffice 26.2
  writes a placement on every table row, a size on every cell, the paragraph style's
  name on a cell's paragraphs, an underline on every link, and nests one run of
  formatted text in another and a picture in its paragraph. Each was refused as
  *unsupported or inconsistent tagged text structure*, and with it every page of the
  document. All are now read. The words of a nested run stay read-only, and so does
  the text of a table that states its own bounds.

- **An error message could be selected and not copied.** ⌘C over selected words of a
  message now puts them on the clipboard.

- **The signing windows were set in a serif font.** *Place signature image*, the
  certificate chooser, the signature appearance and the two signing prompts are now in
  the application's font, like every other window.

- **A scrollbar under *Place signature image* on Windows.** The drawing area was two
  pixels wider than the window that holds it.

- **A smaller copy could garble a picture.** A deflated picture whose predictor is
  declared in an array or by reference was scaled from the wrong samples. Such a
  picture is now left as it is.

- **A crafted Type 1 font** can no longer hold a worker busy by calling a large
  subroutine many times.

- **A print job that fails part-way on Windows** is aborted and no longer left open on
  the spooler.

### Known limits

- Preview draws the text of a field on a turned page small and on its side, where tpdf
  and poppler draw it upright. The answer itself is read correctly there. A turned
  field made by another program has not been compared.

## [26.10.4] - 2026-10-04

### Added

- **Radio buttons.** *Add a form field: radio buttons* asks for the name of the group,
  and each drag then places one more button of it until Escape. The buttons of one name
  are written as one field of which one is chosen, each drawn as a ring that holds a dot
  when it is the one. A button's value starts as `Choice 1`, `Choice 2` and is set in
  its properties; a group's tooltip, required and read-only can be set on any of its
  buttons. A button placed under the name of a group the document already has joins
  that group and leaves its answer. `tpdf form` takes `"kind": "radio"` with the
  group's name and one option, the button's value.
- **Dropdowns.** *Add a form field: dropdown* asks for the choices, typed on one line
  with a semicolon between them, and then for the drag that places it. `tpdf form`
  takes `"kind": "dropdown"` with an `options` list. It is written as a real choice
  field that tpdf, Acrobat and Preview offer as a list, with nothing chosen. A dropdown
  needs at least one choice, and none may be empty or there twice.
- **A field's properties can be set.** Press a field placed in this session, or one of
  the document's own while those are shown for changing, and choose *Form fields:
  properties of the picked field...*. The
  panel sets the tooltip, required and read-only for any field; the most characters and
  the alignment for a text field; the alignment and the choices for a dropdown or a
  list. Alignment and choices change how the field looks, so it is drawn again with its
  answer; a choice that stays keeps its export value, and an answer whose choice is
  gone is cleared. The change is one step of undo and is written by the next save.
- **A field's text is drawn where the document aligns it.** A text or choice field that
  the document centres or aligns right (`/Q`, on the field or on the form) was always
  drawn at the left when tpdf wrote its answer. It is now drawn at its side, and the
  box for typing the answer aligns the same way. The box also shows the field's tooltip
  where it has one.
- **The fields a document already has can be moved, resized, renamed and removed.** Until
  now a field could be changed only before its first save. *Form fields: change the
  document's own fields* shows every field of the open form as a named rectangle: drag
  it to move it, drag its lower right corner to resize it, press it twice to rename it,
  press Delete to remove it, and pick several with Shift to use the *Arrange* commands on them. Each change is
  one step of undo and is written by the next save. A resized text field is drawn again
  at its new size with the answer it holds; a checkbox or a button keeps the appearance
  its author gave it. A removed field leaves the file, its answer with it. A signature
  field is not changed, and a field on a page the document turns can be renamed and
  removed and not moved.
- **Tab moves through a form in reading order.** A form made in tpdf was tabbed through
  in the order its fields were placed, so a field added later was last wherever it
  sat. A save that adds a field now lists that page's fields in rows from the top, each
  from the left, and tells other readers the same (`/Tabs /R`). A page whose fields
  somebody else ordered differently is left as it is, unless *Form fields: tab through
  them in reading order* asks for every page.
- **Several picked rectangles move together, the arrow keys nudge, and fields can be
  duplicated.** Dragging one of several picked fields or boxes moves all of them, and
  the arrow keys move what is picked by a point, or by ten with Shift. *Arrange:
  duplicate* copies each picked form field, box or ellipse beside itself and picks the
  copies; a copied field keeps its size and properties and takes the next free name,
  and a copied radio button stays in its group. Each is one step of undo and nothing
  leaves the page.
- **Placed fields and boxes can be aligned, spaced and sized against each other.** Press
  a form field, a box, an ellipse or a text box to pick it, and press others with Shift
  held to pick several on the same page. A new *Arrange* menu, and the same commands in
  the palette, align their left, right, top or bottom edges or their centres, distribute
  them evenly across or down, give them the same width, height or size, and centre them
  on the page as a block. The first one picked is the one the others follow. An
  arrangement is one step of undo, however many it moved, and nothing is moved off the
  page. On a turned view, left and top are the reader's.

### Changed

- **One press on a form field, a box, an ellipse or a text box picks it, and a second
  press opens its box.** One press used to do both, so the arrow keys went to the name
  box, and a single picked rectangle showed no sign of being picked. It now gets a
  line round it and the corner to resize it by, the arrows move it at once, and Delete
  or Backspace removes what is picked, several as one step of undo. A highlight, a
  note or a drawing opens on one press as before.

### Fixed

- **A form filled in Preview read as partly unanswered.** A checkbox ticked there showed
  as empty in tpdf, and a group of radio buttons answered there could not be read at
  all. Preview writes a button's answer as text where the format has a name, and
  replaces the chosen radio button's two looks with one. tpdf reads both now: the box
  is ticked, and the group shows its answer. Such a group cannot be changed in tpdf,
  because the chosen button can no longer be drawn as not chosen, and tpdf says so.
  Found by having Preview's engine answer a form made in tpdf and reading it back.
- **Printing after changing a field of the document printed the file as it was.** A
  move, rename, removal or change of properties of a field already in the file was not
  counted as a change for printing.
- **Redaction, and every other rewrite, was refused on a document that keeps a font's
  character map uncompressed.** Such a map is a PostScript resource and ends with the
  comment `%%EOF`, which is also how a PDF revision ends. tpdf checks that a file it
  has just written holds exactly one revision, counted those bytes wherever they
  stood, and refused its own output as *"the file has 4 %%EOF markers"*. A revision
  end is now counted where the format puts one: after `startxref` and its offset. On
  59 of the author's documents a redaction of the whole first page is written for all
  59, where it was written for 57. *Document properties* counted the same way and
  showed such a document as having four revisions; it shows one.

## [26.10.3] - 2026-10-03

### Added

- **Redaction takes a picture inside a reusable block.** A page often draws a
  letterhead, a chart or a stamp as one block, and a picture in such a block was
  reported and left. It is now taken out of the block, bytes included, like a picture
  on the page. A block the document draws more than once stays and is reported, as
  before.
- **Redaction takes and cuts drawings inside a reusable block.** A table's borders, a
  chart's axes or a form's boxes are often drawn inside a block, and a region touching
  one was reported and nothing was taken. A drawing the region holds all of is now
  removed, and a straight line or a rectangle that runs on past the region is cut at
  its edge, by the rules that already apply to a drawing on the page. The cut is
  worked out where the page draws the block: under the block's own matrix and the
  line width in force when it is drawn. A block the document draws more than once
  stays and is reported, as before. On 64 of the author's documents the share of
  word-sized regions taken whole went from 82.4% to 91.1%.
- **Redaction takes a picture the document draws in several places off the page you
  marked.** A logo or a background drawn on every page was left where it was and
  reported, so it could not be redacted on any page. Its draw on the marked page is
  now removed. The picture stays in the file and on the other pages, which nobody
  marked, and the review panel and the report's `notes` say so; this is a note beside
  the verdict and not a reason against it. Marked on every page that draws it, the
  picture's bytes leave the file. On 64 of the author's documents the share of
  word-sized regions taken whole went from 70.8% to 82.4%.
- **Form fields can be placed in the window.** *Add a form field: text*, *text on
  several lines* and *checkbox*, in the Edit menu and the command palette, arm a drag;
  the rectangle you drag becomes a field. Until the document is saved it shows as a
  dashed frame with its name, `Text 1` or `Checkbox 1` to begin with. Press it to rename
  it, drag it to move it, and remove or undo it like any other mark. Saving writes it
  into the document's form, and the window then offers it for filling. Not yet:
  resizing a placed field, and a field on a turned page, which the save refuses.
- **`tpdf form` adds form fields to a document.** `tpdf form letter.pdf -o form.pdf
  --fields fields.json` writes a copy with the text fields (one line or several) and
  checkboxes a JSON list asks for, each with a name, a page and a rectangle, and
  optionally a tooltip, a required mark and a most characters. A document with no form
  gets one; a document with one keeps every field and answer it had. `tpdf fill`, tpdf's
  window and other readers can then fill them. Every field is checked before anything is
  written and all problems are named at once; the copy is opened again and each field
  must read back as asked before it is published. A signed document needs
  `--invalidate-signatures`. Not yet: dropdowns, radio buttons and list boxes, a field
  on a page the document turns, and adding fields in the window. `add_fields()` is the
  same from Python.

- **A launch can reopen every tab, not only the last document.** *At launch: reopen all
  tabs*, in the File menu and the command palette, brings the strip back in the order it
  had, with the tab you were on in front. It is off until you choose it. The other tabs
  open behind the first one, after its first page is on screen. *Reopen the tabs from last
  time* does the same once, whatever the setting, and is how a tab comes back whose file
  was on a drive that was not connected at launch. A tab whose file is gone is left out; a
  document behind a password is not asked for at launch, and is by the one-off command.
  Unsaved edits are not restored. Verified by five launches of the real application
  (`scripts/session_check.py --only tabs`), with the preference off as the control.

- **`tpdf ocr` makes a scanned document searchable.** `tpdf ocr scan.pdf -o searchable.pdf`
  writes a copy in which the pages that had no text can be searched, selected and copied
  from. Each such page is read by the operating system's own text recogniser, Vision on
  macOS and Windows OCR on Windows, in a separate process with no network access, and the
  words are written over the picture as an invisible layer, one box per word. The page looks
  exactly as it did. Pages that already have text are left as they are; `--pages` limits
  which pages are considered and `--language` names the language to expect. The copy is read
  back before it is published, and `--json` reports which pages were read, which were left
  alone and which engine read them. The Python client gains `ocr()`.
- **`tpdf compress` writes a smaller copy, and says first what it would come to.** On its
  own it changes nothing a reader sees: streams are compressed and the copy is written with
  object streams, which saved 3.1% over 65 documents. `--pictures screen`, `balanced` or
  `print` also scales pictures down to 110, 150 or 300 pixels an inch and stores photographs
  as JPEG, which saved 56%, 46% and 35% on the same documents; `--dpi`, `--quality` and
  `--no-jpeg` set each number directly. `--dry-run` reports the size without writing, and
  `--preview` writes a PNG of the part of a page that changes most, before and after at
  200%. A copy that would not be smaller is not written. The Python client gains
  `compress()`.
- **Save a smaller copy**, in the File menu and the command palette, offers the same
  choices in a dialog. Each is listed with the size the copy would have, the selected one
  shows a part of a page as it is and as the copy would draw it, and *Your own numbers*
  sets the resolution and the JPEG quality directly. The open document is not changed.
- **`tpdf images` makes a document from pictures.** `tpdf images front.jpg plan.png -o
  album.pdf` writes one page for each PNG or JPEG file, in order. A page is the picture's
  own size at the resolution its file states; `--paper a4` or `letter` and `--dpi` change
  that. A JPEG goes in as the bytes it is and is turned the way its EXIF orientation says;
  a PNG keeps its transparency. The pictures are decoded in the sandboxed worker. The
  Python client gains `images()`.
- **New document from pictures**, in the File menu and the command palette, does the same
  from the window, with no document open, and opens what it made.
- **`tpdf protect` and `tpdf unprotect` set and remove a document's password.** `tpdf
  protect report.pdf -o locked.pdf --new-password-env NEW` writes a copy encrypted with
  AES-256 that needs the password to open; `tpdf unprotect` writes a copy that opens
  without one, from a document that needed one. Neither password goes on the command
  line. The copy is opened again before it is published, with and without the password.
  A document that opens without a password but carries restrictions keeps them. The
  Python client gains `protect()` and `unprotect()`.
- **Save a copy with a password** and **Save a copy without its password**, in the File
  menu and the command palette, do the same from the window. The new password is typed
  twice, and the dialog says when it holds a character Preview on macOS does not accept.
  Unsaved changes go into the copy; the open document is not changed.
- **Recognise text and save as**, in the File menu and the command palette, does the same
  from the window. It asks for a name, shows which page is being read with a Stop button
  beside it, reads the copy back before giving it that name, and opens it, so a search works
  as soon as it is done. A document with unsaved changes is asked to be saved first, and a
  signed one is asked about before its signatures are invalidated.

### Changed

- **A redaction removes a drawing that lies wholly inside the region.** A signature, a logo
  or text set as outlines under a marked region used to be left in the file and reported.
  It is now taken out of the page's content, outline included, by *Redact and save as*,
  *Redact and save* and `tpdf redact`; the review panel says "Also removes a drawing inside
  it" before anything is written, and the tool's report gains `path_removals`. A drawing
  that reaches beyond the region is still left and reported, so a rule or a table border is
  not stripped from parts of the page nobody marked. So is one that also clips what follows.
- **A redaction cuts a straight line or a rectangle at the region's edge.** A rule under a
  line of text, a table border or a shaded cell that runs on past a marked region used to be
  left whole and reported, which made the result *not verified*. The part inside the region
  is now removed and the part outside is drawn as it was, by the same operator. The review
  panel says "Cuts a line at its edge" and the tool's report gains `path_cuts`. On 64
  documents and 4,616 sampled regions, the regions reporting a drawing left behind fell from
  743 to 141. Still left and reported: a curve, a dashed or hairline rule, a shape filled and
  outlined at once, a line the region covers only part of the thickness of, and anything
  drawn under a skew.
- **A redaction over a drawing or a picture with no text can be verified.** The read-back
  check used to need removed text to size itself and reported such a region as not verified.
  It now sizes itself from the smallest print left on the page, and the result says so:
  "Note: page 1: the marked areas held no text, so the check was sized from the smallest
  print left on the page: nothing 8.7 pt or larger is readable there." `tpdf redact` reports
  the same sentences under `notes`.

### Fixed

- **Redaction was refused outright on many ordinary documents.** A page can keep the
  list of what it draws inside itself or as a separate object, and tpdf read only the
  first. On a page of the second kind, a region that touched a picture or text inside a
  reusable block ended in *the page draws 0 image(s) and PDFium reported 2*, and nothing
  was written. On 59 of the author's documents, 22 keep their resources that way, and a
  redaction of the whole first page was refused on 28. It is written on 57 now, and the
  pictures removed went from 30 to 126. The two left are refused for another reason.
- **A picture several pages draw from one shared list is now recognised as shared.** One
  entry in a list every page reads counted as one use, however many pages drew it. Such
  a picture keeps its name in the list until no page draws it; removing the name with the
  first draw would have removed the picture from pages nobody marked. On the same documents, the other
  pages of all 57 redacted files render exactly as before, 119 pages compared.
- **A text field between 14 and 16.4 points high could not be filled.** tpdf chose a
  type size from the field's inset alone, and in that band one line of it then did not
  fit, so the answer was refused with *does not fit visibly in this field*. The size is
  now also held to what one line needs. Found by filling a field placed in the window.
- **On Windows a redaction was often reported "not verified" when nothing was wrong.**
  The check renders a word left on the page beside the redacted area and requires the
  recogniser to read it back; that word was rendered 16 pixels tall, which
  `Windows.Media.Ocr` reads or not depending on where it falls in the image. On one test
  page 10 of 16 redactions came back unverified for that reason, empty regions among
  them. The word is now rendered 32 pixels tall on Windows, where 24 of 24 verified.
  The smallest print the check can vouch for on Windows is 4 pt, where it is 2 pt on
  macOS. Nothing was reported clean that was not; the fault was in the other direction.
  Found by a red Windows run after the push; `scripts/run_on_windows.py` now runs the
  command-line suite on a Windows machine over SSH before one.

- **An encrypted document that tpdf had rewritten showed blank pages in Preview.** Since
  26.8.12, saving a password-protected document after deleting, moving or editing anything
  kept its password, and Preview on macOS then accepted that password and drew nothing.
  The library that writes the encryption left the key length out of each crypt filter;
  `qpdf` and PDFium assume it, and CoreGraphics does not. tpdf now writes it, in a save,
  a merge and an image-only redaction. A file written by an earlier version is repaired
  by opening it and choosing *Save a copy*.

## [26.10.2] - 2026-10-02

### Added

- **A signature card shows its PAdES level on its face**, after the verdicts, so the level
  can be read without opening the card.
- **Make tpdf the default PDF app.** A command in the palette and the application menu.
  On macOS it makes tpdf the application that opens PDFs and reads the setting back; on
  Windows, where only the user may choose, it opens Settings at Default apps. tpdf does not
  check at start whether it is the default and never asks.
- **A signature's PAdES level is named.** Document properties show a `PAdES level` row
  under Format, and `verify` and `info` print it: `B-B`, `B-T`, `B-LT` or `B-LTA`, with the
  parts that make it up. The JSON reports gain `pades_level` and `pades`. The level is read
  from what the document carries and tpdf already checked: the signature holds, a timestamp
  is attested, the document's own revocation data answers `good` for every certificate, and
  a later document timestamp seals that. It is never rounded up, and every answer ends
  "Conformance to the standard is not tested", because this is not a validator's verdict.
  Shown for CAdES signatures only (`ETSI.CAdES.detached`). This was the last open point of
  issue 1.
- **`tpdf search` says where each match is, and can mark them.** Each match in `--json`
  carries `rects`. `--annotate highlight|underline|strikeout|squiggly` prints an edit plan
  with one mark per match, so `tpdf search a.pdf --text X --annotate highlight | tpdf edit
  a.pdf --plan - -o marked.pdf` highlights every X. The Python client has `mark_matches()`.
- **The reading commands take a document from a pipe.** `info`, `verify`, `text`, `search`
  and `fields` read standard input when the document is `-`.
- **Shell completion.** `tpdf completions bash|zsh|fish|powershell` prints a completion
  script, generated from the same registry `help` prints, so it cannot fall behind it.
- **`tpdf-cli` is the tool's name on macOS too.** *Install command-line tool…* now links
  both `/usr/local/bin/tpdf` and `/usr/local/bin/tpdf-cli`, so a script written for
  Windows, where the tool can only be `tpdf-cli`, runs unchanged. Choose the menu item once
  more on an existing installation to add the second name.

- **`tpdf search` says where a document mentions something.** `tpdf search *.pdf --text
  "North Pier"` prints one line per match with the words around it, as `file:page: text`,
  and `--json` gives the same as data. It takes `redact`'s `--text`, `--pattern`,
  `--case-sensitive` and `--pages`, and finds exactly what `redact` would remove, so a line
  can be tried before it is run; `--whole-word` is the find bar's switch. It exits 1 when
  nothing matched, and names every page that has no text to search, because a scan cannot
  match and silence would read as "not in there". The Python client has `search()`.
- **Each command explains itself.** `tpdf help redact` and `tpdf redact --help` print that
  command's summary and options alone; `--help` after a command used to be refused as an
  option it does not have. A mistyped command is answered with the nearest one: `tpdf verfy`
  asks "did you mean `verify`?". The Python client's `help()` takes a command name.
- **The Python client's reports are typed.** `tpdf.reports` describes every JSON report as
  a `TypedDict`, so an editor completes `report["files"][0]["matches"]` and a type checker
  catches a misspelt key. A test holds the types against the committed samples both ways.

- **Right-clicking a tab offers "Copy file name".** The menu could only copy the full
  path. The new entry copies the name alone, `report.pdf`, and sits below "Copy file path".

### Changed

- **`scripts/screenshots.py` runs on Windows as well as macOS.** The same command, with
  `--out`, photographs the Windows build's window. Its first run there found the wrapped
  menu item listed under Fixed.
- **The window has one row less, and its common buttons are icons.** Open, the
  sidebar toggle, Save, Print, Find, Undo, Redo, the page arrows and the tab
  close are drawn as icons with a tooltip and an accessible name each; the tool
  row keeps its words and gains an icon beside each. The six sidebar tabs are
  six icons in one row where they were words in two. The colour and width
  controls no longer hold a row of their own: they sit in the armed tool's
  status row, shown only for a tool that uses them, and a highlight's colour is
  chosen in the Highlight menu, which stays open while it is picked. Save a
  copy left the top row and remains in the Document menu. The icons are
  Lucide's (ISC), vendored under `vendor/icons/` and listed in the notices.

- **A document timestamp is no longer shown as a second signature.** The archive timestamp
  that `--long-term` adds was headed `Signature — Signature2`, which read as a second party
  having signed. Document properties now head it `Document timestamp — Signature2`, and
  `verify` and `info` print `Document timestamp Signature2` and count it apart:
  `1 signature and 1 document timestamp`. Its certificate belongs to the timestamp authority,
  so its standing is the `Timestamp authority` row, in that row's words, once; the `Trust`
  row that called the authority "the signer" and "the person the certificate names" is gone
  for it. In `--json`, `trust.sentence` of an entry with `document_timestamp: true` is the
  authority's sentence. (#1)
- **"1 page was rewritten" now says why, when the reason is a signature or timestamp field.**
  A field has to be listed in a page's annotations, so signing or timestamping rewrites that
  page object without changing the page. The `Appended` row then reads
  `a timestamp field was added to page 1's annotations (the page's content is unchanged)`.
  tpdf says so only when the page object differs in its annotation list alone, the list only
  gained signature fields, and the page's content stream is the same in both revisions. Any
  other rewritten page keeps the old wording, so the two cases stay apart. (#1)
- **Several signatures are shown as cards.** With more than one signature field, document
  properties opens on a line that counts them and one closed card for each, showing whose
  certificate it is and its verdicts — `Jane Example · intact · trusted`. A card opens to the
  full rows. A document with one signature looks as before.

### Fixed

- **The fish completion script completes what it should.** Run in fish 4.9 for the first
  time: descriptions had lost their apostrophes, file names were offered where a command
  belongs, and `tpdf help ` completed file names instead of commands. All three are fixed.
- **Uninstalling the command-line tool names both links it removes**, `/usr/local/bin/tpdf`
  and `/usr/local/bin/tpdf-cli`. The message named only the first.
- **Extracting, splitting or deleting pages leaves the removed pages' pictures out of the
  file.** Some producers keep every page's pictures in one list that all pages point to. The
  removed pages were gone, but their pictures stayed in the written file, readable with a
  standard tool and counted in its size: two pages extracted from a five-page, 1,024 KB
  document came to 1,018 KB. tpdf now drops a picture no remaining page draws and a font no
  remaining page sets text in, and the same extract is 856 KB. The rest is a background and two fonts that every page uses. A page
  whose content tpdf cannot read completely keeps everything, as before.
- **A long item in a scrolling toolbar menu no longer prints over the next one.** On Windows,
  at a window width near 1,000 pixels, the More menu scrolls and its scrollbar takes room, so
  "Rotate page counterclockwise" wraps to two lines; the menu squeezed it back to one line's
  height and the second line lay on "Crop by dragging". Menu items now keep their own height,
  and the menu's scrollbar is the thin one. Found by photographing the Windows build.
- **A toolbar menu no longer opens outside the window.** At a window width near 1,000
  pixels the More button wraps to the start of a second row, and its menu opened to the left
  of the window with only the last letters of each item showing. The Redact menu at the end
  of the row could run off the right the same way. An open menu is now measured and moved
  inside the window. Found by photographing the narrow layouts: `scripts/screenshots.py`
  gained `--size WxH` and `--more`, which adds the find bar, an armed tool, the open menus,
  the text editor and a failure message to the pictures.
- **"Cannot edit this text" no longer says "Error:" twice.** The message read "Cannot edit
  this text: Error: Finish or remove pending redactions…".

- **A failure message is readable in a dark window.** The red was one fixed colour, at
  3.4 to 1 against a dark background; it is now a lighter red there. Found by looking:
  `scripts/screenshots.py --dark` takes the README's pictures with the window forced dark,
  whatever the system is set to (`TPDF_THEME=dark` does the forcing).

- **Holding the mouse button with the comment tool no longer draws a rectangle.** The bubble
  preview vanished on the press and a dashed box stretched to the pointer, as if a region were
  being dragged out; on release the comment landed at the press anyway. The bubble preview now
  follows the pointer while the button is held, the comment is dropped where the button is
  released, and no box is drawn.
- **A highlight you have just made no longer fades the words under it.** Until the file was
  saved and reopened, a new highlight was drawn as a nearly opaque yellow block and the text
  under it showed through faintly. It is now blended with the page, so the words stay dark, as
  they do in the saved file. Search matches and the selection are blended the same way. With
  inverted page colours the old drawing is kept, because blending onto a dark page would hide
  the highlight.

## [26.10.1] - 2026-10-01

### Added

- **`tpdf sign --identity` takes the SHA-1 thumbprint Windows shows.** A
  certificate could be named by its subject or by its SHA-256, and no Windows tool
  prints a certificate's SHA-256. `--identity` now also takes the 40-digit SHA-1
  thumbprint that `certmgr` and `Get-ChildItem Cert:` show, in capitals or not.
  `tpdf identities` prints it under each certificate, and its JSON carries it as
  `sha1`, as does the `identity` in the `sign` report.

- **The Windows installer puts `tpdf-cli` on your `PATH`.** The command-line
  tool was installed beside tpdf and had to be called by its full path until you
  added the folder yourself. The `-setup.exe` installer now adds it to your own
  `PATH` and the uninstaller removes it. **Install command-line tool…** does the
  same on Windows, which covers the `.msi` installer, and `tpdf-cli path --add`,
  `--remove` and `tpdf-cli path` do it from a terminal. No administrator is
  needed, and the other entries of your `PATH` are not changed.

- **`tpdf sign --text` draws your own wording in a visible signature.** The
  lines of a visible signature were fixed: *Digitally signed by*, the name and
  the date, each of which could only be switched off. `--text` draws the lines
  you give instead. `{name}`, `{date}`, `{reason}` and `{location}` are filled
  in, `\n` starts a new line, and `--text` may be given more than once. A reason
  or location is still written into the signature, and is drawn only where the
  text asks for it. The text is drawn in Helvetica and is limited to Latin-1
  characters.

- **An invisible signature can carry a reason and a location, and any signature
  a contact.** `tpdf sign --reason` and `--location` were refused without
  `--visible`. They are now written into an invisible signature too.
  `--contact` is new: it writes how to reach the signer into the signature and is
  never drawn.

- **`tpdf sign --anchor` places a visible signature beside text on the page.**
  A visible signature needed a rectangle measured by hand. `--anchor TEXT --size
  w,h` puts the signature's top-left corner at the top-left corner of that text,
  moved by `--offset dx,dy`. Text that is on the page more than once is refused
  unless `--anchor-match N` says which, and text that is not there ends the
  command before any certificate is asked for.

- **`tpdf sign --json` says where a visible signature was drawn.** The report's
  new `appearance` gives the page, the rectangle, the image's rectangle, the type
  size, and each line's text, box and baseline, in the space `--rect` is given
  in. A script can check that a signature sits where it was meant to without
  rendering the page. It is `null` for an invisible signature.

- **`tpdf sign --date-format` chooses how the date is written.** `YYYY`, `MM`,
  `DD`, `HH`, `mm` and `ss` are replaced, so `DD.MM.YYYY` writes `01.10.2026`.
  It applies to the standard date line and to `{date}` in a text. The time is
  UTC.

## [26.10.0] - 2026-10-01

### Added

- **tpdf notices when another program rewrites the open file.** Until now a file
  replaced on disk kept showing its old pages, and the first sign was a refused
  save. tpdf now checks once a second while its window is visible and, by
  default, says the file changed and offers *Reload from disk*. Three commands in
  the File menu and the command palette choose what happens: *When the file
  changes on disk: ask before reloading*, *…: reload automatically*, and
  *…: do nothing*. The choice is remembered. Automatic reload keeps the page and
  zoom, waits until the file has stopped changing, and never discards unsaved
  edits: with edits pending it asks, and offers *Save a copy* first. A file whose
  timestamp moved while its contents stayed the same is not reported.

- **`tpdf edit` can set a replacement in a fallback font.** A `replace_text`
  operation takes an optional `font`. `"auto"` keeps the document's font and uses
  Noto Sans for characters it lacks or when the font does not permit editing,
  which is what the editor does by default; the six Noto values name a font
  outright. Until now the command line refused such an edit, for example on the
  IRS W-9, while the editor made it. Without `font` a plan behaves as before,
  and a refusal that a fallback font would answer now says to add it. The report
  says which font each such replacement was set in: a `fonts` list in the JSON
  and an `operation 2: set in Noto Sans` line in the plain output.

- **`tpdf sign --image <file>` draws a signature image from a file.** A visible
  signature could only draw the image saved in the application, so a script could
  not pass a company stamp and the result depended on what each computer had
  saved. `--image` takes a PNG or JPEG for that signature only; the saved image is
  neither read nor changed. A file that is missing or is not a usable image ends
  the command before any certificate or key is asked for. `--image` with
  `--no-image` is refused. In the Python client it is `image=`.
- **`tpdf sign --hide reason,location` writes a reason or location without
  drawing it.** Both are still drawn unless `--hide` names them, so existing
  command lines draw what they drew. With an image-only appearance
  (`--image stamp.png --lines ""`) this keeps text off the stamp. In the Python
  client it is `hide=`.

### Changed

- **Text on a page with symbol-font list bullets can be edited.** A page was
  refused for text editing when a bullet's font gave the bullet no readable
  character, which is how Adobe InDesign writes Wingdings bullets. The bullet
  now stays as it is, read-only, and the text beside it is editable. In the
  passport application guide used as a test document this takes 10 more of its
  16 pages from refused to editable.
- **Text with curly double quotes, bullets and em dashes can be edited in more
  documents.** Pages whose text used those characters in a Type 1C (CFF) font
  without a character map were refused, which covered most of the IRS W-9. They
  are now read and written like the single quotes and the en dash already were.
  Where the document's font does not permit editing, as on the W-9, new text is
  set in Noto Sans.
- **Pages with artwork placed in InDesign are no longer refused for it.** InDesign
  and Illustrator mark a logo or drawing placed from another file, and tpdf read
  that mark as an unsupported text annotation and refused the whole page. The
  mark is now accepted. Text inside the placed artwork stays read-only; the rest
  of the page is editable, unless the artwork's own shapes are refused.
- **Centred text can be edited, and stays centred.** A centred heading, such as
  a slide title exported from PowerPoint, was read-only, because a replacement
  written from the old left edge would no longer be centred. tpdf now moves the
  start of the line by half the change in width, so the edited title keeps its
  middle. This applies to a centred line that has no other text on it; a line
  shared with other text, and right-aligned or justified text, stay read-only.
  In `tpdf edit`, such an operation needs a `font`.
- **The first page of the IRS W-9 and W-4 can be edited.** Acrobat and
  LiveCycle leave content behind when an element is removed from a tagged
  document's structure: the content keeps its mark, and the structure has an
  empty entry for it. tpdf accepted that only when the content was marked as an
  artifact and refused the whole page otherwise. Such content is now kept
  read-only, and the rest of the page is editable.

### Fixed

- **Windows: the command-line tool's location is shown as a path you can use.**
  *Install command-line tool…* showed the folder as `\\?\C:\Users\...`, a form
  the PATH editor and a command prompt do not accept. It now shows
  `C:\Users\...`.

## [26.9.24] - 2026-09-30

### Added

- **Edited text can use the document's own font when it is installed.** When
  new text needs a character the PDF's embedded copy of its font leaves out,
  automatic font mode now looks for the same font installed on this computer
  and uses it if it matches the document's copy, before falling back to Noto
  Sans. The preview names the font and marks it *(installed)*, or says why an
  installed copy was not used. Only part of the font is embedded, and only
  fonts whose licence permits editing and subsetting are used. On a computer
  without the font, the same edit uses Noto Sans. Fonts with PostScript (CFF)
  outlines, common among Adobe's OpenType fonts, are used too, and text saved
  in one can be edited again.
- **Text in PowerPoint exports can be edited.** Slides and factsheets saved as
  PDF from PowerPoint for Microsoft 365 used to offer no text at all. Their
  paragraphs and table cells are now editable, and the words a screen reader or
  search reads for them are updated with each edit. Link text, pictures and
  gradients are kept as they are. On a six-page EC factsheet every page now
  offers its text.

### Changed

- **Colour choices show the colour.** The toolbar's colour group draws a swatch
  beside each name and on the group's button, which marks the current one, and
  *Default* shows the yellow used for highlights and comments beside the red
  used for drawing marks.
- **US or British spelling follows the system language.** English with a
  British, Irish, Australian, New Zealand, Canadian, South African, Indian or
  Singaporean region shows "Colour"; any other English, or a language tpdf does
  not offer, shows "Color". Only these words change; command names used by
  scripts and saved settings stay the same. The choice is read at startup.

### Fixed

- **A letter missing from a document's embedded font no longer stops the
  preview.** Automatic font mode now falls back as intended when the embedded
  copy of a simple font lacks a Latin letter, instead of reporting that the
  font has no glyph for it.

## [26.9.23] - 2026-09-29

### Added

- **More document workflows from scripts.** The CLI can merge, extract, split,
  rotate and crop pages, inspect comments and editable text runs, apply ordered
  JSON edit plans, and render a page to PNG without opening a window. Edit plans
  cover page changes, annotations, comment changes and supported text replacements.
  Page-operation outputs are checked in fresh workers before publication.
  Rewriting signed documents requires explicit consent; cropping is not redaction.
- **A Python API for the CLI.** The `tpdf-client` package in `api/python` provides
  typed helpers for every CLI command, parsed JSON results, structured errors,
  deadlines and process cleanup. Form answers, edit plans and redaction rectangles
  can pass through stdin; passwords stay out of command-line arguments. The client
  is installed from the repository and requires the bundled command-line tool.
- **Machine-readable command discovery and results.** `help --json` lists
  commands and accepted arguments; results use versioned JSON and documented
  exit codes. Filenames starting with a dash can follow `--`.
  Signature reports identify document
  timestamps separately from ordinary signatures.

### Fixed

- **Reliable macOS worker startup.** Reusing a low file-descriptor number while
  preparing a child could replace its handover socket or another mapping. All
  temporary descriptors now sit above the destination numbers, with regression
  tests that reproduce the previous failure.
- **Document properties heading stays above scrolling row labels.**

### Validation

- Windows trust checks now compare the production low-integrity worker with
  uncontained controls. Real OS-key signing workflows ran on macOS and Windows;
  isolated private-CA tests cover timestamps, OCSP, CRLs and archive timestamps
  without installing a trusted root. Independent readers check signed outputs
  and reject tampered copies. Commercial certificate and hardware-token coverage
  remains limited.
- Release builds test the installed Python client against both packages on each
  platform, including a missing-engine negative control. Publication requires
  both packaged CLI/API checks to pass on the exact tagged commit.
- Updated `tokio-rustls` to 0.26.6 while preserving the Windows dependency graph.

## [26.9.22] - 2026-09-28

### Added

- **Keep a signature verifiable after its certificates expire.** When you sign
  with a timestamp you can now also tick *Keep it verifiable after the
  certificates expire* (or give `tpdf sign` `--long-term`). tpdf then asks the
  certificate authorities whether your certificate, the timestamp authority's
  and the ones above them have been revoked, checks every answer, and adds the
  answers and the certificates to the signed document (PAdES B-LT) — so the
  signature can still be checked once the certificates have expired and the
  authorities no longer answer. The properties dialog and `tpdf verify` then read
  the revocation of the signer and of the timestamp authority as checked from the
  document. It is unticked until you tick it, and remembered. Each request tells
  a certificate authority that one of its certificates is being used now; it is
  made only when you ask for this. If the data cannot be had, or does not check
  out, nothing is written: you can try again, or sign without it and keep the
  timestamp, and your key is not asked for again. A certificate its authority
  says is revoked is refused outright. A certificate that says nowhere where its
  revocation data is published — a self-made one, say — cannot have it, and the
  message says so; the timestamp alone still works with it. Nothing is asked
  unless this computer trusts the timestamp authority, because the addresses
  asked come from its certificates: a timestamp somebody on the network swapped
  for one from an authority of their own is refused before any request is made.
  `tpdf sign --long-term` exits 4 rather than 3 when tpdf's own worker fails
  while adding the data.
- **A timestamp when you sign.** *Sign document…* can now ask a timestamp
  authority to confirm when the signature was made — DigiCert, Sectigo,
  GlobalSign, or another address you give — and `tpdf sign` does the same with
  `--timestamp`. Nothing is chosen until you choose it, and the window remembers
  your choice. tpdf sends the authority a hash of the new signature and a random
  number, nothing of the document, and checks the answer before anything is
  written: its own signature, that it is a timestamp of this signature, and that
  it answers this request. If none that checks out comes back, nothing is
  written; in the window you can try again or sign without a timestamp, and
  neither asks for your key a second time. The message after signing says when
  the timestamp says the signature existed, and whether this computer trusts the
  authority. This is the only request tpdf makes besides the update check, and it
  is made only when you ask for a timestamp.
- **Timestamps on signatures are checked.** A signature carrying a timestamp
  from a timestamp authority used to show that time with the note that tpdf
  does not check it. The properties dialog and `tpdf verify` now say whether
  the timestamp's own signature holds, whether it really is a timestamp of
  this signature, and whether this computer trusts the authority that made
  it for timestamping. The time is shown as attested only when the timestamp
  checks out; a timestamp that does not is shown with the time it states and
  the reason it is not believed. A document timestamp — a signature field that
  is only a timestamp of the document — is checked the same way instead of
  being reported as a format tpdf does not check. `tpdf verify --json` and
  `tpdf info --json` carry the result as a new `timestamp` key on each
  signature.
- **Revocation, from what the document carries.** A document signed for
  long-term validation carries the certificates, OCSP responses and revocation
  lists its signatures were checked against. tpdf now reads them and says, for
  the signer and for a timestamp authority, whether they show the certificate
  revoked — checking that each answer is signed by the certificate's issuer, or
  by a responder the issuer authorised, that it is about this certificate, and
  that it is recent enough for the moment in question. tpdf never goes online
  for this: a document that carries no revocation data — most of them — is
  shown as not checked for revocation, in those words, and never as fine.
- **A timestamped signature is judged at the time it was made.** When a
  signature's timestamp checks out and this computer trusts the authority that
  made it, the signer's certificate is judged at the time the timestamp gives,
  so a certificate that has run out since, or been revoked since, no longer
  makes an old signature look doubtful. The properties dialog and `tpdf verify`
  say which time was used and whose clock it is, once and next to the answer
  it belongs to — *not trusted, judged at …, the time the timestamp attests —*
  followed by the reason — rather than after the reason, where it read as part
  of it. `tpdf verify --strict` now also fails a
  signature whose certificate the document shows revoked before that time, and
  still passes one carrying no revocation data. The JSON gains `revocation` on
  each signature and each timestamp, and `attested_at` on each trust answer.
- **Signatures stay checkable after the timestamp authority's certificate
  expires.** *Keep it verifiable after the certificates expire* (and `tpdf sign
  --long-term`) now ends with an archive timestamp: after the revocation data
  is added, the same timestamp authority is asked once more, for a timestamp
  over the whole document (PAdES B-LTA). When you open such a document years
  later, after the authority's own certificate has run out, tpdf judges that
  authority at the time the archive timestamp attests, so the signature's time
  still counts. If the archive timestamp cannot be had, nothing is written, and
  you can try again or sign without the long-term data. The message after
  signing names the archive timestamp on its own, not as an earlier signature.
- **The certificates above the signer's are checked too.** An issuing
  authority whose own certificate has been revoked vouches for nothing it
  issued, so a signature under it is no better than one whose own certificate
  was revoked. From the same data the document carries, and at the same time,
  tpdf now checks every certificate from the signer's — and a timestamp
  authority's — up to its root. When there is one above the signer's, the
  properties dialog shows a *Chain revocation* row naming the certificate that
  decides it; a certificate above the signer's the document says nothing about
  is shown as not checked, never as fine. `tpdf verify --strict` fails a
  signature whose issuing certificate the document shows revoked before the
  signature was made, and a timestamp whose authority's issuing certificate is
  shown revoked no longer vouches for when a signature was made. The JSON gains
  `revocation_chain` on each signature and each timestamp.

### Fixed

- **A timestamp stating fractions of a second is read.** A timestamp whose time
  included milliseconds, which the standard allows, was not read at all, and the
  signature was shown as if nobody had timestamped it.
- **`tpdf` JSON reads correctly in PowerShell.** A script that captured
  `tpdf-cli ... --json` in PowerShell got `PrÃ¼fung.pdf` back for a file
  called `Prüfung.pdf`, because PowerShell decodes a program's output through
  the console's code page. The JSON is now plain ASCII, with every other
  character written as an escape that any JSON reader turns back into the
  same text.

## [26.9.21] - 2026-09-27

### Added

- **Sign and verify from a terminal.** `tpdf sign`, `tpdf verify` and
  `tpdf identities` do what *Sign document…* and *Document properties* do, for
  scripts and batches: sign a PDF with a certificate from your keychain or
  certificate store, invisibly or drawn on a page, say whether each signature
  in a set of files is intact and whether this computer trusts its signer, and
  list which of your certificates can sign. The key never leaves the operating
  system, which asks you before the tool may use it; the document is read only
  by the same sandboxed workers the application uses; and every signed copy is
  read back and checked before the command says it worked. `--json` gives a
  stable, documented output and the exit codes are fixed, so a script can
  branch on them. On macOS, *Install command-line tool…* in the tpdf menu puts
  `tpdf` on your path; on Windows the installer puts `tpdf-cli.exe` beside
  `tpdf.exe`. See the README's *Command-line tool* section.

  `tpdf info` describes documents as the properties dialog does — pages and
  their sizes, metadata, encryption, tagging, the conformance a document
  claims, attachments, its form and its signatures — and `tpdf text` prints
  a document's text in the order it is read, which is the viewer's order: the
  document's own tags where they cover the page, and otherwise one column
  after the other rather than across them. Both take a password-protected
  document's password from an environment variable, never from the command
  line. `tpdf verify` now reports such a document as *locked*, as its
  documentation always said, where it used to call it *refused*.

  `tpdf fields` lists a document's form fields by the full names a script
  uses, with each one's kind, current value and options, and says which cannot
  be filled and why. `tpdf fill` fills a form from a JSON file of names and
  answers (or from standard input) into a new file: every answer is checked
  first by the same rules the window applies to a typed one, every problem is
  reported at once, and a single problem means nothing is written. The copy is
  written by the application's own save, with a visible appearance for every
  answer, and read back before the command says it worked. A signed document
  is refused, because filling rewrites it and would break its signatures: fill
  the form first, then sign the filled copy with `tpdf sign`.

  In the window, a field that cannot be filled now says which kind it is —
  password, file-select, comb or rich-text — where it used to name all four.

  `tpdf redact` removes text from a document into a new file, the way *Redact
  and save as…* does: by words (`--text`), by a regular expression such as an
  e-mail address or an IBAN (`--pattern`), or by rectangles on the page
  (`--regions`), any of them as often as needed. What it finds is what the
  viewer's *Find* finds, and it is marked as *Mark all matches for redaction*
  marks it. The copy is then read back — searched for what was removed and for
  every query again, and each removed area read by the system's text
  recogniser — before the black boxes are drawn, and the command says
  *verified* only when every one of those checks proved the copy clean. When
  one could not, the copy is still written, the exit code is 1 and every reason
  is listed, in the same words the window uses. `--dry-run` says what would be
  removed, page by page, without writing anything. A signed document is refused
  unless `--invalidate-signatures` is given, and a document with an XFA form is
  refused as the window refuses it.

- **A page with a letter outside Latin in its fonts can now be edited.** A
  document that names Cyrillic or other non-Latin letters in the encoding of
  its fonts, as a brochure with a Russian edition does, used to be refused on
  every such page. Those letters are now kept exactly as they are, and the
  Latin text around them can be edited. In the 31-file public sample, 31 more
  pages can be edited and about 700 more edits of +25% are accepted; no edit
  that was accepted before is refused.
- **A paragraph can wrap on a page that is full to its foot.** A wrap moves
  the paragraphs below it down and keeps a blank line between each of them,
  so on a full page there was nowhere for the new line to go and the edit was
  refused. When that happens now, the breaks below give up half of their
  blank line each instead. Pages with room to spare look exactly as before.
  In the 31-file public sample about 860 more edits of +25% are accepted.
- **Underlined text can move when a paragraph wraps.** Word draws an
  underline as a separate line under the words, and a wrap refused to move a
  line with one, since the underline would have stayed behind. The underline
  now moves with its line. In the 31-file public sample about 780 more edits
  of +25% are accepted, most of them above underlined headings in council
  agendas and minutes.
- **Document properties now say whether each digital signature is intact.**
  tpdf checks that the bytes a signature covers have not changed since it was
  made, and that the signature matches the key in its certificate. Each
  signature reads *intact*, *altered*, *broken*, *unchanged under SHA-1 only*
  (SHA-1 no longer proves a document is the one signed), or *not checked*,
  with the reason. It does not check who holds the key: a certificate anybody
  can make for themselves passes the same check, and the dialog says so
  beside every answer. RSA, RSA-PSS and ECDSA over P-256 and P-384 are
  checked.
- **Sign a document with a certificate you already have.** *Sign document…*
  in the File menu lists the certificates in your macOS keychain or Windows
  certificate store that can sign, and writes a signed copy beside the
  original, which is left unchanged. The key never leaves the operating
  system: macOS or Windows makes the signature, and any PIN or access prompt
  is theirs, so smart cards and tokens work through their own drivers. The
  signature is added as a new revision, so signatures already in the
  document stay intact, and the new file is read back and every signature in
  it checked before you are told it worked. The signature carries no
  timestamp: its time is your computer's clock. Save your
  edits first; encrypted documents, and documents certified against any
  change, cannot be signed yet. A certificate issued for something other
  than signing documents, such as code signing or logging in to websites, is
  listed with that reason and not offered, and one that has expired or is
  not valid yet is refused when the document is signed as well.
- **A signature can be visible.** *Sign document…* now asks whether the
  signature is invisible, as before, or visible. For a visible one you first
  choose what it shows, with a preview drawn by the same code that signs: your
  saved signature image, one you draw or import there, or none; whether it
  says *Digitally signed by*, your certificate's name and the signing time in
  UTC, each on its own; and an optional reason and location, which are also
  recorded in the signature itself where other readers show them. *Remember as
  my default* keeps those choices for next time. Then you drag a rectangle on
  a page, and the appearance is laid out for it. The appearance is part of
  what the signature covers. Text outside Latin-1 is refused rather than drawn
  as something else — a name that cannot be drawn can have its line turned
  off — a signature that would show nothing is refused, a rectangle must be
  at least 24 points on each side, and a certified document can only be
  signed invisibly, because a common validator reads a new visible signature
  there as breaking the certification.
- **The properties dialog says whether this computer trusts a signature's
  signer.** For every signature whose bytes are intact, tpdf asks the
  operating system's own trust store, offline, whether the signer's
  certificate chains to a root it trusts, and names the computer whose store
  answered. A certificate that has run out since reads as expired rather than
  untrusted, and one issued only for web servers or code signing is not
  trusted for signing documents. Revocation is not checked, because tpdf
  does not go online, and a signature made against Adobe's trust list alone
  reads as ending at a root this computer does not trust.

### Fixed

- **On macOS 27, redactions can be verified again.** Every redaction — in the
  window and with `tpdf redact` — was reported as *not verified*, because the
  text recogniser that checks the redacted areas could not start inside its
  sandbox on macOS 27: it wanted to save its prepared models, and the sandbox
  allows it no writes. It now prepares them before the sandbox closes, on a
  blank image rather than on anything from your document, and the sandbox is
  unchanged. The first redaction after installing tpdf or updating macOS
  takes about half a minute longer while the models are prepared; later ones
  do not. Nothing was ever reported clean that was not: the failure only ever
  said *not verified*.
- **`tpdf redact` prints nothing extra on a virtual Mac.** In a macOS
  virtual machine the text recogniser printed a line about a missing graphics
  driver the first time it started, and `tpdf redact` passed it on to your
  error output. That line is now kept back; recognition was never affected.
- **A page's first character is no longer lost from the reading order.**
  When the first character on a page had no position of its own and a later
  one did, it was left out of the order the viewer reads a page in, so it
  was missing wherever that order is used. It is now read with the text that
  follows it.
- **Redacting a form field that appears in several places now removes its
  answer everywhere.** A form that repeats a name or an ID on every page shows
  one field through several widgets. Redacting over one of them removed that
  widget only: the answer stayed in the file, the other widgets went on
  showing it, and the redaction still reported itself as verified. The field
  now goes with all its widgets, and the answers under the redacted areas are
  searched for in the written file, so a copy that survives is reported as
  not verified.
- **Redacting over a form field you had filled no longer fails after the
  words are removed.** The step that draws the black boxes wrote your form
  answers a second time, found the field the redaction had just removed, and
  failed, leaving a copy without its black boxes and without its
  verification result.
- **Two paragraph wraps saved at once can no longer write text on top of
  text.** When two edited columns both wrapped and both moved the same
  paragraph below them, the second move replaced the first, and the
  paragraph was saved on the line one column had just added. Such a pair is
  now refused; save between the two edits.
- **The redaction list no longer describes the wrong page.** Deleting or
  moving a page while the list was still reading one could attach that
  page's removal plan to the page that took its place, for the rest of the
  session. The redaction itself was always computed afresh.
- **A signature saved after you cancelled is no longer lost without a
  word.** If saving the signature to the device finished after the dialog
  had moved on, it was stored but never placed, silently. It is still kept
  on the device, and an open dialog now says it was not placed.
- **Editing a page with many underlines and a long wrap is faster.** Deciding
  which underlines move with a wrapped line took about 0.3 s on a page with
  300 rules and 2,000 moved lines, on every keystroke of a preview; it now
  takes about 4 ms.

### Internal

- **Dependency advisories are checked on every push and weekly** by
  `.github/workflows/audit.yml` (`cargo audit` with warnings denied except the
  eight listed in `.cargo/audit.toml`, and `npm audit --omit=dev`). A release
  now needs that run green at its commit. `ttf-parser`, which reads fonts
  embedded in documents, is marked unmaintained upstream; `docs/DETAIL.md`
  records what bounds it and the other two new parsers.
- **Every workflow's checkout is now checked for `persist-credentials:
  false`,** not only `ci.yml`'s and `release.yml`'s; the three others set it
  and nothing enforced that they kept it.

## [26.9.20] - 2026-09-26

### Added

- **A page with text in a font tpdf cannot edit is no longer refused as a
  whole.** A font whose licence forbids editing, or whose program or character
  map tpdf does not support, used to make the entire page uneditable. Text in
  such a font is now kept exactly as it is, and the rest of the page can be
  edited. The same holds for bullets and symbols set in the standard Symbol
  and ZapfDingbats fonts. In the 31-file public sample, 37 more pages can be
  edited and about 2,000 more runs of text are offered; no edit that was
  accepted is refused.

- **More of InDesign's and PowerPoint's tagged output is read correctly.**
  Replacement text on a tagged element, a language on a marked paragraph, tab
  stops written as empty spans or as one space for several tabs, empty
  paragraphs, and text inside a PowerPoint shape no longer refuse the page:
  the text they describe is kept read-only and the rest of the page can be
  edited. In the 31-file public sample this makes one more page editable. The
  InDesign letter and the PowerPoint fact sheet are still refused, next for
  the letter's artifact properties and for the fact sheet's text boxes inside
  table cells.

- **Text in a font whose licence forbids editing can be replaced.** The new
  text is set in the bundled Noto Sans, in the matching weight and style, and
  the preview says why the font changed. Text you do not edit keeps its
  original font. Choosing "Original only" for such text explains that the font
  does not permit editing. In the 31-file public sample this makes the IRS W-9
  and a 52-page insurance brochure editable, and all of the IRS W-4, where
  only one symbol was before.

### Fixed

- **Lengthening a line no longer disturbs the column beside it.** In a
  two-column document with tags, such as the IRS forms, making a line in one
  column longer pushed the level line of the other column sideways, or let the
  text run across the space between the columns until it touched the other
  column. The next column now ends the line, text may use at most half of the
  space between the columns, and a line that needs more wraps within its own
  column.
- **A word pushed along by an edit keeps its space.** Text after the edit on
  the same line used to move on only once the new text reached it, so it could
  end up directly against the new text ("CHANGEDwebsites"). It now keeps the
  space it had before, up to one word space.

## [26.9.19] - 2026-09-26

### Added

- **Text wraps on pages set in two columns without tags.** An edit that ran
  into the next column was refused with *"other text follows it"*, and one in
  the right-hand column with *"its lines would move out of line with the text
  beside them"*, because every line it moved came level with a different line
  of the other column. The next column now ends a line as the page edge does,
  and a wrap may move lines past the other column's; a label, a date beside an
  entry, or a table cell beside it still refuses the edit. Across the 31-file
  public sample, edits a quarter longer are accepted 62.1% of the time, up from
  61.3%.

  **Some edits that were accepted are now refused.** To make room, tpdf used to
  push the rest of the line along even when it was the other column's text, or
  a table cell's. In the cases checked that pushed it into the gutter, past the
  page edge or across the table's lines. It no longer moves another column's
  text along its line.

- **Text wraps in two-column documents whose columns do not share
  baselines**, as in many journal papers. tpdf read each line of such a page
  as a paragraph of its own, so an edit that reached the edge of the page was
  refused with *"it reaches the edge of the page"* instead of wrapping. It now
  finds the next line of a paragraph in its own column. Across the 31-file
  public sample, edits a quarter longer are accepted 62.4% of the time, up
  from 62.1%, and the page-edge refusal falls from 17.1% of edits to 14.0%.
  Some edits that were accepted in these documents are now refused: in the
  cases checked, they had pushed the rest of the line into the other column.

- **A heading or a short line in the other column no longer stops a wrap.**
  In a two-column document without tags, an edit whose wrap moved a line
  level with a heading, or with the short last line of a paragraph, across
  the gutter was refused with *"its lines would move out of line with the
  text beside them"*. Text set within a column that lies to one side of the
  paragraph now counts as that column's. A label beside its entry still
  refuses the edit. Edits a quarter longer are accepted 62.7% of the time,
  up from 62.4%. Some edits that were accepted are now refused: in all but one
  of the cases checked, they had pushed text into its neighbour; the
  exception is a footnote mark growing inside a table.

- **Links move with the text a wrap moves.** An edit that wrapped and moved
  lines with a link over them, such as a citation or a cross-reference, was
  refused with *"a drawing or an annotation is placed over the lines that
  would move"*. The link now moves with its line, so it stays over the same
  words. A link with its own appearance, any other kind of annotation, and a
  drawing still refuse the edit. Edits a quarter longer are accepted 64.8% of
  the time, up from 62.7%, and no edit that was accepted is refused.

- **Longer text is accepted in documents whose lines are set close.** Many
  documents set their lines slightly closer than the lines are tall, so each
  line touches its neighbours by a sliver. An edit that made a line longer,
  or wrapped it, was refused wherever the new text touched a neighbour in the
  same way, usually with *"its lines would move onto what is below it"*. It
  is now accepted when it touches its neighbours no more than the document's
  own lines touch each other, an eighth of a line. Edits a quarter longer are
  accepted 77.0% of the time, up from 64.8%, and no edit that was accepted is
  refused.

- **Text wraps around the TeX logo, superscripts and footnote marks.** In a
  document without tags, a letter set a little above or below its line, such
  as the lowered E of the TeX logo, was read as a line of its own, which cut
  its paragraph in two. An edit on that line was then refused with *"it
  reaches the edge of the page"* instead of wrapping. Such a letter is now
  read as part of its line, and it keeps its height above or below the line
  when a wrap moves it. Edits a quarter longer are accepted 79.0% of the time,
  up from 77.0%. Some edits that were accepted are now refused: in six of the
  seven cases, they had pushed text into the next table cell or column; the
  other is a superscript growing.

- **Text after an edit wraps past a lowered letter on its line.** When an
  edit wrapped the rest of its line onto a new line, a letter set a little
  below the line before the edit, such as the E of the TeX logo, was taken
  for text below it, and the edit was refused with *"its lines would move
  onto what is below it"*. Edits a quarter longer are accepted 79.3% of the
  time, up from 79.0%, and no edit that was accepted is refused.

### Changed

- **The PDF engine is PDFium 8066, unmodified.** tpdf carried its own
  correction to PDFium 8044, which had started reading Arabic and Hebrew lines
  in the wrong word order. PDFium has since fixed that itself, after our
  report, so the correction is gone. Right-to-left text, search and copying
  read as before, with one difference: in a line that starts or ends with an
  English word among Hebrew words, copied text now keeps the Hebrew phrase in
  order and puts the English word at the other end, where before it kept the
  English word in place and reversed the Hebrew words. Both are wrong; the
  new one keeps a Hebrew phrase in such a line searchable.

## [26.9.18] - 2026-09-24

### Added

- **Text now wraps onto a new line on pages without tags too.** Until now a
  longer edit wrapped only on a tagged page, where the document says which
  lines are one paragraph; elsewhere it was refused with *"it reaches the edge
  of the page"*. tpdf now works the paragraphs out from the lines themselves:
  lines set one under the other, in the same font and size, starting at the
  same place. The edit wraps, and the lines and paragraphs below move down, as
  on a tagged page.

  Across the 31-file public sample, edits a quarter longer are now accepted
  61.3% of the time, up from 57.3%, and no edit that was accepted is refused.

  **It is more careful than on a tagged page, because the lines can mislead.**
  A line on its own does not wrap. Table rows, numbered lists and text in
  another column are recognised as such. An edit is refused when it would move
  a line away from text set beside it, such as a label or the other cells of a
  row. On pages with two columns of text that refusal is common, which is the
  next thing to improve.

- **The rest of the line now flows with a wrapped edit, on a tagged page.** Until
  now an edit could wrap onto a new line of its paragraph only when it was the
  last text on its line; with more of the paragraph after it on the same line,
  it was refused with *"it reaches the edge of the page"*. Now that text moves
  along with the edit: each piece keeps the gap it had, stays on the edit's
  last line while it fits the paragraph's width, and otherwise starts the next
  line at the paragraph's left edge. The lines below move down by the lines
  this added, as before.

  Across the 31-file public sample, edits a quarter longer are now accepted
  57.5% of the time, up from 54.7%; 4,039 verdicts moved from refused to
  accepted and none the other way (597,062 compared one by one).

  **Text moves in the pieces the document already has; a piece is not split.**
  When the next piece does not fit what is left of the line, all of it moves
  to the next line, so the edited line can end right after the edit. The edit
  keeps its old refusal when another paragraph's text shares the line, or
  when the text after it is something tpdf cannot move.

- **Text after a wrapped edit is now split between words.** When the next
  piece of text on the line did not fit what was left of it, all of it moved to
  the next line, so the edited line often ended right after the edit. Now the
  words that fit stay on the line and the rest start the next one, drawn from
  the document's own letters and spacing. No line starts with a space any more.

- **A wrapped edit now moves the paragraphs below it down too.** On a tagged
  page, an edit could wrap onto a new line only when there was an empty line
  below its paragraph; with another paragraph directly underneath, it was
  refused with *"its lines would move onto what is below it"*. Now that
  paragraph moves down as well, and the one after it if it is in the way, as
  far as the first gap deep enough to take the added lines. Text that cannot
  move -- untagged text, a column beside the paragraph, text tpdf keeps
  read-only -- still refuses the edit, and so does an underline or other
  drawing that would be left behind.

  **A wrap no longer closes a paragraph break**, its own or one further down:
  the space between two paragraphs keeps at least a blank line, and where it
  would not, the paragraph below moves down too. On a page that is full down
  to its footer, that leaves nowhere for an extra line, and the edit is
  refused as before. This is stricter than the wrap was: edits a quarter
  longer are accepted 57.3% of the time across the 31-file sample, down from
  59.8%, because 3,942 edits that fitted only by closing a break are now
  refused; 906 that did not fit before are accepted. The paragraphs below move
  only as far as each needs to keep its blank line, so wider spaces further
  down give up what they can spare, and a paragraph whose short last line sits
  above an indented next paragraph keeps that break too.

- **A middle-click on a tab closes it**, and the tab's right-click menu has
  **Close all tabs**, which asks once when any open document has unsaved
  changes. Close all tabs is also in the File menu and the command palette.
- **Tab labels are smaller, and their size is a setting.** They were set at the
  body text's 13 px in 34 px tall buttons; they are now 11 px in a strip sized
  to its text. *Larger tab labels*, *Smaller tab labels* and *Default tab label
  size* in the View menu and the palette step between 9 and 16 px, and the
  choice is remembered.

### Fixed

- **Text set right against the edited text is now moved out of the way.**
  Where the next piece of text on a line starts exactly where the edited one
  ends, tpdf did not see it when making room, and a longer edit was refused with
  *"it reaches the edge of the page"* although the line had space. It is now
  pushed along like any other text, on every page, tagged or not.
- **A longer edit can no longer push text off the page or onto other text.**
  In the same situation, when the line was followed by more text further on,
  tpdf could push that text further than it had room for: past the right edge
  of the page, onto a superscript, or into the neighbouring column. Such an edit
  is now refused, or wrapped where the paragraph allows.
- **A frame or background drawn around the text no longer stops it moving.**
  A page border or a shaded box that contains the whole line counted as a
  drawing in the way, and refused every edit that needed to push text along.
  Text may now move as far as the drawing still contains it.

  Together, across the 31-file sample, edits a quarter longer are accepted
  59.7% of the time, up from 57.5%: 2,963 verdicts moved from refused to
  accepted, 701 of the 995 at +25% on pages without tags. 58 moved the other
  way, under five different refusals. One case of each was rendered, and every
  one had pushed text off the page, onto other text or into a picture. One of
  the 58 is a same-length edit on an underlined line, where the underline ends
  at the text and leaves it no room to move; that refusal is new.

## [26.9.17] - 2026-09-23

### Added

- **Text that no longer fits its line now wraps onto the next line of its own
  paragraph, on a tagged page.** Until now an edit that ran past the edge of the
  page was refused with *"it reaches the edge of the page"*. Where the document's
  structure tree says which lines are one paragraph, the edit is now set at that
  paragraph's own width and line spacing, its second line starts at the
  paragraph's left edge, and the rest of the paragraph moves down by the lines
  it added. The preview shows it before anything is applied.

  Across the 31-file public sample, 1,069 of the 2,918 edits a quarter longer
  that were refused at the page edge on a tagged page are now accepted, and no
  edit that was accepted before is refused now (597,062 verdicts compared one by
  one).

  **It only uses room that is already there.** Nothing below the paragraph
  moves, so an edit whose paragraph sits right above the next one is refused,
  and the refusal now says why: *"its lines would move onto what is below it"*.
  That is 916 of those 2,918 edits. It is also refused when part of the
  paragraph below the edit cannot be moved (a link, text tpdf keeps read-only),
  or when a drawing or annotation covers the lines that would move — a rule
  under a word, a highlight — since those would stay where they are while the
  text left them.

  **Tagged pages only, on purpose.** On an untagged page the only way to tell
  one paragraph from the next is to guess from the layout, and measured against
  pages whose tags give the answer, that guess joins two paragraphs into one
  about once in six — the exact mistake that would push the next paragraph down
  as if it belonged to the edited one. Untagged pages keep the refusal they had.
  So does an edit with more text after it on the same line, which would need that
  text to flow onto the new line.

- **A redaction report now says which page a surviving word is on.** Until now
  it said *"4711-0815 is still in the file"* and stopped there, which a reader
  cannot act on: a removal that failed and a second copy on a page nobody marked
  produce the identical sentence. The verification walks the written file page by
  page and places each finding, so the reason reads *"…is still in the file, on
  page 7"*, and a second line says how that compares with the pages regions were
  marked on — either *"a word reported above is still on page 3, where regions
  were marked for removal, so the removal did not take it there"*, or *"every
  word reported above is on a page no region was marked on"*.

  **The verdict is unchanged, deliberately.** A word still in the file is still a
  leak wherever it sits, so the file is still reported as not verified; what the
  page buys is knowing which half of the finding is yours to act on.

  There are three answers, not two, and the middle one is why. A word carried by
  something more than one page draws — a shared form, a shared font — belongs to
  no page, and a word found only in bytes no page reaches cannot be placed at
  all. Both say so rather than naming the first page that happened to reach them:
  a wrong page would read as *"on a page you did not mark"*, which is the one
  sentence this must never produce. Anything not cleanly placed keeps the plain
  wording it had before.

- **Finishing an update no longer means quitting tpdf by hand.** On macOS the
  updater replaces the application bundle on disk and leaves the running process
  on the old code, so an applied update ended with the header reading *"Update
  ready — restart to finish"* beside a button that was disabled. There was no
  relaunch anywhere in the application; the only way through was to quit and
  reopen it.

  The header button is now the action. In the ready state it reads **Restart to
  finish update** and restarts, and the same step is in the command palette and
  the tpdf menu under that name.

- **A restart asks about unsaved work, exactly as closing the window does.** This
  is not a courtesy: Tauri's restart does *not* go through a window close, so the
  question tpdf already asks about dirty tabs would simply not have been asked. A
  reader who says no keeps the update ready, the button offered and their work
  open. Pending edits and open note fields are settled before the tabs are
  counted, and the reading position is written *and waited for* before the
  process ends, so restoring after an update lands where an ordinary restart
  lands.

### Fixed

- **Editing a line no longer moves text on the line below it.** When an edit
  pushed the rest of its line along, it could push runs of the next line too:
  hit boxes reach a quarter of the text size below the baseline and a whole size
  above it, so at ordinary line spacing the next line's box overlaps this one's
  by about a point, and the test for "on this line" counted anything past a
  tenth of a point. A run counts as on the line now only when it shares more
  than half of its height with it. The same test was stopping the growing box at
  runs of the next line, so edits refused for no visible reason are now accepted:
  across the public sample, an edit a quarter longer is accepted 54.7% of the
  time, up from 50.3%.

  622 edits that were accepted are refused now. Every one sampled had been saved
  with part of a neighbouring line shifted sideways, so those were wrong saves
  rather than lost capability.

### Changed

- **The outlines in the text editor follow the text an edit moved.** After an
  edit pushed the rest of its line along, or wrapped and moved the rest of its
  paragraph down, the editor went on outlining those runs where the source had
  drawn them. After a wrap that is a line too high, over the new text rather than
  the text it names. Each outline is now placed where the pending edits leave its
  run, including after undo and redo.

- **"Install update and restart" is now "Install update", because it does not
  restart.** On macOS it installs and stops; the restart is the separate command
  above. On Windows the installer does close and reopen tpdf — a title may
  promise less than a command performs, never more.

- **Installing on Windows now asks about unsaved work first.** There the plugin
  hands over to the installer and ends this process, so installing has always
  been a quit wearing another name, and nothing asked. macOS keeps no question
  in front of its install, which discards nothing.

- **Marking a region on a page inserted from another file is refused for a
  different reason, and the sentence says so.** It read *"tpdf cannot yet prove a
  removal from it clean"*, which named the verification — and the verification
  can now prove it, since it places a word on the page it is on whichever file
  that page came from. What is actually missing is the removal: the step that
  works out what to take is addressed to the document you opened, and so is the
  step that takes it. The refusal now reads *"tpdf can only remove content from
  the pages of the file you opened — save this document, reopen it, and redact
  there"*.

- **The note about inserted pages is added only when a word could not be
  placed.** It exists to say the scan cannot tell which page a hit is on; where
  the scan now tells, the note would be a disclaimer of an answer that was given,
  and it would keep the report unverified on a blindness that is no longer
  there.

## [26.9.16] - 2026-09-20

### Added

- Text on a page inserted from another file can now be edited, with the same
  discovery, the same box that grows into the room on its line and the same
  refusals as text on the document's own pages. Until now it was declined with
  "Text on a page inserted from another file cannot be edited yet. Save the
  document and open it again to edit it." The reason recorded for that — that a
  replacement is checked against the opened document's content streams, which an
  inserted page has no page number in — was true and was not a reason: the file
  those pages came from is open in a sandboxed process of its own, which is what
  already draws and searches them, and asking it the same question is the whole
  of what the edit needed. What a save writes is the edit, on that page, with
  every other page of both files untouched.

  Two things follow that a reader can meet. Inserting the same page of the same
  file twice is still allowed; editing the text of a page that is in the document
  twice is refused, because an edit reaches the *file* and would then appear in
  the copy nobody edited — delete one of them and the other is editable. And
  inserting a page that already has edited text in the document is refused for
  the same reason, naming the page.

- A web link on a page inserted from another file now opens in your browser,
  after the same confirmation as a link on the document's own page. Until now it
  was drawn and then declined with "opens a web link — not followed", which read
  as a decision about web links and was really about bookkeeping: the address
  behind a link is held by its own file, and the working document's link list had
  nowhere to record which file each link came from. Following one through the
  wrong list would have opened a different address rather than failing, which is
  why it was declined until the file could be carried along with the link. A link
  to a page of that file still lands on the page if it was inserted too, and still
  says so if it was not.

- Regions can now be marked for removal on the document's own pages while pages
  inserted from another file are in it. Until now a redaction anywhere in such a
  document was declined with "tpdf cannot yet prove a redaction clean while the
  document holds pages inserted from another document — save, reopen, and redact
  there", including for a region on a page that had never left the opened file.
  The four steps that reason named were measured one at a time. The plan a worker
  computes and the removal a save writes were already addressed to the opened
  document's own pages and needed nothing. The scan that reads the written file
  for the words that went cannot say which page a word is on — and that is true
  of the document's own page five as much as of an inserted page, so it was never
  a reason to refuse; what it is a reason for is saying so, which the report now
  does whenever it finds a word and the document holds inserted pages. Only the
  image-only copy genuinely cannot be made, because every page of it is drawn
  through the opened document's own engine, and that is now refused where it is
  true rather than taking the ordinary removal down with it.

  What is refused is narrower and names the page: a region on a page that came
  from another file, because every step that would prove it clean is addressed to
  the opened document — and because a removal reaches the *file*, so it would
  strike every position showing that page. Inserting pages while regions are
  marked is no longer refused either; it was the same rule from the other side,
  and keeping it would have left the order you did the two things in deciding
  whether either was possible.

### Fixed

- The check that reads the removed areas back after a redaction now looks at the
  page the removal was made on. It rendered the page at the marked page's number
  in the *file*, while reading a file whose pages have since been deleted,
  reordered or added to — so deleting a page in front of the marked one was
  already enough to point it at the wrong page. It failed safe, because the words
  it looks for are not on the page it rendered and the answer was then "not
  verified": a certification thrown away rather than one wrongly given. Inserting
  pages from another file made the same mismatch ordinary rather than rare.

- The black fill written over a redacted area no longer re-reads the files pages
  were inserted from. The file it is applied to already holds those pages, so
  there was nothing to insert; what the entry bought was a refusal about an
  insert, on a pass that inserts nothing, arriving after the words were already
  gone — if one of those files had been moved or touched in the meantime.

- Saving over the open document, and applying a redaction to it, now forget the
  web addresses of every file the document had pages inserted from, as closing it
  already did. The addresses were held for the life of the application rather than
  the life of the document; nothing a reader could do reached one, because the
  links that name them go with the document, but a released handle is handed out
  again and the list should not outlive what it belongs to.

## [26.9.15] - 2026-09-20

### Added

- Text you type into an existing line now grows the editing box with it, into
  whatever room the line actually has. Until now the box was exactly as wide as
  the text already there, so anything longer was refused even when the rest of
  the line was empty. The box stops before the next text on the line, at the
  edge of the page, and at any area the document clips, and when the text no
  longer fits it says which of those the line ran into rather than asking you to
  widen a box you never set. Setting a width yourself still fixes the box, and
  the box never gets narrower than the text it opened on.
- Measured across the public sample of 31 documents: edits 10% longer are
  accepted for 44% of lines against 1% before, 25% longer for 33% against 1%,
  and 50% longer for 28% against 1%.
- When what you type needs more room than the line has left, the text that
  follows it on that line now moves along to make room, instead of the edit
  being refused. The gap the document already left is used up first, so a
  slightly longer word changes nothing else; past that, the rest of the line
  moves by exactly as much as your text overran, keeping the spacing between the
  words it moved. Nothing above or below the line moves, down to the last digit.
  The line still stops where it must: at text tpdf may not rewrite, at a picture
  or a drawing, at the edge of the page and at anything the document clips, and
  the message says which of those it was. The preview shows the text moving
  while you type, so what you see is what is saved.
- Measured on the same 31 documents, edits as typed: 10% longer accepted for 58%
  of lines, 25% longer for 48% and 50% longer for 41% — against 44 / 33 / 28%
  with the box growing alone, and 1 / 1 / 0% before either. Wrapping a line onto
  a new one is still not part of this and remains refused: it needs a model of
  where a paragraph begins and ends that tpdf does not have.

### Fixed

- Editing a line of text could shift the lines below it in the same paragraph
  by a hundred-thousandth of a point, which is enough to move some of their
  letters by a pixel on screen, most visibly in documents from Word via Acrobat and from LibreOffice.
  The editor put the lines after an edit back at a position it had calculated
  itself, which readers round slightly differently from the document's own
  instructions. It now repeats the document's own positioning instead, so every
  following line starts exactly where it did before the edit.

## [26.9.14] - 2026-09-19

### Fixed

- Editing text in many LaTeX, Word and Acrobat documents was refused as too wide
  for its box, often even when the text was left unchanged. These producers
  tighten a line by moving letters closer together, and the editor set the
  text again without those adjustments, so it no longer fitted the space it had
  always occupied. The editor now keeps the document's own letter and word
  spacing wherever the text is unchanged, and the text stays exactly where it
  was. A font size that is not a whole thousandth of a point, which is most
  sizes LaTeX uses, no longer makes a line a hair too wide for its own box, and
  a line that the document already clips, as Word often does, is no longer
  refused for that clip when the edit stays within the line's own ink.

## [26.9.13] - 2026-09-19

### Added

- Insert pages of another PDF after the page you are reading, from the Page
  menu, the Pages toolbar menu or the palette. Once the file is chosen, the
  palette asks which of its pages: type a range such as `2-5,9`, or leave it
  blank for every page. One undo takes them all back out.
  The other file is opened in a sandboxed process of its own, so its pages are
  drawn, searched, selected, marked, turned and cropped like the document's own,
  and saving writes them into the file. An encrypted file is refused. Editing
  the text of an inserted page, following a web link on one, and redacting a
  document that holds them wait until the document is saved and opened again.

### Fixed

- After a page was deleted or moved, a search jumped to and highlighted the
  wrong page, because each hit was filed under its page number in the file
  rather than the page's current position.

## [26.9.12] - 2026-09-18

### Added

- Edit text in Word documents saved through Acrobat PDFMaker, including pages
  that use curly quotes, dashes, bullets, the section sign and other WinAnsi
  punctuation. Replacements may use those characters when the embedded font
  contains them.
- Edit text on tagged pages that contain hyperlinks and form fields. The text of
  a link or field stays read-only, so its clickable area keeps matching it.
- Edit text on pages carrying a logo or photograph with a transparent
  background. The image, its transparency and its own metadata are saved
  unchanged.
- Edit text in long Acrobat documents whose pages carry stamped page numbers on
  a layer, footnotes, sublists inside list items, and tables with recorded
  bounds. The text inside such a table stays read-only so its recorded bounds
  keep matching it; text beside the table is editable as usual.
- Edit text in LibreOffice and Word documents with a table of contents, and in
  InDesign documents that describe paragraph styles through attribute classes.
- Edit text on pages from Distiller, PDFMaker and Adobe Designer that set a
  curve flatness or shading smoothness tolerance.
- Edit text in Word documents whose embedded TrueType fonts carry both Windows
  and Macintosh character maps without a ToUnicode map.
- Edit text in LaTeX papers and other documents with embedded PostScript Type 1
  fonts. Words separated by pdfTeX's spacing read with their spaces, a
  replacement's spaces are written the same way, and indented or justified lines
  keep their starting position.
- Edit text on pages that also carry mathematics or letters outside the editable
  character set. Those lines stay read-only and the rest of the page is editable.
- Edit text beside translucent drawings, such as TikZ figures and charts from
  Apache FOP, and beside PDF figures included by pdfTeX.
- Keep a line's own kerning and word spacing around an edit, so replacing a word
  in a kerned or justified line no longer fails for lack of room.
- Edit text beside rotated drawings and beside larger images and screenshots.
- Edit text in Word documents whose Arial or Times New Roman is not embedded.
- Edit outlined and invisible text, such as the searchable text layer Acrobat
  puts under a scanned page. The replacement keeps the source's style, and an
  outline's line width counts toward the room it needs.
- Edit text on scanned pages whose images Acrobat recompressed or stored as
  black-and-white fax masks, and on untagged scans with a stamped page number.
- Edit text in Word documents set in Calibri, whose ligatures for letter pairs
  such as "ft" and "st" are now read and written, and in fonts that name the
  fi and fl ligatures the older way.
- Edit text set in Times, Courier and the bold and oblique Helvetica styles
  without embedded fonts, including the first page of every arXiv paper.
- Edit text in PowerPoint slides saved through Acrobat and in LuaTeX and
  ConTeXt documents. Slide backgrounds, pictures and page footers drawn right
  to left stay read-only.
- Edit text on the first page of recent arXiv papers, whose side stamp turns
  the page inside its text block and which carry a Creative Commons badge with
  transparency. The stamp and the badge stay read-only and are saved unchanged.
- Edit text in documents whose table of contents marks its dot leaders
  separately, whose Japanese fonts carry a blank space glyph, or whose fonts
  were renamed when pages from several files were merged.
- Edit text in documents made with XeLaTeX, LuaTeX and Typst, whose OpenType
  fonts are embedded as CID-keyed CFF, including pages beside TeX math, and in
  TrueType fonts that carry no embedding-rights table, as Typst writes them. A small
  capital keeps its small-capital glyph when the word around it is edited.
  Math symbols stay read-only.

### Changed

- A centred, right-aligned or justified paragraph in a tagged document, and a
  paragraph or section with alternate text or a title that could repeat its
  wording, now stays read-only instead of blocking the whole page. The rest of
  the page is editable, and the recorded alignment, alternate text and title
  keep matching the text they describe.
- A page with no editable text now says that its text is read-only, instead of
  attributing every case to transformed text.

### Fixed

- Tagged documents from Word, Acrobat and LiveCycle no longer refuse editing
  because of running headers and footers marked as artifacts, table header and
  body groups, lists nested in lists or table cells, figures in table cells,
  empty text boxes, figure alternate text and sizes, element titles, the PDF 2.0
  standard namespace, split parent trees in large documents, or structure left
  behind by earlier retagging.
- Keep following text in place after long single-line edits in documents that
  scale text through the text matrix.
- A replacement exactly as wide as the text it replaces is no longer refused
  as too wide on long lines.
- Pages with a large plotted figure, such as the charts in LaTeX papers, are
  no longer refused as too large to edit; the text around the figure is
  editable and the figure is saved unchanged.

## [26.9.11] - 2026-09-17

### Fixed

- Edit more tagged PDFs with custom role maps, empty structure elements and
  preserved Form XObjects. Indexed images and additional validated embedded
  font metrics no longer block otherwise supported text edits.
- Keep text inside preserved forms and tagged artifacts read-only, with collision
  bounds protecting it when nearby text is resized.
- Size the default editing box to include deeper font descenders.
- Preserve invisible signature widgets when saving unrelated edits, with the
  existing confirmation before saving signed documents.
- Select and copy error messages with Ctrl+C or Cmd+C, including errors inside
  the text editor.

## [26.9.10] - 2026-09-17

### Added

- Edit text in supported Type 3 vector fonts while preserving the original glyph
  programs and the positions of surrounding text.
- Bundled regular and bold Noto Sans CJK SC provide Chinese, Japanese and Korean
  fallback characters. Saved PDFs embed only the glyphs used by each CJK edit.
- Edit more tagged tables, including merged cells and cells containing paragraphs,
  and matching single-fragment ActualText spans.

### Fixed

- Preserve supported gradients and read-only skewed, mirrored or pattern-filled
  text while allowing surrounding supported text to be edited.
- Accept an unused StructParents index on an otherwise untagged page.
- Update compatible Rust dependencies.

## [26.9.9] - 2026-09-16

### Added

- Existing-text editing now offers adjustable box dimensions, font size and
  wrapping, with a live preview rendered from the actual PDF writer.
- Bundled Noto Sans fonts provide fallback characters in regular, bold, italic
  and bold italic styles. Edits retain undo, redo and save support.
- Document tabs have a context menu with Show in Explorer or Finder, Copy file
  path and Close.

### Fixed

- Character-positioned text is grouped into editable lines. More rectangular
  clipping and validated embedded Unicode font cases can be edited.
- Removed the redundant filename beside Print.

## [26.9.8] - 2026-09-16

- Edit supported rotated text, preserve continuation and line spacing, and retain
  tagged headings, lists, language spans, paragraph indents and simple tables
  with linked headers. Opaque grayscale/RGB JPEG images are preserved unchanged.
- Keep rotated text selection in reading order and retain the reading position
  when switching tabs, fitting mixed-size pages, rotating or reordering pages.
- Keep text-editor keyboard focus on visible targets and return it after Cancel
  or Done. Enter on Cancel now discards the draft instead of applying it.
- Explain unsupported font programs and tagged structures without exposing
  document values in refusal messages.
- Update compatible Rust dependencies.

- Edit existing CFF ligatures (`ff`, `fi`, `fl`, `ffi`) with matching Unicode
  maps, preserving the original glyph spacing and rejecting ambiguous mappings.
- Support matching ASCII ToUnicode maps on WinAnsi TrueType fonts, named stroke
  colours and bounded groups of painted rectangles during text edits.

- Preserve dotted and dashed lines, line caps, joins and miter limits during
  in-place text edits, with bounded validation of their original settings.

- Edit existing glyphs in CFF fonts with bounded custom encodings and matching
  ToUnicode maps, including minus, nonbreaking space, curly single quotes, en dash
  and pound signs. Original font codes, spacing and outlines are retained.

- Preserve overprint and stroke-adjustment settings during in-place text editing;
  accept explicit no-mask defaults while continuing to refuse active masks.

- Support bounded word spacing during in-place text editing, preserving original
  font-code semantics and refusing replacements that exceed the source layout.

- Preserve bounded filled and stroked curves during text editing, including
  compound graphics made from multiple line and Bezier subpaths.

- Support existing en-dash glyphs in mapped TrueType fonts, enabling text edits
  on compatible pages while retaining original font codes and resources.

- Allow in-place text edits alongside bounded opaque images while preserving
  their original image and colour-profile data.

- Preserve standard colour-rendering intents during in-place text edits.

- Preserve bounded character spacing while editing text, including kerning arrays
  and restored text state, with matching preview and save measurements.

- Support scalar character-map ranges in symbolic TrueType fonts, preserving
  the original mapping and refusing ambiguous or non-ASCII expansions.

- Allow bounded glyph overhangs in simple embedded TrueType fonts, including
  symbolic and MacRoman mappings, while keeping replacement ink within the
  original line and clip.

- Edit existing printable ASCII glyphs in supported embedded CFF/Type1C fonts,
  validating encoding, widths, outlines and embedding permissions while preserving
  the original font program.

- Edit supported Helvetica text when the PDF omits its encoding entry, preserving
  the default character mapping and refusing unavailable replacement characters.

- Edit supported text alongside straight-line dividers and polylines, preserving
  their strokes and the existing text clip.

- Edit supported text on pages with rectangular backgrounds and borders,
  preserving their colours, strokes, clipping and supported tagged structure.

- Edit existing accented Latin-1 characters in supported composite TrueType fonts,
  including German umlauts and ß. Glyph availability, width, outline and clipping
  checks still apply; no font glyphs are added or substituted.
- Allow bounded horizontal glyph overhangs in composite fonts, including Arial
  accents, when the source fits its clip and replacement ink stays inside the
  original line bounds.

## [26.9.7] - 2026-09-14

- Edit existing PDF text from the command palette, preview the actual rendered
  result, undo or redo changes, and save in place or to a copy.
- Support bounded text layouts with Helvetica and validated embedded TrueType
  fonts, including existing-glyph composite fonts, kerning, colours, translated
  and scaled coordinates, and rectangular clips.
- Preserve supported tagged paragraphs, page ownership and reading order while
  editing. Verified examples include unchanged Word, LibreOffice and Edge exports.
- Keep replacements within the original line width and available font characters;
  unsupported pages are refused. Paragraph reflow is not supported. Text edits
  must be saved before marking redactions.
- Restore Arabic and Hebrew extraction/search affected by PDFium 8044, using
  source-built engines verified on both platforms. Preserve upstream ActualText
  behavior; two pre-existing mixed-direction limitations remain.
- Add a preference to disable automatic update checks at launch; manual checking
  remains available.
- Extend fuzzing and independent PDF-reader checks for text editing, and align
  macOS build settings to avoid unnecessary dependency rebuilds.

## [26.9.6] - 2026-09-12

- Warn before writing signed or certified PDFs, including permitted form filling;
  Cancel is the initial choice. Merging also warns about signatures in incoming files.
- Name signature placement explicitly as an image and state its lack of identity or
  certificate verification in the dialog. Bound PNG/JPEG dimensions before decoding.
- Protect remembered signature pixels with macOS Keychain or Windows user-scoped
  DPAPI, migrating legacy storage only after an identical protected readback.
- Exclude native-check JavaScript from normal builds; provide a separate checks build.
- Assign Windows renderer workers to their cleanup job during process creation,
  preventing suspended workers from surviving application exit.
- Build every fuzz target in CI and extend inputs to form answers, signature rasters
  and direct AcroForm scanning.
- Use the TypeScript 7 native compiler alongside the compiler API required by Svelte.
- Add the first narrow, worker-contained text rewrite backend. In-place text editing
  is not yet exposed in the application.

## [26.9.5] - 2026-09-11

### Form filling and visual signatures

- Fill text fields, checkboxes, radio groups, dropdowns (including editable
  choices), and single or multiple-selection lists. Answers support undo/redo
  and stay with their document tab. Saving writes explicit appearances for
  other PDF readers and preserves the document's encryption.
- Draw a visual signature or import a PNG/JPEG, place it on a page, then move,
  resize or remove it. Signatures save as standard PDF stamp annotations.
  Optionally remember a signature on this device and forget it from the dialog.
  This places an image; it does not create a cryptographic signature.
- Open document properties from the toolbar menu.
- Update compatible dependencies and limit Windows build concurrency to prevent
  parallel linkers exhausting system memory.

## [26.9.4] - 2026-09-10

### Document tabs

- Open several PDFs in one window, including multi-file selections and drops.
  Opening a file already in a tab selects that tab.
- Each tab keeps its edits, reading position, zoom, search and sidebar choice.
  Switching tabs commits any open note field to the document it belongs to.
- Close a tab with its close button or Ctrl+W / Cmd+W, and switch with Ctrl+Tab
  or Ctrl+Shift+Tab. Closing a tab or quitting checks for unsaved changes.
- Long filenames truncate inside the tab, leaving its close button visible.
- Restart still restores the most recent document rather than the full tab list.
- Updated compatible dependencies and migrated the test runner to Vitest 5.
- Support pdfium-render 0.9.4 through its public library-loading API. The raw
  renderer and safe comparison path retain separate bindings to the same engine.
- Update the bundled PDFium engine to chromium/8044. Keep save validation and
  signed-revision comparisons strict when parsing with lopdf 0.45.

## [26.9.3] - 2026-09-07

### Toolbar and redaction improvements

- A compact toolbar exposes selection, highlighting, comments, text, drawing,
  page operations and redaction, with contextual colour and width controls.
- Windows title bars show the application version and identify development builds.
- Applied redactions receive opaque black fill after removal verification. Text
  that survives the removal remains selectable.
- A new image-only redaction copy renders every page at 300 dpi and removes the
  marked pixels before writing a fresh PDF. It keeps the original file, preserves
  encryption, and discards text layers and interactive document features.
- Unverified copies offer the image-only option and keep diagnostics under
  Technical details. The saved copy can be opened directly, with its verification
  warning retained; the original keeps its pending marks.
- Removal counts include images, and OCR diagnostics explain when a selected area
  has no extracted word sizes. Diagnostic separators render as em dashes.
- Updated compatible dependencies, including Windows APIs and XML parsing. The
  viewer checks now clear the synthetic region left by the removal-command stub.

### Fixed: a region you dragged could not be taken off by right-clicking it

Marking a region with *Redact region by dragging* and then right-clicking that region
offered the selection menu — Copy, the three marks, Find — and nothing about the region
under the pointer. Reported from use.

There were two routes off a marked region and neither is the one a hand reaches for. The
review panel has a remove control per row, which a reader has to know to open; and undo
works, but it is chronological, so a reader who dragged six regions and wants the second one
back cannot get there without undoing the four after it. Right-clicking the region is the
gesture that says *this one*, and it was the one gesture that did nothing.

A right-click on a pending region now offers **Remove this redaction**, which is also in the
Edit menu beside the three ways of marking one. The region wins over a mark under the same
point, matching what is drawn: a pending redaction is painted over every mark, and the thing
on top is the thing the click is about. The region under the pointer is drawn with a heavier
edge while the menu is open, which is what a redaction has instead of the note box a mark
opens — there is no second way to name which region the command means, exactly as there is
none for *Remove mark*.

Nothing about what a redaction *is* changed. Removing a region un-marks it; it destroys
nothing either way, the region leaves the review list, and undo takes it back.

### Fixed: a logo repeated on every page made a whole redaction fail, words included

Dragging a region over a document's header removed nothing at all and said so: *the picture
you marked is drawn 22 time(s) in this document. Removing it here would leave every other
copy, and the picture itself, in the file — so nothing was removed.* Reported against a
22-page standard whose letterhead is one image XObject named by all 22 pages, which is how
every templated document is built.

The refusal itself was right about the picture and wrong about everything else. Removing one
`Do` operation hides a shared image on one page and leaves every byte of it reachable from
the other 21, so tpdf cannot take it — but the region's *text* was removable, and the text
is what the reader was redacting. `redact_copy` has had the rule for this since the image
carrier landed: an object a removal cannot take does not stop the write, it is a reason the
file cannot be shown clean. That rule had a worked argument behind it, in as many words:
refusing instead means tpdf can never redact anything, because a rule under a line of text
is what almost every real document has. A shared header is the same shape, and it was the
one case still refusing.

So a shared image is now **left, reported and does not stop anything**, and the finding is
made where the reader can still act on it. `redact::shared_draws` asks the object graph how
many times each of a page's XObjects is drawn — one question the graph is already parsed
for — and `redact::leave_shared` moves the repeated ones out of the plan and into its
unhandled list before the plan leaves the worker. The review panel says *Also covers an image
drawn 22 times, which a removal cannot take* before anything is written, and the verdict
afterwards says the file could not be shown clean and why.

Form XObjects are fixed with it, for the same reason and in the same place: a form's content
stream belongs to the form, so removing text from a shared header form would edit every page
that draws it. That case refused the whole redaction too.

Measured on the reported document (22 of 22 pages name image `5 0 R`) and A/B'd on a pair of
two-page fixtures differing only in whether the pages share one image: shared, every sampled
region reports the picture as a carrier and the plan is incomplete; unshared, every region is
taken whole. Ten mutations cover the new arithmetic and each is caught by the test named for
it.

Two things this deliberately does not do. It does not remove every copy — that would take
drawings nobody marked. And it does not yet notice that a reader who marked *all* 22 copies
has asked for something removable; that plan is still refused by the writer, which is the
safe direction and the next increment.

### Added: web links open, after a confirmation that shows the host as punycode

`/URI` links were declined outright since the day `links.rs` was written, on the policy
`outline.rs` had always had. The cost was not hypothetical: the EU packaging regulation
measured in `docs/PLAN.md` §11 carries 2,608 of them and every one was dead, where Preview
and Acrobat both open them. `docs/PLAN.md` §11 decided on 2026-08-31 that tpdf would open
them; this is that work.

What a reader sees: clicking a web link on a page, or activating one in the outline, raises
a dialog naming the site. Open opens it in whatever browser they use; Cancel, Escape, Enter
and a click outside all decline. **Enter cancels and Cancel has focus**, which is the
opposite of an ordinary dialog and is deliberate — the confirmation exists to interrupt a
reader who clicked expecting a cross-reference, and a dialog whose Open button answers that
reflex has interrupted nothing.

What is refused, and stays refused with the wording it had: every scheme but `http` and
`https`. `javascript:`, `file:`, `data:`, `ms-msdt:` and anything a locally installed
application registered are all declined, by allowlist rather than by denylist, applied to
the **parsed** scheme rather than to the string's prefix. So are a URL carrying an embedded
credential, one carrying a control character or a bidi override, and one over 4 KB.

Three decisions worth knowing because each could reasonably have gone the other way. There
is **no setting** and therefore no settings surface — the confirmation is what carries the
safety, so a switch would only disable the part doing the work. The confirmation is **per
link, never per domain**: an "always allow this site" grant established from a document a
stranger sent is a standing capability nobody is asked about again. And the host is shown
**as punycode** — `xn--80ak6aa92e.com`, never the lookalike it renders to — because
drawing the Unicode form is drawing the homoglyph attack on the attacker's behalf.

The security shape is in `docs/THREAT-MODEL.md` §T8, and the part worth repeating here is
that **the webview never receives an address**. `Target::Web` carries a token and two
display strings; the URL stays in the app process (`webopen.rs`), and `open_web_link` takes
the token. So the widest thing a compromised webview could ask for is an address the
document already contained — which matters more than it does for printing or saving,
because a URL is an outbound request to a host of the caller's choosing.

No new dependency. `url` was already in the tree through the updater's `reqwest`,
`ShellExecuteW` needs a `windows-sys` feature that was already enabled, and `NSWorkspace` is
a feature flip on a crate already linked.

### Changed: the sinks gate covers navigation, and is linked to the Rust type for one arm

`scripts/check_webview_sinks.py` rested its sufficiency argument on there being no
URL-bearing element to assign to, and admitted in its own header that nothing linked it to
the Rust side. Web links retire the first half of that — a document-written host and path
now cross the boundary — so the gate gained two checks. One refuses a call that navigates
without an element (`window.open`, `location.assign`, `location.replace`), which every
existing rule was blind to. The other reads `src/lib/outline.ts`'s `Target` union and fails
if the `web` arm ever declares an address, **or** if the arm cannot be found at all. All
three failure paths were proved by mutation before the gate was trusted.

### Fixed: `scripts/stray.py` had no entry point, so running it always answered clean

`viewer_check.py` fails with a message naming this script — a stray instance absorbs the
launch through `tauri-plugin-single-instance`, so the harness writes nothing and looks like
it hung. Running the script printed nothing and exited 0 with three `tpdf.exe` alive: it was
a library with no `__main__`, and a Python module without one is silent and successful
whatever the machine is doing. It now reports what holds the slot and exits 1 when something
does, 2 when the probe itself could not answer, and **does not kill** — the harness owns
that, because it knows which binary is under test. Both directions were proved by running it
against a real instance. `docs/TRAPS.md` has the entry.

### Fixed: the macOS arm of a new platform split had never been compiled

`opener.rs`'s macOS half carried an unnecessary `unsafe` around `NSURL::URLWithString`.
Every gate on the Windows development machine was green, because a Windows compiler never parses a
`#[cfg(target_os = "macos")]` line, and `unused_unsafe` under `-D warnings` would have
turned the macOS CI leg red. `scripts/check_windows.py` is the mirror of this check and runs
only Mac-to-Windows; there is no counterpart. Found by copying the tree to the second Mac over
`ssh` and compiling it there. `docs/TRAPS.md` has the entry.

## [26.9.2] - 2026-09-06

Everything under this heading so far **shipped in 26.9.1** and was not recorded there. The
findings come from seven commits between `v26.9.0` and `v26.9.1` that never reached this file,
and from two changes the release commit itself carried, whose only edit here was the date on
the `26.9.1` heading below. They are filed under this version because that is where a reader
of the changelog will now find them, and each entry says which release it actually went out
in. No count is given: work for 26.9.2 lands under this heading too, and a number in the lead
paragraph would be wrong the first time it does.

### Fixed: one fuzz target had been unable to finish a run since 2026-09-01, and nothing said so

Shipped in 26.9.1, unrecorded. `lopdf_load` stopped 21 seconds into its hour: libFuzzer halts
at the first finding, and this target reaches `docs/THREAT-MODEL.md` residual risk 21 almost
immediately — `lopdf`'s cross-reference parser multiplies out the `/W` widths a document
declares and asks for the product, aborting through `handle_alloc_error` where no guard of
ours can sit. The artifact is the fourth instance of it, reproduced rather than read off the
filename. So everything behind that point had been unreachable, on every run, and no campaign
had been run to completion since the defect was found. Measured on the same corpus and binary:
80,269 executions in 21 s stopped, against 380,803 in 96 s under `-fork=1 -ignore_crashes=1`.
`src-tauri/fuzz/run.py` gained `MUST_FORK`, naming the two targets that reach risk 21 with the
reason beside each, and a `--fork` flag for the rest.

**The flag is the small half: fork mode redefines a clean run.** With `-ignore_crashes=1`
libFuzzer answers 0 for a forked run that completed, however many children it buried, so a
harness reading the exit code would report a target aborting every few minutes as permanently
green. The verdict now diffs `artifacts/<target>/` across the run, snapshotted before anything
starts because it is a difference and not a count, and both observables are kept — a non-zero
exit is still a build error or a bad corpus path. Proved both ways: a 60 s run exits 0 with no
new artifacts, and a file appearing mid-run turns it red and names it.

### Fixed: the fuzz verdict covered the background run and not the foreground one

Shipped in 26.9.1, unrecorded, and found by the interpreter rather than by reading. `run()` in
`src-tauri/fuzz/run.py` has two call sites and the new artifact check first covered only the
background one — so a bare `--target <name>`, which is the invocation people actually use,
would have kept the exit code as its whole verdict under a mode that had just stopped meaning
anything.

### Changed: every whole-document fuzz reader forks, because the target list was the thing that was wrong

Shipped in 26.9.1, unrecorded. `annots_scan` filed its first artifact ever, 14 minutes into a
one-hour run at 8,051,057 executions: the same residual risk 21 `/W` abort at a fifth
magnitude. Risk 21 already names `annots::scan` as one of five load-path readers that reach it,
so the list of targets that fork was wrong rather than the risk. `run.py` now forks **every**
whole-document reader instead of the two observed to stop. `save_rewrite_update` stays out:
its findings are ours and stopping on one is the point, and it ran a clean hour at 13,638,855
executions. `--list` prints which targets fork, since fork mode changes what a clean run means.

### Fixed: an artifact re-ran clean, and a guard added a day later was standing in front of the defect

Shipped in 26.9.1, unrecorded, and it is a lesson about triage rather than about a fixture.
`crash-732de3ab` re-ran clean, and reverting the fix it was filed against left it clean too —
two negative controls agreeing, which reads as an artifact from a build no longer in git. It
was wrong. A guard added a *day later*, the made-page bound of residual risk 22, refuses that
plan before the turns arithmetic runs; with all three reverted together it panics at
`save.rs:3097` with `attempt to add with overflow`, on the first run and every run. A real
defect, correctly fixed, one command from being retired as noise. What transfers: an artifact's
age is the first thing to check, before the fix you suspect, and everything merged since stands
between the input and the defect without having to be related to it. The positive control is
what made the negative one readable — a known reproducer from the same directory read 207 MB
with the guards off, its recorded figure, so "the revert did not fire" and "the revert did not
take effect" could be told apart. Five artifacts across three targets now carry the `/W` abort,
at five magnitudes, each reproduced.

### Fixed: the gate written to catch a bad workflow fixture path could not see the block those paths live in

Shipped in 26.9.1, unrecorded. `scripts/check_workflow_fixtures.py` scanned lines whose
stripped form starts with `run:` or `- run:`. That is the whole of a one-line step and the
first line of every other kind: a step with more than one command is written `run: |`, and its
commands then sit on lines starting with neither. Every fixture path inside a block scalar was
invisible to the gate written to find exactly that mistake — planting
`./probe testdata/no-such-fixture.pdf` inside the block at `ci.yml:154` printed
`[OK] all 6 workflow fixture path(s)` and exited 0, while the identical string on a line of its
own at the `run:` indent failed.

**The emptiness control is what let it through, and it is a real control.** `asked == 0` fires
if *every* path moves into a block; it cannot fire on partial blindness, and partial is the
case that happens, because a new probe step almost always needs more than one command. The walk
now consumes the block by indentation — `|`, `>` and their chomping and keep indicators open
one, and it ends at the first non-blank line indented no deeper than the `run` key — with no
dependency, since there is no PyYAML here. Four controls, two of which matter: a bogus path
inside the block now fails, and a *valid* path inside the block stays green with the count
going 6 to 7, which is what proves the line was read where a failure proves only that
something failed somewhere. The same string dedented out of the block is still not read and the
count stays at six, which is the over-reach control.

### Added: `scripts/mutate_python.py`, because sixteen gates had each been proved once, by hand, and never again

Shipped in 26.9.1, unrecorded. `scripts/gates.py` runs sixteen gates whose implementation is a
Python script. Each was shown able to fail on the day it was written and nothing re-proved any
of them afterwards: no test file named one, and neither `mutate_rust.py` nor
`mutate_frontend.py` carried a mutation aimed at one. A check that has never been shown to fail
is indistinguishable from one that keeps passing. The harness breaks each gate's **subject** —
the workflow, the trap index, the toolchain pin, the source file — and requires the gate to
notice; not the checker, since a checker with its matcher removed reports a clean tree, which
is the failure rather than the proof. Twelve mutations across nine gates, 30 s for the table,
registered in `check_mutation_anchors.py` like the other three harnesses. Every row carries a
`says` string the gate's output must contain, because a gate that goes red for the wrong reason
passes an exit-code test exactly as well as one that caught the plant, and three rows expect
GREEN — the half that is easy to leave out.

### Fixed: `fetch_pdfium.py --check` printed the pin and never compared it against the tree

Shipped in 26.9.1, unrecorded, and the first finding of the harness above. With the pin changed
it answered `[OK] pdfium chromium/9999 mac-arm64 verified` for an install stamped 7881. The
archive digest below it carries the real guarantee and still does, so nothing was unverified;
what was missing is that the two must agree, which the module's own docstring states as a rule
— "bumping the pin means changing TAG and the whole PINS table together" — with nothing
enforcing it. `check()` reads `VERSION.txt` now. A value a check prints is not a value a check
tested, and a printed constant is the most convincing possible evidence of a comparison that
never happened.

### Added: six more gate mutations, and the commit that added the first twelve was red

Shipped in 26.9.1, unrecorded. Six rows take `scripts/mutate_python.py` from nine gates to
fifteen — `writers`, `classified`, `wiring`, `corpora`, `mutations`, `notices` — eighteen
rows in all, each caught by the gate named for it. `bundleshare` is the exception and the
reason is measured rather than assumed: its subject is the built bundle, so a row would have to
run `npm run build` between the edit and the gate, and the obvious edit does not work either
— a 200,000-character exported constant added to `viewercheck.ts` left the family at 151,362
units, unchanged, because Vite tree-shakes an export nothing imports.

**And the commit before it was red, because of staging.** `gates.py` reported 23/23 and then
`git add -A` put `mutate_python.py` into the tree carrying a next-year date as the `dates`
row's test data. `check_dates.py` scans **tracked** files, so while the file was untracked the
gate could not see it: the verification and the artifact it was meant to verify were two
different sets of files. On a commit that ADDS a file, stage first and run the gates second.
The row needs that date, so it is assembled at import from today's year plus one and the file
at rest contains no such string — the first attempt left the literal in the comment
explaining the fix, which kept the gate red one line under the code that had stopped causing
it.

### Fixed: `check_dates.py` printed its population and asserted nothing about it

Shipped in 26.9.1, unrecorded. Every gate mutation written up to that point plants a defect in
a file the gate already reads, so none of them could see a gate whose **population** shrank to
nothing. Asking that question of the one gate whose subject is the whole repository got
`[OK] no date ahead of 2026-09-02 in 0 tracked text files` and exit 0. It derives its files
from `git ls-files` and fails closed when git *errors*; what it could not see is git succeeding
and returning nothing, and every other gate in `scripts/` already refused a zero population.
Printing a population is not asserting it — following the convention as far as printing the
count leaves the check exactly as weak as it was while making it look thorough to anyone who
reads the line rather than the code. The mutation needs no fixture and no temporary repository:
`GIT_INDEX_FILE=/tmp/no-such-index` makes `git ls-files` print nothing and exit 0, which is
precisely the case the error branch cannot catch. Distinct from the trap about a tool whose
universe comes from a command: that one is the command being *absent*, and the fix is to fail
closed on the error; this is the command being present and answering emptily, which passes
every check written for the first case.

### Tested: fifteen emptiness controls had never been fired, and five now have

Shipped in 26.9.1, unrecorded. Fifteen of the sixteen gates already carried an
`if not <population>` refusal and `check_dates.py` was the only one that did not — but
reading a control is not evidence that it fires. Five rows in `scripts/mutate_python.py` point
a gate's population root at nothing and require the control to speak: `docs` twice, since the
frontend scan and the Rust scan are separate populations with separate messages, then `sinks`,
`classified` and `traps`. Twenty-four mutations, all caught. These perturb the **checker**
rather than its subject, which every other row avoids deliberately; it is the right instrument
for this one question, because the real tree cannot be emptied.

**Two of the five were written with `says="[FAIL]"` and that was wrong in the way this table
exists to prevent.** Accepting any failure is the generic-assertion problem, and one of the two
proved it: pointing the trap corpus at `LICENSE` does not reach `check_trap_index.py`'s
`if not entries` guard at all — the index-versus-corpus set difference fires first, one
message per bullet. Still the gate refusing an empty population, still red, and a different
sentence, which `says="[FAIL]"` would have accepted without anybody noticing which control had
run. `corpora` is the one deliberate tolerance and stays: its population is `testdata/*.pdf`,
generated and gitignored, so a fresh checkout legitimately has none and `--list` reports the
shortfall as `[INFO]` and exits 0.

### Fixed: a `#[cfg]` between `#[test]` and `fn` was invisible to the mutation-anchor gate, and five mutations blocked all 655 on Windows

Shipped in 26.9.1, in the release commit itself, whose only edit to this file was the date on
the heading below. Five mutations name three `#[cfg(unix)]` tests and carried no `only_on`, so
the Rust mutation table refused all 655 before touching anything — failing closed, which is
the only reason it was visible, and it meant that table had never once run on Windows.
`scripts/check_mutation_anchors.py` exists to prevent exactly that and was structurally blind:
it matched a module attribute at column 0, so an attribute between `#[test]` and the function
was invisible, and its own docstring read an absent name as "ungated, so it compiles
everywhere". Both halves are fixed. The gate reads the attribute block around each test, and
its decision asks whether the named test exists on both shipped platforms — a `SHIPPED` set
— rather than whether it is gated more than once.

### Fixed: `String(e)` on a structured refusal renders `[object Object]`, and two viewer checks had been red since the print refusal grew a shape

Shipped in 26.9.1, in the release commit, unrecorded. `print_document` returns
`Result<(), save::Refusal>`, so a refusal crosses the boundary as an object and `String(e)`
turns it into text neither assertion can find. `src/lib/viewercheck.ts` calls `describeThrown(e)`
now — the helper that already handled this correctly, 280 lines above in the same file. The
trap entry is *`String(e)` on a structured refusal is `[object Object]`, and one of the three
checks stayed green*.

### Fixed: a second region on a page already read said "reading..." for the rest of the session

The walk that fills the redaction panel picked its next region by which *pages* had been
read, so a region drawn on a page whose text was already extracted was never selected: no
words, no plan, and a row stuck on *reading...* until the document closed. The rule is now
a pure `nextUnreadRegion` in `redactlist.ts` and counts what has been answered by region,
which is what every one of `rowLineFor`'s four states is about; a page that cannot be read
is still answered, once, for each of its regions.

### Fixed: an extraction in flight when a page was cropped was stored as the new crop's text

Character boxes are measured from the displayed page's corner, so a reply issued under the
old crop is in another coordinate system rather than merely stale, and the caret landed a
crop's width from the glyph under the pointer. Worse, the request stayed in `pending`, so
`worthAsking` answered "already asked" and the page under the new box was never fetched at
all. `TextCache` now carries a per-page generation and drops a reply whose crop has moved.

### Fixed: a crop's geometry could be recorded against the page that took the cropped page's slot

`adoptCrops` awaits one `page_geometry` per cropped page and wrote the size and the tile
invalidation against the slot it had read before the round trip. A reorder in between laid
an uncropped page out at the cropped page's dimensions. `cropPage("content")` had the same
shape and now resolves the slot inside the edit, which is what `cropTo` beside it has always
done; the lookup is one `slotOfIdIn` rather than a `findIndex` per site.

### Fixed: a thumbnail request the strip itself withdrew condemned its row

A render *result* arriving after a rotation or a reorder was already dropped; a *failure*
went into `failed`, which only those same events clear — so a request withdrawn during
`setPages` marked its row unrenderable just after `setPages` had cleared the set, leaving it
blank for the life of the document and a console warning blaming the renderer for a
cancellation. The failure path now takes the generation check the success path has.

### Fixed: a thumbnail request whose reply chain throws is no longer forgotten

`fetchTile` failing where it is called — which is what a bridge that is not there does —
lands in the catch after the reply handler has already pumped, so the record cleared there
belonged to the *next* page, and the strip then asked for that page a second time with
nothing expecting either reply. The catch now clears only the record it made.

### Changed: the overlay places only the marks on the pages that are on screen

Placing a mark is what says which page it is on, so the frame loop was walking the page order
once per mark in the *document* to draw the two in front of the reader. Marks are now indexed
by slot and by id, rebuilt whenever the marks or the page order change; the pointer hit-test
and four lookups by id go through the same index.

### Changed: the frame loop no longer measures the surface or re-derives the visible pages

`clientWidth`/`clientHeight` cannot be answered without a layout, and the tick asked about a
dozen times after writing styles, flushing the layout it had just invalidated. The size is now
read in the `ResizeObserver` callback and shared; `visiblePages` is read once a frame and
handed down instead of being recomputed by each of its ten consumers.

### Changed: a pinch or a window drag waits until it settles before asking for tiles

Every wheel event with a modifier and every resize delivery was a full zoom: the sharp tiles
dropped, a screenful asked for at the new scale, and all of it withdrawn on the next frame for
a scale the reader had already left. The zoom still applies immediately, so the geometry and
the stretched placeholder follow the gesture; only the tile requests wait 100 ms for the
gesture to stop. A zoom step, a fit and a restored place are one event each and keep the
immediate path.

### Changed: a screenful of learnt page sizes lays the document out once

A lazily opened document knows only page 1's size, and the frames after it correct a screenful
of pages from the text extraction each one carries. One `notePageSize` each meant a
whole-document geometry pass and a relayout apiece, every one of them undone by the next before
anything was drawn. `Scroller.notePageSizes` records them all and lays out once.

### Changed: the outline's current entry is found by search rather than by walking every row

Which entry the reader is inside was a comparison per outline row on every frame the position
moved, which on a long technical manual is thousands of them for an answer that changes a few
dozen times in a document. The rows are sorted once by where they land, and the walk stays as
the oracle the search is checked against.

### Changed: the menu no longer builds the whole selection to ask whether anything is selected

The scope toggle's guard compared `selectedText` with the empty string, and `refreshMenu` runs
from the frame loop — so select-all on a long document rebuilt the document every frame.
`Selection.hasText` answers the same question, including the case of two pages that contribute
nothing and are still joined by a newline, and stops at the first page that contributes.

### Changed: the two round trips between the window appearing and the first page are made together

`take_launch_paths` and the session on disk answer independent questions and were awaited one
after the other on the startup path. They now go out together.

### Changed: the viewer's armed tool is one field

`drawKind`, `drawStamp`, `cropping`, `redacting` and `erasing` were five fields holding one
fact — which tool the reader has in hand — and the rule that at most one could be set lived
in four arming methods each clearing the other three, and in a comment. They are now a
discriminated union, `ArmedTool`, so arming is one assignment and two tools at once is not
expressible. Escape's ladder loses four of its eight terms with it, and a tool added later
cannot be forgotten there.

### Changed: Escape's tool arm is written flat

Its explanation sits above the condition rather than between its operands, so a mutation can
take a term out of it.

### Fixed: `check_dates.py` refused a date that had already begun somewhere on Earth

The gate compared against `datetime.date.today()`, which is the date in the running machine's
timezone. A provenance stamp written at 00:30 local is the previous day in UTC, so it reddened
both CI legs and would block a tag, on a tree with nothing wrong in it. The threshold is now the
later of the machine's own date and the author date of `HEAD` on the author's calendar, which
carries an after-midnight stamp onto a UTC runner without ever accepting a day that has not
started for whoever is writing. The first fix the same afternoon, "today anywhere on Earth"
(UTC+14), was withdrawn hours later: from 10:00 UTC it accepts tomorrow, and twenty-four stamps
for the 7th written on the 6th passed it.

### Fixed: a dirty file holding an undecodable byte killed every mutation harness before its first mutation

`mutation_resume.tree_fingerprint()` ran `git diff HEAD --binary` under `text=True`, and git
calls a file with no NUL in its first block text — so those bytes reached the pipe verbatim
and one of them raised `UnicodeDecodeError` inside subprocess's own reader thread. The diff is
hashed now rather than decoded, and the state `VERSION` went to 3 because an older record was
computed differently. The same `text=True` without an encoding was fixed at seven other call
sites, in `open_check.py`, `session_check.py`, `mark_check.py`, `save_check.py`,
`check_dates.py` and `mutate_python.py`, each of which reads document text, a window title or a
gate's output.

### Fixed: a mutation aimed at a test gated to a platform tpdf does not ship passed the anchor gate

`check_mutation_anchors.py` read an absent entry and an empty set as the same falsy value, so
the refusal written for a test that compiles nowhere could never be reached — such a mutation
would report SURVIVED everywhere, which reads as a gap in the tests. Beside it, a
`#[cfg(all(test, <platform>))]` module gated every test written after it, because nothing
closed the region, so ordinary tests were reported as windows-only and mutations aimed at them
refused.

### Fixed: the workflow-fixture gate counted a fixture that only appears in prose

`check_workflow_fixtures.py` regexed the whole text of `ci_fixtures.py`, comments and docstring
included, so a fixture named in prose and generated by nothing counted as generated — a hole
in the one direction the gate exists to refuse. The same regex saw 11 stems where the tables
hold 37, because `SIGNED` and `HOSTILE` build their paths in an f-string, so every signed and
hostile fixture was reported as ungeneratable. It reads the tables themselves now.

### Fixed: the copyleft sweep said nothing about an npm package declaring no licence

A lockfile entry with no `license` field comes out as the string `UNKNOWN`, which matches
nothing in `FORBIDDEN`, so a package whose licence nobody has read passed the sweep exactly
like one known to be MIT. `third_party_notices.py` warns about it now, worded like the cargo
warning that was already there and still a warning rather than a refusal: an unread licence is
a thing to go and read, not necessarily a forbidden one.

### Fixed: `save_check.py` left a copy of the document in the system temp directory on every run

It copied its fixture into `tempfile.mkdtemp(...)` and never removed it, and the check has six
early returns plus one from inside a `finally`. It is a `TemporaryDirectory` registered with
`atexit` now, with `ignore_cleanup_errors=True` for the reason `open_check.py` passes it.

### Added: a mutation proving the fixture gate reads the fixture table rather than its prose

`scripts/mutate_python.py` gained a row that comments out the entry all six workflow probe steps
run against: the gate goes red naming `testdata/text-wide.pdf`, and with the old text scan
restored the same mutation reports SURVIVED. Its three `traps` rows were re-aimed at the table
of contents in `docs/TRAPS.md`.

### Fixed: a save's roll-back could not shorten a file its read-back worker still had mapped

The worker was dropped after its answer was sent, so at the instant `save::append_through`
rolled back the mapping was still open. On Windows a file with a section object on it cannot be
resized at all, so the reader was told the update could not be put back and kept one the
re-read had just refused. The release now precedes the send, which makes the ordering
observable rather than a matter of timing.

### Fixed: an overdue worker was signalled after its entry had been given up

`kill_overdue` marked the worker killed under the `calls` lock, released it, and then signalled
by pid. The blocked thread is free to act on that mark the moment the lock drops, and a reaped
pid is reissued immediately on Windows, so the signal could land on whatever now held the
number. The signal is inside the same critical section as the mark now.

### Fixed: a spare that never reported itself warm cost every later document its spare

`Workers::prewarm` blocked in an uninterruptible read on the child's pipe with the spare slot
still claimed, so one child that started and said nothing meant no spare was ever started again
for the life of the process — and every open from then on paid the link and the font walk on
the reader's thread. The wait is bounded now, and the claim is given back in both branches.

### Changed: merging documents reads each file straight into the mapping the worker is handed

Each incoming file used to be read into a `Vec`, appended to a second `Vec` and then copied
into the shared mapping, so merging a gigabyte peaked at two to three in the app process with
nothing bounding any of it. Sizing from the open handles first makes one copy possible and a
ceiling checkable before anything is allocated; a set larger than 1 GiB is refused with a
refusal that says what to do instead.

### Fixed: a document's fingerprint is taken through the handle it was mapped from

The fingerprint and the mapping each did their own `File::open` of the path, with a whole
document open in between. A file replaced in that window by a revision with the *same* page
count passes every guard a save has, so the check that exists to catch "another program wrote
to this file" was the one blind to it. The application opens the file once and hands out clones
of the handle.

### Fixed: a signature's `/ByteRange` lengths are added saturatingly

Three lengths of `i64::MAX` are a legal array in a five-line PDF. Adding them panicked under
debug assertions and wrapped in the shipped build, where the properties panel printed the
wrapped total as the signature's coverage. Saturating says "more than there is", which is what
the panel compares against the file's size and refuses.

### Fixed: deleting a page from a document whose `/Parent` chain loops

`/Kids` is a tree and `/Parent` is a separate back-pointer, so a loop in the second is
invisible to every walk of the first. The trip bound stopped the walk and did nothing about the
damage: the same two nodes came back thirty-two times each and every lap was a decrement, so
deleting one page left a three-page tree claiming -29. A visited set fixes that, and the
decrement saturates rather than panicking or wrapping on a `/Count` at the bottom of its range.

### Changed: the mutation harnesses share one apply-and-restore ladder

`mutation_resume.py` gained `apply()` and `restore()`, and `mutate_rust.py`,
`mutate_frontend.py` and `mutate_viewer.py` call them. The three copies had drifted: two kept a
second backup in a scratch directory and one held the original in a local, one verified the
restore and two did not, and none refused to write over a file that had become neither the
clean bytes nor the mutation. It is one ladder now, answered by digest, with the state file
that already survives a kill as the only backup.

### Changed: a restore leaves the file newer than the mutation it replaced, and checks that it does

Writing the bytes stamps the current time, which is what stops cargo serving a mutation it has
already built. On a filesystem whose timestamp resolution is coarser than one mutation takes,
the stamp is moved by hand instead of being assumed.

### Fixed: a mutation run carries on after a restore that could not put the file back

Only `mutate_viewer.py` stopped; the other two went on, so every later verdict would have been
taken against a file still holding the last mutation.

### Changed: `harness_launch.py` holds the launch, the transcript reader and the verdict

`open_check.py`, `session_check.py` and `mark_check.py` each carried a copy. What each still
owns is what differs for a reason: the environment one phase needs, the two checks
`mark_check.py` reads by name, and what an exit code from Launch Services means.

### Changed: `stray.py` gained `clear_leftover_app`

The leftover sweep that `mutate_viewer.py` and `viewer_sweep.py` had a copy of each. It is the
coarse counterpart to `clear_strays`, and its docstring says why the two are not one function.

### Added: `mutation_resume.py --self-test` covers apply, restore and the refusal

Applying a mutation, taking it back off, refusing a file that is neither, and the restored
file's timestamp. Each was watched fail before being trusted.

### Changed: a whole-document search reads each page's characters out of a per-document store

A scan of the 775-page corpus costs **13.3 ms where it cost 587.7 ms** — 45x, measured
interleaved in release with `search-probe --mode scan`, both arms finding the same 5,707 hits.
It no longer re-extracts the document for every keystroke: each page's characters are kept in a
per-document store, so the second query and every one after it reads them out of memory instead
of calling PDFium again. Only the characters are held — four bytes each, against the twenty a
full extraction costs — which is what makes the whole corpus fit inside the budget with room
for a second document beside it. The first round is reported apart from the rest, because it is
the round that fills the store and therefore still measures the old cost.

### Changed: the character store fills and holds rather than evicting

A scan touches every page once in the same order every time, so a cache smaller than the
document would be emptied by each walk of exactly the entries the next walk asks for first. A
document larger than the budget now serves its first pages from memory and extracts the tail,
instead of serving none of it.

### Changed: a search asks about sixteen pages per request rather than one

On the 775-page corpus that is 49 round trips instead of 775, each of which crosses the webview
boundary. The single-page request is unchanged and is still what a wrapped walk's last step and
a non-contiguous scope use; a reply is bounded, so the worker may answer fewer pages than were
asked for and the walk continues from where it stopped.

### Changed: a query is compiled once per scan rather than once per page

**48.3 ms -> 13.2 ms** for a pattern on the same corpus. The folded needle and, for a pattern,
the whole automaton were rebuilt 775 times to answer one question; for a literal query it is
worth about 0.1 ms, which is why the measurement that matters is the pattern one.

### Changed: one `lopdf` parse answers six questions about a document instead of five separate ones

The character mapping, the comments, the links, the properties, the page tree's boxes and its
rotations each parsed the whole file for themselves — 5.8 ms apiece on the 775-page document
and 11.9 ms on the 337 MB scan, which was the whole cost of those features.

### Changed: reading an outline no longer loads a page per bookmark

A destination naming coordinates needs the page's rotation, which `FPDFPage_GetRotation` will
only give for a loaded page — up to 44 ms each, paid at open, before the reader had clicked
anything. It comes out of the page tree now, through the same reading and the same formula the
displayed-box table already used.

### Changed: growing a document's pool adopts the warmed spare

Only the first worker did; every later one was spawned cold on the thread of a reader whose tile
was waiting, which is where the ~6.6 ms link and ~7.4 ms font walk cost most.

### Changed: a document's fingerprint is no longer hashed while the first page is being drawn

Hashing reads the file end to end — 452 ms cold on the 337 MB scan fixture — and nothing
needs the answer until a save or a print. It starts at the first edit instead, and a save still
waits for it.

### Changed: a tile is rendered straight into the mapping it is answered from

Rather than into a buffer that is then copied. The size check moves with it: a tile too large
for the mapping is refused before it is drawn rather than after, which is the same refusal with
the same message and one render cheaper.

### Changed: the loaded-page cache is least-recently-used rather than first-in

Under the old policy a hit renewed nothing, so the page a reader is looking at was evicted by its
fourth neighbour however many of its tiles were still being drawn — and the reload cost the
44 ms re-parse the cache exists to avoid.

### Fixed: a withdrawal reaches only the worker holding the request

A fast scroll withdraws a tile per frame, and each one wrote a line down the pipe of every worker
of every open document — pipes belonging to children that are inside a render, which is the one
moment a write to them can block. A request no worker has started yet is still broadcast, because
there is no pid to aim at.

### Changed: the page-object vocabulary lives beside the code that reads it

`Rect`, `PageObject`, `FormText`, `FormObject`, `FormOther`, `overlaps` and `normalised`
moved from `redact.rs` to `objects.rs`, beside the code that reads the objects out of
PDFium. `redact.rs` re-exports every one of them, so `redact::Rect` and `redact::overlaps`
still resolve and the two redaction probes are untouched. The point is the direction:
`objects.rs` no longer imports from `redact.rs`, and with `ocr.rs` and `ocr_gate.rs`
calling `objects::overlaps` instead, four modules leave the production dependency cycle —
`objects`, `ocr`, `ocr_vision`, `ocr_windows`. Three of the four are nowhere near the edit,
which is the transitive half `docs/TRAPS.md` records.

### Changed: one conversion from `/Rotate` degrees to quarter turns

`pagetree::turns_of_degrees`, where `annots.rs` and `pagetree.rs` had a copy of the
expression each. Two unit tests pin the whole table, including the negative rotations a
scanner writes and the values §7.7.3.3 does not allow; two mutations are aimed at them.

### Changed: one bounded walk of `/AcroForm /Fields`, adopted by both callers

`fields.rs`, adopted by `docinfo::read_signatures` and `redact::covered_fields`. Each keeps
its own predicate and its own bounds — and the bounds differ in five ways that were
invisible while the two loops lived in different files, so `Bounds` now records each
difference and why it is the right way round. `redact::collect_field_subtree` is
`fields::descend`, which is the same loop from roots the caller names.

### Changed: `SaveFailure` is `failure::Failure`, and the wire is derived from it

One type carrying a message and an `Action` rather than two booleans. The wire is unchanged
— `{message, reopen, changed}`, serialised by hand from the action, so the two fields
cannot drift from the type — and `docmodel::Refusal` converts into it, so a command that
wants to answer a model refusal no longer has to flatten it to a sentence first.
`failure.rs` imports nothing from the crate and is a leaf.

### Fixed: `redact::MAX_FIELD_NODES`'s doc named a number that was not the other walk's

It said `docinfo.rs` bounded the same tree "at the same number". It is 20,000 against
4,096, and the asymmetry is deliberate: a field a redaction does not reach is a value left
in the document, where one the properties panel does not reach is a line missing from a
list.

### Internal: `check_writers.py` reads every module under `src-tauri/src/commands/`

It read `lib.rs` alone, and now reads that directory too, printing how many files and how
many commands it found. The gate is keyed on where a call is written, so an extraction that
moved a writing command out of `lib.rs` would otherwise have dropped it out of the set with
every other gate green. The file list changed before any such move and was proved red
first.

### Changed: the command bodies live in `src-tauri/src/commands/`, grouped by the state they touch

The 66 `#[tauri::command]` bodies moved out of `lib.rs`, which went from 4,291 lines to
1,676 (3,479 non-test to 838): what is left is the entry point, `generate_handler!`, the
module declarations, the PDFium library lookup, the environment plumbing the watchdog and
the spikes share, and the root test module. The groups are `app`, `document`, `edit`,
`menubar`, `print`, `read`, `redact`, `save`, `session` and `spike`, with the reply
channel, the wait on it, the password lookup and the choice of where a parse happens in
`commands/mod.rs`. Grouping is by state rather than by feature, which is what decides where
a new command goes; `commands/mod.rs` says so.

Three things about the shape are load-bearing rather than tidy. The registry stays in
`lib.rs` and the names are brought into scope by a glob per group, because
`src/lib/ipc.test.ts` reads `generate_handler!` as source text and wants plain identifiers.
A command is `pub`, because `check_writers.py` admits `pub` and nothing narrower, and
because Tauri exports a command's wrapper macro to the crate root only for a function that
is visible. And the eight writing commands stayed inside the bodies the `writers` gate
reads: it counts eight across twelve files where it counted eight across one, which is the
entry in `docs/TRAPS.md` about a security gate keyed on where a call is written, met on
purpose this time.

### Changed: `check_doc_comments.py`'s `PROSE` exemptions are keyed by path, not by basename

One entry had to name a file in a directory, and a basename exempts the sentence in every
file of that name — `mod.rs` most of all. The key is now the path below `src-tauri/src`.

### Added: a committed sample of every named reply payload, and a check that the TypeScript mirror still describes it

`src-tauri/testdata/replies/<Type>.json` holds what Rust serialises for each of the
seventeen types a command answers with; `src-tauri/src/replies.rs` writes them
(`TPDF_REPLIES=write`) and fails on a sample that has drifted, on a type with no file and on
a file with no type. `src/lib/replyshapes.test.ts` reads the same bytes and holds them
against the mirror two ways: `satisfies` against a widened form of the mirror type, which
catches a missing or retyped field at any depth, and a per-key table typed
`Record<keyof T, ...>`, which catches the direction `satisfies` structurally cannot — a
field the sample carries and the mirror has never heard of.

`ipc.test.ts` diffs the command *names* and says in its own header that shapes are where it
stops. This is that half. The drift it exists for is recorded in `ipc.ts`'s header:
`DocumentInfo` was hand-declared four times and two copies had stopped listing the same
fields.

The seventeen are counted rather than remembered: the test globs the command modules, reads
every `#[tauri::command]`'s return type, and fails on any shape it cannot classify as either
a named payload with a sample or an allowlisted primitive. A mirror is allowed to be a
strict subset — `RegionPlan` is, deliberately — and each omitted field is named with its
reason, with a third assertion that an excused field is one the sample really sends.

### Tested: both mutation tables ran end to end for this release, and every miss was the table's

669 Rust mutations (8 skipped as Windows-only) and 614 frontend mutations, all caught.
Ten rows were wrong about themselves rather than about the code: one replacement text that
no longer parsed after the field walker moved, one that spelled the kill loop inside the lock
it was meant to leave, one that wrote a field the tool union had removed, and seven that named
a test with its describe block's prefix. Each was re-spelled and re-run alone to red.

## [26.9.1] - 2026-09-02

### Tested: a redaction over text in a switched-off layer, and PDFium answered the question the other way

`hostile-ocg.pdf` is a `redact-probe` case now — two cases to three. It reaches the one
branch of the marked-content handler nothing else there does: a span written `/OC /MC0 BDC`,
whose property list is a **name** into the page's `/Properties` rather than an inline
dictionary, resolved to a real `/Type /OCG` dictionary a parser produced. Everything else
that exercises that branch builds its dictionary in Rust.

**It is the only case that reaches it, shown rather than claimed.** Forcing the shared-list
refusal reddens `hostile-ocg.pdf` and leaves `text-base14.pdf` and `links.pdf` green; both of
those write inline dictionaries and never reach the name arm. A case that reddened with
everything else would have added a document rather than coverage.

⚠ **The measurement it waited on refuted the prediction made for it.** The question was
whether PDFium's text extraction returns glyphs inside an optional content group whose
default state is OFF; the note in `docs/PLAN.md` said that if it did not, the finding would
be larger than the fixture, since a flow that finds words through PDFium could not offer to
remove text a reader never sees. It does return them — 163 characters for that page, the
needle among them — so the region is built from character boxes like every other case, and
the worry does not arise. Kept in the plan rather than deleted, because a prediction that was
checked and refuted is worth more than one quietly replaced by its answer. What remains is an
asymmetry rather than a defect: extraction ignores `/OC` while a renderer honours it, which is
what makes *searchable but not drawn* possible. Whether PDFium's renderer honours it is the
mirror question and is not measured.

Unlike the two fixtures beside it, a hosted runner can build this one — `make_hostile_pdf.py`
is dependency-free. Phase 3's list of next increments is now empty.

### Tested: two thirds of the shadow-text keys, and the parent tree's `/Kids`, had never met the loader

`redact.rs`'s `SHADOW_TEXT` is `/ActualText`, `/Alt` and `/E` — three places one line of a
page can be repeated in the tagged structure tree. Only the first had a fixture that any
redaction probe opened; the other two were exercised by dictionaries the unit tests build in
Rust, so no file a parser produced had ever carried them.

`text-marked.pdf` carries all three now, on both the element whose line is redacted and the
element whose line is not, and `redact-apply-probe` asserts both directions — 48 checks to
52, 0 failures. **What makes that worth recording is the A/B**: with `SHADOW_TEXT` truncated
to `[b"ActualText"]`, the existing `STRUCT-CARRIER` assertion stays **green** and exactly the
two new ones go red. The old check could not see a defect that removed two of the three keys.

The markers are named `STRUCT-ALT-GONE` rather than `STRUCT-CARRIER-ALT` on purpose:
`verify::scan` matches by substring, so a name with the old marker as a prefix would have kept
the old assertion satisfied by surviving.

The same fixture's `/ParentTree` was flat. `number_tree_lookup` reads `/Nums` and then
descends `/Kids` honouring `/Limits`, because — in its own words — a producer with many
pages writes a balanced tree and reading only `/Nums` "would find nothing on all of them,
silently". Both fixtures in the tree with a parent tree held **zero** occurrences of
`/Limits`. The root now holds no `/Nums` and the elements are reachable only through `/Kids`.

Its first kid is a deliberate trap: `/Limits [5 9]` while its `/Nums` claims key 0 and maps it
to the element for the line nobody redacted. That is what gives `/Limits` a failing case at
all — on a well-formed tree the skip is an optimisation, since searching a subtree whose
range excludes the key finds the same answer, so only a document disagreeing with itself can
distinguish honouring it from ignoring it. A new test asserts the fixture's shape before the
lookup, so it cannot pass on the flat tree it replaced; two mutations are aimed at it — the
limits comparison slipped from `||` to `&&`, and the `/Kids` descent removed — and both are
caught.

Closes two of the three gaps `docs/PLAN.md` Phase 3 lists as its next increment. The third,
`/OC` marked content, is left with the measurement it waits on written down: whether PDFium
extracts text inside an optional content group that is off.

### Fixed: a squiggle's own trip count, and a made page's size, were both unbounded

`fuzz/fuzz_targets/save_rewrite_update.rs` reached **6.2 GB of allocation from a 2,937-byte
input, in one pass**. Two defects, and each has its own fix and its own test because either
alone leaves a live path.

`draw_wave` steps across a quad one half-period at a time. The step comes from the quad's
height and the distance from its width, so the trip count is a ratio of two `f32` fields of a
plan — and a plan reaches `save::rewrite_update` from outside the app process. An ordinary
squiggle over a line of text emits about seventy segments; this one emitted 200,049, at roughly
thirty bytes each. The guard already above that loop (`half <= 0.0 || high <= low`) asks
whether the arithmetic yields a stroke at all, and every one of those segments was
arithmetically fine. The period is now widened so the count lands on 14,400 — one half-period
per point across the widest page PDF permits — rather than the mark being refused: a squiggle
is decoration, and refusing an edit a reader can see on screen because of its aspect ratio
would lose data to protect a memory bound.

`rewrite_update` also accepted a made page 1.3e190 points wide. `edits.rs` refuses a non-finite
page size where the insert command receives it and the model refuses one enclosing no area, and
both of those run in the app process. Two things were downstream of accepting the number:
`make_blank_pages` writes `size.width as f32` into the `/MediaBox`, so anything past `f32::MAX`
was written as `inf` and the file was malformed with nothing saying so; and every quad on the
page is mapped through those dimensions on its way to an appearance stream. A made page must
now be finite, positive and within PDF 1.7's own 14,400-point limit, with the limit itself as a
control so the largest page the format permits still saves.

Measured, not inferred: the minimised reproducer and the original 60 KB artifact both go from
6,201 MB to 54 MB, which is what a size-matched corpus file costs (54 MB) and what an empty
input costs (52 MB). Three mutations are recorded and all three are caught by the test named
for them — and the third only after the harness found the test's own gap: disabling the
*width's* finiteness check survived, because `+inf` is still caught by the upper bound and the
only input needing that clause is a `NaN` width, which the table had only in the height.

### Added: the three document classes Phase 3 names and had no fixture for

`docs/PLAN.md` Phase 3's exit criterion lists seven kinds of nasty document. Four had
fixtures. `hostile-nested-form.pdf`, `hostile-ocg.pdf` and `hostile-structure.pdf` are the
other three: a form inside a form inside a form with only the outer one named by the page;
page text inside an optional content group whose default state is OFF, with a second needle
in the group's own `/Name`, reachable only through the catalog's `/OCProperties`; and the
page's words repeated in `/ActualText` and `/Alt` on a structure element off
`/StructTreeRoot`, which the page tree never leads to.

All six carriers are reachable and must **survive**, which is the direction the corpus was
thinnest in: eleven fixtures, and every needle that discriminated anything was one a sweep had
to *remove*. What these catch is the opposite failure — a sweep that is not transitive
removes document content and calls it sanitation. Proved by control: unlinking the nested
chain from the page makes all three collecting routes drop both carriers and report
`clean, lossy`.

### Fixed: the harness that owns Phase 3's exit criterion could not fail

`sanitize-rewrite` printed `LEAKS`, printed `clean, lossy`, printed `[FAIL] these fixtures
could not be shown to contain their own needles` — and exited 0 for all three. It is in no
gate and no workflow, and `BUILD.md` mentioned it only in a dependency table. A criterion
nothing can refuse is not a criterion.

`--strict` turns the table into a verdict. It asserts that no *collecting* route keeps a
needle marked `removed` or drops one marked `survives`, that a fixture carrying something
unreadable never reports clean, and that at least one fixture ran. The fourth assertion is
what makes the others mean anything and is the one a tally would have missed: the
**non-collecting** routes must leak, because every collecting route reporting nothing is the
same output whether the sweep works or the corpus hides nothing at all. On the real corpus
they leak 14 carriers.

Each of the five failure paths was proved able to fire by a control manifest rather than
reasoned about — declare a surviving carrier `removed` (4 failures), unlink the nested chain
(8), declare a clean fixture `unverifiable` (4), select only fixtures whose carriers all
survive (1), select no fixture at all (1). The real corpus: 15 fixtures, exit 0.

It is not a `scripts/gates.py` gate: that list has to pass on a fresh checkout where
`testdata/` is empty, and a gate that refuses on a precondition of running is red on every
machine that is not running.

**It is a CI step on both legs.** This paragraph said *"not a gate and cannot be one"*, and the
reason it gave — qpdf is on neither runner — was a fact about the runners rather than about
the work. Both workflows install qpdf now (Homebrew on macOS, the project's own pinned release
zip on Windows), `scripts/ci_fixtures.py --hostile` builds the corpus, and the strict run
follows the worker probe. The parity gate holds the two `gates` jobs at 16 identical steps.

Two things that install buys beyond the corpus, and only one of them is obvious:
`make_hostile_pdf.py` needs qpdf to write `hostile-encrypted.pdf`, and `sanitize-rewrite` runs
two of its six rewrite routes *through* qpdf and checks every output with `qpdf --check` — so
the tool is a run-time dependency of the harness as much as a build-time one of the corpus.


### Fixed: a page turn outside the documented range panicked the rewrite

`save::rewrite_update` composed the reader's view rotation onto each page as
`page.turns + view % 4` — both `u8`, neither reduced — which overflows from 253 up.
`PageView::turns` documents 0 to 3 and the model holds to it, normalising every rotation with
`rem_euclid(4)`. But a plan reaches that function from *outside* this process: across the worker
boundary, out of a restored session, against a file replaced under the reader. Refusing rather
than trusting such a plan is what the function is for, so a documented range is a contract the
caller may break and not a range this side may lean on. Both operands are reduced now.

**The release build was never wrong, and saying so exactly is what keeps the fix from being
oversold.** 256 is a multiple of 4, so wrapping and then taking `% 4` gives the true sum's
remainder — enumerated over all 1,024 pairs, zero disagreements. What was wrong is that every
build with overflow checks on panicked instead of answering: `cargo test`, `cargo run`, and the
worker under `tauri dev`. The print route's own composition at `print.rs:328` widens to `i16`
first and was never at risk, which is two implementations of one composition with only one of
them careful.

**Found by the fuzzer in its first hour and then hidden by it.** libFuzzer stops on a crash, so
`fuzz/fuzz_targets/save_rewrite_update.rs` reduced `turns` in its own generator to reach past
this — which took the plan-against-a-document mismatch that target exists to explore out of
every later run. The generator passes the byte through again. The crash artifact is the A/B:
against a binary built with the generator's reduction removed it panics at `save.rs:3034`, and
against the same binary with this fix in place it does not, with the one line of `save.rs` as
the only variable.

Two existing mutations were aimed at the line this changed and are re-aimed with it — neither
had moved, and `check_mutation_anchors.py` is what said so. A third, new one restores the
unreduced addition.

### Changed: `save.rs` is three files

An outside review named the one maintainability finding against the crate: `save.rs` at 14,090
lines. It was 14,844 by the time this was done, and the first measurement decided the shape of
the answer — **61% of it was its own test module**. So the tests moved to `save/tests.rs`, one
concern moved to `save/marks.rs` (turning a mark into an annotation dictionary and an appearance
stream), and `save.rs` is 3,988 lines.

Nothing was rewritten. The test move is a verified dedent: the transform was asserted to be
exactly invertible against the block it came from, and `git diff --stat` reported one insertion
and 9,114 deletions, which is the mechanical statement that no production line was touched.

Both new files are **submodules of `save`** rather than siblings, and that is not tidiness. The
mutation harness selects which tests may run through a list of module prefixes matched as
substrings, and this project has an entry about a move that left every anchor valid while
silently taking two mutations out of every sweep. The test paths stay `save::tests::*` and
`save::marks::*`; 54 anchors were re-aimed at the new file, and three of them were run end to end
rather than reasoned about.

One gate was quietly weakened by the split and is fixed with it: `check_writers.py`'s control
read `save.rs` alone, so after the split it went on passing on a smaller file and would have
missed a terminal writer that moved into a submodule. It reads the whole `save` tree now, proved
both ways with a planted function.

### Changed: the redaction read-back was the last parse in the app process, and it moved

`verify::scan` re-read the file a redaction had just written and parsed it with `lopdf` in the
app process, to decide whether the words were really gone. It survived every round of this work
because it is a **reader**: the threat model's own list, its section 3 and
`scripts/check_writers.py` all enumerate the paths that *write* a document, and a verification
writes nothing.

It now runs in a sandboxed worker, on the seam the append's read-back already had.
`save::Verifier` joins `Reread` and `Rewriter` in `save::Outside`; the coordinator opens the
file it wrote and hands over the **handle**, and what comes back is a verdict with no bytes of
the document in it. With that, on both shipped platforms, no `lopdf` parse of a document happens
in the app process at all — `save::Here` is the fallback a platform with no sandbox gets, and
an uncontained run is still marked as one.

Two things had to change with it, and neither follows from the move. The scan is sent the
reader's password first: a redacted copy of an encrypted document is re-encrypted, so a worker
without the key parses no objects and finds no words — and finding nothing is what a clean
file looks like. And a report is now a message rather than a value, read under a 32 MB reply
limit, so the per-object reasons are bounded at a thousand with one further line counting the
rest. Without that bound a file with a few hundred thousand undecodable objects would earn a
report too large to send, and the reader would be told the verification failed rather than that
the file is unaccountable. The verdict is unchanged by the shortening; only the enumeration is.

### Changed: five more paths stopped parsing the document in the app process

Save a copy, Extract, Split, Redact to a copy and the print job over the working document now
parse in a sandboxed worker, through the `save::Rewriter` seam an in-place save has used since
26.9.0. The shape is that save's: the source's **handle** goes in, a staging file's handle goes
in, and a length comes back. The coordinator never holds the document's bytes or the new file's.

The question the threat model left open — handing a worker a descriptor to a file the reader
named in a dialog — turned out not to arise. What the worker is handed is the staging file
created beside the destination, the same way an in-place save creates one; the rename onto the
reader's chosen name happens in the coordinator.

Printing needed an answer of its own, and it was not the channel. `NSPrintOperation` and
`Windows.Data.Pdf` take bytes rather than a pathname, so the job has to come back into this
process: the worker writes it into a scratch file this process created, and this process reads
it back through the handle that wrote it. Those are bytes tpdf produced a moment ago. The
platform's own parse of them afterwards is the readback the threat model already describes.

The refusal to print part of an encrypted document moved with the parse, and had to: leaving it
behind would have meant shipping a decrypted copy of the reader's document out of the sandbox in
order to refuse it. A save and a print job differ in exactly two ways that always move together
— the reader's view rotation, and that refusal — so they are one `save::Job` value rather
than a `u8` and a `bool`.

Split asks the rewriter once per part but opens the source and fingerprints it **once for the
run**, so a file replaced between part two and part three cannot give the reader a numbered set
built from two different documents. One worker per output rather than a set of descriptors was
decided by measuring: a spawn is 7 to 8 ms fixed, a three-way split is ~24 ms, and generalising
the handover would have changed the spawn protocol's shape on both platforms to save ~16 ms on
an operation invoked by hand from a dialog.

Cost, best of five interleaved on `text-base14.pdf`: the copy 4.0 ms here and 11.9 ms in a
worker, the print job 0.2 to 7.2. Fixed rather than proportional — one process start plus
PDFium's initialisation. `worker-probe` is 34/34, up from 28.

Two paths still parse in the app process and are now named rather than counted: `write_merged`,
which needs N+1 input mappings and therefore a change to the spawn protocol rather than a reuse
of this seam; and `print::build` on the page-range print route, which the threat model had never
listed at all.

### Fixed: a 2,289-byte document made the properties panel allocate 1,081 MB

`docinfo::read_xmp` asked for the catalog's `/Metadata` packet with the unbounded
`decompressed_content()`, the last production call of it in the tree. `LoadOptions::
max_decompressed_size`, which the loader does set, bounds what the *loader* expands and not what
a caller asks a stream for afterwards, so a document could declare any size and get it. It is a
worker that pays, against a Windows job object capping commit at 1 GiB.

The bound is now `xmp::MAX_PACKET`, not the 64 MiB `MAX_DECODE` that was in scope: `xmp::scan`
discards any packet over 1 MiB and reports it unread, so everything between the two constants
was being inflated in order to be thrown away one line later.

**The answer never changed, only the cost** — which is why the test asserts on the packet
length reported rather than on `unread`. The first draft asserted `unread` and could not fail:
that is already true for an oversized packet whether or not anything inflated it.

### Fixed: the writers gate was passing for the wrong reason

`scripts/check_writers.py` classified `print_document` as a command that writes a file because
its body contains the words `save::print_bytes` in a **comment** — one explaining that it does
not call it for a print job. Strip the comments and the count was zero, so rewording that
sentence would have turned the gate red for a command nobody had touched, and the
classification was never evidence about the code.

It now strips comments with a scanner that tracks string literals (`//` occurs inside `https://`,
and a blind strip would delete a real call written after one) and follows a call into a free
function in the same file, which is how `print_document` genuinely reaches a writer. Both halves
were shown to matter separately: on a healthy tree all four combinations report the same eight
commands, and it takes rewording the comment, planting one, and deleting the real call to tell
them apart.

### Changed: the rewrite's Windows output channel is proved on every push, not before a release

`BUILD.md` carried a ⚠ reading *"run `worker-probe` on Windows before the next release"* from
2026-08-28. `26.9.0` shipped without that run. The requirement was right and its placement was
the defect: an imperative in a reference section is read by whoever is already in that section,
and a release gate is read by whoever is cutting a release.

Both workflows' `gates` job now runs `worker-probe` on both legs, against
`testdata/text-wide.pdf`. The nine checks that had never run on Windows include the one saying
the rewrite's output channel is real, and that channel is different code on the two platforms
— `dup2` before `exec` on macOS, `DuplicateHandle` into a suspended child on Windows — so
the macOS result never stood in for it. macOS was at 28/28 and the last Windows run was 19/19
on 2026-08-24, before the four verification-side and five writing-side checks existed.

The fixture is `text-wide.pdf` rather than the `text-base14.pdf` `BUILD.md`'s own invocation
names, because `scripts/ci_fixtures.py` deliberately generates nothing from `make_text_pdf.py`.
28/28 was measured against `text-wide.pdf` first, in both the release profile (0.36 s) and the
debug one CI builds, so neither the fixture nor the profile is load-bearing.

One thing did **not** move to CI and says why: `redact-reach-probe` against real scanned
documents on Windows, which is what `docs/THREAT-MODEL.md` §20 names as the instrument that
would narrow the Windows OCR verdict. It needs a corpus of real documents, which a hosted
runner has none of and must not be given, so it is step 8 of the release checklist with its
flags and a dated line saying it has not run. **A requirement that cannot go red belongs in a
runner; a checklist step is what you write when no runner can hold it.**

### Fixed: three documents claimed a worker authority that is macOS-only

`SECURITY.md`, the trust-boundary table in `docs/THREAT-MODEL.md` §3, and `release.yml`'s
release notes all said the worker holds *no filesystem or network authority*, without
qualification. That is macOS, where the profile denies reads, writes and socket binds and §T4
measures it. On Windows the containment is a job object plus a low-integrity token: it denies
writes and denies reaching into the app process, and it denies neither reads nor sockets.

The read half has been residual risk 4 since 2026-08-02. The socket half was in no document at
all — §T4 is titled *Filesystem and network reach from a compromised worker* and answered
only for macOS — and it is now stated for what it is: a reading of `sandbox_win`, which sets
four job-object limits and an integrity level and makes no network call, rather than a
measurement. §T4 names the one rung of `examples/win_sandbox_probe.rs` that would settle it.

`release.yml`'s notes also still said Windows has no text recogniser to ask, which has been
false since `26.8.12`. That block is a literal in the workflow on purpose, so nothing can go
red for a stale sentence in it; this is the fifth drift its own parenthetical records, and the
first found from outside.

### Fixed: a prose count in `docs/RATIONALE.md`

The argument for keeping the window harness inside the shipped bundle rested on running "the
109-name invariant" against the artifact that ships — four paragraphs below the one explaining
why a count in prose goes stale. The invariant is that *every corpus reports the same set of
check names*, which `scripts/viewer_sweep.py` asserts by diffing the sets pairwise; a total
cannot carry it, because a name that stops being printed and a name that starts skipping look
identical in one. 109 is a reading taken on 2026-07-30 that `BUILD.md` still records, correctly,
as dated.

### Changed: the last two writing paths stopped parsing in the app process

A print of a page range and a merge now parse in a sandboxed worker. With them, **every
operation that writes a document is out of the process holding the window** — the thing
`docs/THREAT-MODEL.md` residual risk 18 has been about since August.

The page range went through `Request::PrintRange` and `print::build_update`, the pure half of
what `print::build` was. It had never been listed in that risk at all: the risk enumerates the
operations that *write* a document, and a print writes nothing — it hands bytes to a printer.
An outside review found it by reading the code.

The merge is the wider one, because it parses files tpdf never opened: a reader picks them in a
dialog and each is loaded whole. The obstacle recorded against it was wrong in a way worth
stating, since it had stood for a week — the threat model said each incoming file's object
graph would have to come *back*, "which is the whole file, so it has the rewrite's problem
after all". Nothing comes back per file. The files go **in**, as one read-only mapping on a
new descriptor with `save::Incoming` naming where each begins, and the merged document goes out
down the channel a rewrite already had. What crosses back is a length and a page count.

`worker-probe` is 40 checks, up from 34.

### Added: the fuzzing campaign's crash reproducer is a fixture

`testdata/make_xref_bomb_pdf.py` writes the 333-byte document whose cross-reference `/W`
widths make `lopdf` reach `handle_alloc_error` — an abort, so no guard catches it. It is
generated rather than committed, like every other fixture here, and the generator says why the
width is the value it is: `2**45` completes and `2**46` aborts, so it sits far enough past the
threshold not to be a measurement of the machine's allocator.

`worker-probe` hands it to a rewrite through a real worker and asserts the containment the
threat model claims: the worker dies, the coordinator is told in words, and the probe carries
on. **The coordinator arm is deliberately not run** — it would end the probe, and that it
would is the finding rather than a test. `worker-probe` is 42 checks.

**It lives in `testdata/abort/`, and that is structural.** Generated beside the other
fixtures, it aborted the whole `cargo test` binary the first time the suite ran — a sweep in
`save.rs` loads every `testdata/*.pdf`, and 1,150 passing tests then reported nothing.
`read_dir` is not recursive, so a subdirectory takes it out of all three existing sweeps and out
of whichever is written next, which an exemption list in each of them would not.

### Fixed: a mutation had been unable to fail since the morning's commit

`save::write_atomically` had three callers until the copy and the split moved to the worker
seam; after that only the merge called it, and the test the mutation aimed at goes through the
**copy**. So the mutation that certified *the destination is renamed into place, not written
through* could redden nothing, while `check_mutation_anchors.py` went on reporting its anchor
present exactly once — which was true, and is a fact about the file rather than about
coverage.

It surfaced when the merge moved too and `cargo` reported the function unused. The mutation is
aimed at `commit` now, which is where the rename actually is and which four writing paths end
at, so it covers more than it did before the refactor.

### Fixed: a coordinator-side parse nobody had listed, in the redaction verification

`verify::scan` re-reads the file a redaction has just written and parses it with `lopdf` in the
app process. It is disclosed now rather than closed. It had been missed for exactly the reason
`print::build` was, one day apart: `docs/THREAT-MODEL.md` §3, residual risk 18 and
`scripts/check_writers.py` all enumerate the operations that **write**, and a verification
writes nothing.

### Fixed: four documents still said the five moved paths had not moved

The commit that corrected the README's containment wording left the *next sentence of the same
bullet* saying Save a copy, Redact to a copy, Extract, Split, Merge and Print all read the file
in the app process — three hours after five of those six stopped doing so. `AGENTS.md` and
`docs/THREAT-MODEL.md` still called the rewrite's Windows output channel unmeasured, and
`BUILD.md` still said nothing had exercised it, all three written before CI ran it 34/34 on
`windows-2025` with nothing skipped.

An outside reader found every one of them, which is the second time that has happened to the
same README bullet. The trap entry it belongs to gained the recurrence and the general form:
an edit that touches a paragraph is not a reading of the paragraph, and a release checklist
cannot catch a claim falsified between releases.

### Fixed: a refused print now arrives with the actions that answer it

26.9.0 taught printing to refuse a file that changed on disk under the open document, and
the refusal reached the window as a sentence: `print_document` rejected with a `String`, so
the one bit that lets the window offer anything — `changed` — was set on the backend and
thrown away at the IPC boundary. The reader was told their file had moved and given nothing
to press.

The command now rejects with the serialised `save::Refusal` itself, two fields and no more,
and the window routes it through the same rules a refused save uses: the prompt carries
**Save a copy** and **Reload**, copy first, because the unsaved edits are exactly what the
print job would have been built from. Every other print failure — an encrypted document, a
job the platform will not read back — carries `changed: false` and correctly offers
nothing.

Three catches in the window hand-built the same reading of a rejection, and printing's built
none; the reading is now one function, `recovery.refusalOf`, and `afterFailedSave` is
`afterRefusal` — it never decided anything about saving, and a print refusal is now the
second population the name would have misdescribed. `save_check.py` gained a phase that
provokes the refusal from the real menu with a second writer and asserts no print panel
opens; the offer buttons themselves are in the web view, which that harness cannot reach,
and its docstring says so rather than rounding up.

## [26.9.0] - 2026-09-01

(The thirteen entries below this heading shipped as `v26.9.0` on 2026-09-01. They spent a
day filed under `26.9.1 - Unreleased`, because the commit after the release **renamed** this
heading instead of opening a new section above it -- so the changelog recorded a released
version as unreleased, and the next release would have claimed its entries a second time.
Nothing catches that: `release.yml` reads nothing from this file, its `releaseBody` being a
literal block in the workflow, which is the property that makes a wrong heading here silent.
Restored 2026-09-02.)

### Fixed: Acrobat draws a box we told it would draw nothing

Phase 2's exit criterion is that a document can be marked up, saved, reopened **in Acrobat
and Preview**, and look right. Preview and the Windows engine are answered by probes. Acrobat
exposes no automation interface in the copy installed here, so the last third was answered by
a person: twelve one-page files, all from the same source, each carrying one mark at the same
rectangle, plus the unmarked source as a control.

**All ten kinds draw, in the right place, in the colour written, and all ten are listed in the
Comments pane with the author and the note.** No file drew a repair or damage dialog — the
one thing no other reader here can tell us, since these are incremental saves written over a
file we did not create and Acrobat is the strictest structural reader in circulation.

**The twelfth file overturns a source comment.** `docmodel.rs` has said since the kind was
added that "a `/Square` with no `/AP` is an annotation Acrobat draws as nothing at all",
written from the specification's wording and never asked; it is the stated reason a box is
written with an appearance stream at all. Acrobat draws it, indistinguishably from the file
carrying our stream — the third reader to do so, after PDFium at 23% coverage of the quad
and PDFKit at 1056 px against 1306 with ours.

The practice stands and the premise does not, and the difference is worth keeping: an `/AP`
is written so the reader sees the box **tpdf** drew rather than that reader's own guess at
its border, which those three numbers make a reason rather than a preference. The comment is
corrected with the false version kept, because a claim about somebody else's program has no
gate in this repository and nothing here would ever have caught it.

Two of the reporter's three observations arrived looking like defects and are the run's best
evidence of correctness. The mark stopping after `lazy ` and not covering `dog.` is exact —
the probe marks 40 characters, the 40th is that space, and the rectangle's right edge
`313.65198` is where 40 characters of Helvetica at 14 pt end. The rectangles hugging the
glyphs to a tenth of a point is the probe's fixture rather than the product: it takes every
mark's rectangle from the text run's own glyph box, where the application takes a box or an
ellipse from a drag.

### Added: the OS's own renderer is asked whether it draws our marks

Phase 2's exit criterion asks that a marked-up document reopen in somebody else's reader
and look right. `annot-probe --mode preview` answers that on macOS with PDFKit;
`docs/PLAN.md` recorded the Windows half as unanswerable, because `Windows.Data.Pdf`
exposes no annotation object model.

That is true of the **metadata** questions — the subtype, the author, the note, the
rectangle — and it is not true of the pixels. A renderer draws our mark or it does not,
whether or not it will answer questions about it. `--mode winreader` renders the source
page and the saved page with the OS rasteriser already in the tree for printing, and asks
where the two differ: a before-and-after inside one reader rather than a differential
between two.

**It draws all nine kinds**, 5 checks each on `text-base14.pdf` at one pixel per point —
highlight 2,973 px changed with 100% of them inside the mark's own rectangle, ink 1,536,
ellipse 1,205, square 802, squiggly 576, text box 448, underline and strikeout 254 each.

**The note is the exception and it is a new fact rather than a defect.** PDFKit replaces a
`/Text` rectangle with a standard 24x24 icon anchored on its **top-left corner**;
`Windows.Data.Pdf` substitutes an icon too and **centres** it, so a 254x14 pt rectangle at
60,111 comes back as an 18x19 box at 178,109. 84.4% of its pixels land inside the
rectangle and that is the correct picture — a containment check inheriting the other
reader's anchor rule condemns a correct render. Recorded as a trap: a rule learned from
one foreign reader is a fact about that reader until a second one has been asked.

Two of the five checks are controls, and the second is what lets the placement check fail
at all: the renderer must draw the same page identically — in pixels rather than bytes,
since WinRT's BMP encoder is not reproducible and a byte comparison condemns a correct
renderer — and the mark's rectangle must be a minority of the page.

### Changed: one BMP reader instead of two

`print_win::Raster` is the pixel view both probes now use, built on `parse_bmp` rather
than beside it: that function already refuses every malformed header a second reader would
have to, and `examples/print_probe.rs` had a second one written from the offsets by hand.
Its `y` counts from the top always, so the bottom-up flip is decided once rather than per
caller — a caller that gets it backwards reads a mark's rectangle at the wrong end of the
page, which on a symmetric fixture gives a plausible number rather than an obvious error.

Proved a no-op by running `print-probe` either side of the change: every reading identical
except the temporary filename, which carries the pid.

Five unit tests and four mutations, and the fourth mutation is why one of the tests was
rewritten. *An indexed BMP is refused* first built its fixture by writing `8` into a
24-bit image's depth field, which leaves the palette `parse_bmp` requires missing — so
that function refused it, `Raster`'s own depth check never ran, and deleting that check
SURVIVED. The test's own comment had excused it in advance: *"either refusal is correct
here"*. The fixture is a **valid** 8-bit BMP now, with a full 256-entry palette, and the
test asserts `parse_bmp` accepts it before asserting `Raster` does not.

### Changed: the trap index is titles again, and the `traps` gate holds it there

`AGENTS.md` went over the 150,000-character limit at which the harness stops loading it
whole — 162,732, of which the trap index was 111 KB. The file has said since the split
that **only the titles are here**, and 323 of its 588 bullets carried a parenthetical gloss
on top of the title, 62,440 characters of them. `check_trap_index.py` could not see any of
it: to let one bullet warn that its title names the wrong mechanism, its matcher strips a
trailing ` (...)` before comparing, so a tail was invisible to the set diff by design.

Every tail was audited against the entry it points at before anything was deleted. 141 were
covered word for word; of the 17 whose measurements or code spans looked absent, 16 were the
same fact in another form. **One** carried something its entry did not — that `pgrep` is
`/usr/bin/pgrep` on the Macs, so the absence that entry describes is Git Bash's rather than
the machine's — and that has been merged into the entry, where it is checkable. The other
322 tails are gone. `AGENTS.md` is 101,931 characters.

The gate now enforces two rules rather than one, both proved able to fail by mutation:

- **A bullet is its entry's title**, unless `ALLOWED_PARENTHETICAL` names the title and says
  why. It holds one entry, which is the number the checker's docstring had claimed all along.
- **`AGENTS.md` has a 130,000-character ceiling**, because the first rule bounds what a bullet
  may cost and not how many there are: titles average 76 characters and the corpus went from
  116 traps to 588 in a month, so the index floor climbs about 1.3 KB a day on its own. When
  it fires, the fix is to move a section out to a file the index points at.

The trap is recorded under *The checker tolerated the thing the rule forbade, and the index
grew until nothing loaded it*. The general form: a tolerance in the checker is the real rule,
and the prose beside it is a wish. The exemption was added for one legitimate case and
silently set the ceiling for every case after it.

### Added: hold the middle mouse button to drag the view

The gesture every PDF reader has, and tpdf did not: hold the middle button and the pages
follow the pointer. It is not a mode — there is no hand tool to arm and nothing to leave
switched on — so it costs nothing to discover and cannot be left on by accident.

It moves **both** axes, and the horizontal one is the part that was missing rather than
merely inconvenient. Until now the scroller had no horizontal offset at all: pages were
centred and clipped, so a reader zoomed past fit-width could see the left of a page and
had no way to reach the right of it. `Scroller.maxPan` is zero whenever every page fits,
which is every document at every fit zoom, so on an ordinary page this is a vertical drag
until the reader zooms in.

The pan is one term inside the single function that places a page horizontally, so the
tiles, the overlay, the hit tests and the tile window all move together rather than by
seven call sites remembering to subtract it. A pan the zoom has made unreachable is kept
and given back when the reader zooms in again — the same courtesy the centre-anchored
zoom gives them vertically.

### Added: a comment's own colour is read out of the file

`/C` now reaches the comment record, following §12.5.2 — one number is DeviceGray, three
DeviceRGB, four DeviceCMYK, and any other length is not a colour with a component missing
but not a colour at all. Nothing draws it yet; PDFium synthesises a `/Text` icon in its own
yellow and ignores `/C`, which `docs/PLAN.md` §10 question 8 records as a defect in the
view rather than in the file.

### Fixed: printing was the one operation that did not notice the file had changed

Every other consumer of an edit plan either refuses a document whose file changed on disk
since it was opened or writes it and says so. All three print routes read the file by name
and asked nothing, so a newer copy landing over the path — a sync client, a colleague
re-exporting the report — printed *that* file with your marks placed at coordinates
measured on the one still on your screen, and paper does not say so. The mapping serving
the window keeps the old inode, so nothing on screen differed; a save of the identical
state was refused one keystroke away with "reopen it before saving".

Printing now refuses with the fact and the escape, on all three routes, passthrough
included. It is the deep comparison rather than the cheap one, because it is asked against
what you opened rather than against a moment milliseconds ago — a `touch` an hour later
must not refuse a byte-identical file whose only escape spends your edits. Proved in both
directions: deleting the guard reddens the new test with the wrongly-built job in hand, and
an unconditional refusal reddens its control plus the two existing print tests.

### Fixed: the release job's checkout was the one that still persisted credentials

`release.yml`'s `release` job inherits the workflow's `contents: write`, holds the six
`APPLE_*` secrets and the updater signing key, and runs `npm ci` — so a locked
dependency's install script executed beside a token that can push to this repository. It
sets `persist-credentials: false` now; nothing in the job needed the credential, since
`tauri-action` and `gh release upload` both take `GITHUB_TOKEN` from `env:` and no step
runs `git` at all. The rule that closes it stopped at the job it was written for:
`check_workflow_parity.py` asserted the setting for the two `gates` jobs only, so this
checkout could not go red. It is asserted file-wide now, over every `actions/checkout` in
both workflows, as a YAML key rather than a substring (the comment *discussing* the setting
must not satisfy it), with an emptiness control — six mutations, all killed.

### Changed: the frontend reaches the backend through one typed seam

`src/lib/ipc.ts` declares every registered command's arguments and reply in a `Commands`
map and a `call()` wrapper over Tauri's `invoke`; 76 call sites across 14 modules go
through it. The command name, its argument keys and its reply shape were restated at each
site and agreed with Rust by nobody. `src/lib/ipc.test.ts` diffs the map against
`generate_handler!` in `lib.rs`, both directions and in order, by reading the two source
texts — a command registered and not mapped, or mapped and not registered, is a red test.
`viewercheck.ts` stays on raw `invoke` deliberately: one site takes the command name from a
variable, and the harness narrows replies on purpose.

### Changed: the save-over-the-source sequence is a testable function

`save_document`'s Append/Rewrite split, its stage-close-verify-commit ordering and its
`SaveFailure` composition were the body of a Tauri command, which nothing in `cargo test`
could call: coverage was a hand-run, screen-needing check plus mutations aimed one layer
down. It is now `save_order.rs`, taking the render service and the model behind a seam,
with eleven tests — a seam-call recorder for the order, both arms of the mode split
against each other, one test per failure classification — and six mutations, each proved
to redden exactly the test it names. Nothing about the sequence changed, including the one
asymmetry that reads like an oversight (a blocking-pool failure carries no close note),
which is now pinned rather than tidied. The landing stays in the command deliberately:
`check_writers.py` derives which commands can write a file from the terminal writers named
in each command's own body, so moving `save::commit_in_place` out of `save_document` would
have dropped it from the set `docs/THREAT-MODEL.md` §3 is checked against.

### Changed: the writer module no longer reaches the process boundary

The `InWorker` implementations of `Reread`, `Rewriter` and `Outside`, the `awaited`
deadline helper and its two tests moved to a new `save_outside.rs`. `save.rs`'s production
code named `crate::worker`, `crate::worker_proto`, `crate::worker_shm` and `crate::workers`
in five function bodies, fully qualified, while its import header named only document-side
modules — the whole of its coupling to the sandbox stack was invisible from the top of
the file. It names none of them now. The seam itself did not move: `Reread`, `Rewriter`,
`Outside`, `Here` and `InWorker`'s declaration stay in `save.rs`, because which of the two
a save picks is part of what a save is. `mutate_rust.py`'s `FILTERS` gained the new
modules' prefixes — libtest filters on substring, and `save::` is not a prefix of
`save_outside::`, so the moved mutations would otherwise have reported SURVIVED for a
working deadline.

### Added: a gate on what the in-bundle harness costs

`AGENTS.md` and `docs/RATIONALE.md` defended shipping the unattended harness inside the
frontend bundle with "77.1 kB of a 221.2 kB bundle" for a month while the bundle doubled;
the share held at ~34% and the absolute did not, which is the pair one number cannot
carry. `scripts/check_bundle_share.py` decodes the built bundle's sourcemap, attributes
the minified output per module, and bounds the harness family by share (40%) and by
absolute size (200,000 units) — measured 2026-08-31: 151,362 of 447,082 units, of which
`viewercheck.ts` is 128,210. It refuses loudly on a missing or duplicated bundle, a family
member with no bytes in the output, an entry point `App.svelte` imports that it does not
count, and a production module importing `checkreport.ts` — all planted before it was
trusted. Both documents now state the claim and name the script as the authority. Beside
it, a standing rule: state shaped like a walk, set, cache or map is born in a `src/lib`
module rather than extracted from `App.svelte` after a defect — no test imports
`App.svelte`, and three trap entries locate shipped defects at its joins.

### Fixed: documents and small guards that had drifted from the code

Three documents said `verify_before_commit` "hashes every byte"; it has compared only
length and mtime since before the sentence was written, deliberately — the digest runs at
staging, in `rewrite_ready`. All three now say what the code says. `SECURITY.md` said
"Nothing has shipped yet" thirteen releases after the first tag; it now states the
supported version without naming one, so shipping cannot re-stale it, and `BUILD.md`'s
release checklist re-reads it beside the release body. The decode bound has one copy
again: `verify.rs` had restated `MAX_DECODE` with a comment citing an import as the
definition, one day after `encoding.rs` documented "the one copy". `package.json`'s
`allowScripts` key is gone — npm ignores it, lavamoat was never installed, and an
allowlist no tool reads looks like the strictest possible policy. The tile mapping's
backing file is created 0600 instead of umask-default. `isPlaced`'s doc comment stated the
negation of what it returns. `readme.test.ts` spelled its section-slicing rule twice and
now spells it once — with a shadowing hazard found and closed on the way, recorded as a
trap. And the threat model gained the sentence naming the `fmt=png` tile route as a second
hop into the webview's platform decoder.

## [26.8.12] - 2026-08-30

### Fixed: one sweep of the eraser is one press of undo

Drag the eraser across five drawings and let go, and putting them back took five
presses of undo. It now takes one, which is what every other gesture in tpdf
already cost and what four places in the source said this one cost.

They were all true of a sweep that stayed inside a single drawing, which is the
ordinary case and is why nobody noticed. The eraser sends the backend one
instruction per mark it touched — a drawing loses strokes, a highlight goes
whole — so a wide sweep was always several separate edits, each with its own
undo. They now carry the number of the gesture that made them, and undo crosses
the whole gesture at once. Redo does the same, in the same one press.

**The entry for 26.8.6 above says "One sweep is one undo, however many strokes it
took", and 26.8.8 widened the eraser to take marks of any kind without anyone
revisiting it.** It is true now. It was true of strokes within one drawing when
it was written, and it stopped being a complete description the moment a sweep
could cross a highlight and a stamp as well.

### Added: deleting a comment somebody else left

Open a comment the file arrived with and there is a **Delete** button beside
Edit and Reply, and *Delete comment* in the palette. The comment goes off the
page and its bytes go out of the file: the words are not left behind unreachable,
which is what removing a reference alone would do.

Two consequences worth knowing, because both are visible. Unlike an edit or a
reply, a deletion cannot be written by adding to the file — so a save after one
rewrites the document instead of appending to it, and the earlier revision is not
kept. And a comment that one of your own replies answers is refused until you
delete the reply first: a reply names its parent by object number, and a thread
whose parent is gone is a file no reader shows correctly.

### Added: choosing how thick a drawing is

**Fine, medium, broad** or **marker**, in the Edit menu and the palette. Every
drawing made after it is that thick — on screen and in the file, so another
reader opens it at the weight you chose. The preview under your hand is drawn at
that weight too.

Unlike a colour, it applies to the next drawing rather than to one already made:
a drawing's rectangle is derived from its strokes and the width they are drawn
at, so changing the width of a mark that exists is a different operation and is
not offered.

### Added: inserting a page of a size you name

*Insert blank page* has always made a page the size of the one you were looking
at. That is right almost always and unhelpful exactly when it is not — the page
you are on is a scan at some size nobody chose, and the page you want to add is
A4. There are now five more commands beside it, in the palette and in the Edit
menu: **A4, A3, A5, US Letter and US Legal**.

Portrait, all five. A page tpdf made turns like any other, so *Insert blank A4
page* followed by *Rotate clockwise* is a landscape A4 and the turn is written
into the file where every reader honours it.

### Fixed: what you are told when a blank page refuses something

Marking a region for removal on a blank page said **"tpdf cannot mark a page it
made yet"** — a sentence about a different operation, which sent you looking for
a highlight you had not made. Both things a blank page refuses now say what is
true of the page: there is nothing to crop to, and nothing to remove.

### Fixed: selecting text on a page you have edited or cropped

**Two ways the pointer stopped selecting text, both of them silent.**

Delete, move or insert a page, and text selection died on every page of the
document: pressing on a page did nothing, dragging highlighted nothing, and the
character count beside it stayed at zero. Search was hit in two ways — the
yellow highlights over the matches were not drawn, and Find next scrolled to a
position worked out from a different page. **Select all on this page was the
worst of them, because it looked like it worked**: it selected, and copied, the
text of the page you had deleted rather than the page in front of you.

The text had been read and was in memory the whole time. It was filed under the
page's number in the file and looked up by where the page now sits on screen,
and those two numbers stop being the same the moment you change the order.

Crop a page, and the same thing happened to that page alone, on any document,
edited or not. A crop moves the corner every character position is measured
from, so the old measurements are correctly thrown away — but nothing then
asked for new ones, and the page could not be selected on again until the
document was closed and reopened. Select all on that page went on working, which
is why this reads as selection being unreliable rather than as a page being
broken.

Neither had anything to do with what is in your file, and no saved document was
ever affected.

### Added: insert a blank page

**Insert blank page** puts a new page after the one you are reading. It is the size
of the page you are looking at rather than a fixed A4, so a blank page in a US
Letter document is Letter — and it turns, moves and deletes like any other page,
with undo and redo throughout.

**You can mark one** — highlight, underline, strike out, a note, a stamp, ink —
and it is written onto that page when you save, like a mark on any other.

Two things a blank page still will not take, and both are refused when you try
rather than lost when you save. You cannot crop one: a crop box is measured against
a page of the file by the PDF engine, and there is nothing to measure it against.
You cannot mark a region on one for removal: there is nothing on it to remove.

Inserting pages **from another file** is a different piece of work and is not this.
It needs a second document open behind the one you are reading, which every tile,
every search and every save would have to ask about.

### Changed: saving over a document no longer parses it in the app process

**A save that deletes, moves, turns or crops a page now happens inside the
sandboxed worker, and the rewritten file is written straight out of it.** Until
now that path read the document and rebuilt it in the process that owns your
window, your files and your unsaved edits. Nothing about the saved file changes;
what changes is which process reads yours.

The reason it had not moved is not the reading, it is the answer. A save that
only adds a highlight produces a few hundred bytes, which fit in the worker's
reply — that one moved in `26.8.10`. A rewrite produces the whole document,
which does not. So the worker is now handed the descriptor of the temporary file
the save writes to, and puts the bytes there itself. It has no filesystem
authority and no name it could be pointed at: one file, opened before it dropped
its privileges.

What is left of the old path, and it is written down rather than implied: Save a
copy, Extract, Split, Merge and Print still parse in the app process, and a
platform with no sandbox still does everything there and marks the run.

### Changed: an encrypted document can be edited, not only added to

**A page can now be deleted, moved, turned or cropped in a document behind a
password, and the file stays behind that password.** Until now only marks could
be saved onto one — those are appended to the end of the file, which leaves the
encrypted body untouched — and everything else was declined.

The reason it was declined is that a rewrite goes through a serialiser that
writes every object in the clear and drops the `/Encrypt` dictionary with it, so
the obvious implementation would have quietly produced an unlocked copy of a
document somebody locked on purpose. What a rewrite does instead is take the
file's own encryption off before it changes anything and put it back as the last
step: the same algorithm, the same permission bits, both passwords, read from the
file rather than rebuilt. The result opens with the password it always had, and
refuses to open without it.

A document nobody has unlocked is still refused, and now says so plainly: there
is no key to put back.

**Printing part of an encrypted document is the one operation still declined**,
and it now tells you the thing you can actually do. Re-encrypting would hand the
printer a file it cannot read; not re-encrypting would hand it a decrypted copy.
So it says to print the whole document instead, which is passed to the printer
unchanged. It used to say *"open it with its password first"* — to a reader
who had done exactly that.

### Fixed: merging into a document behind a password

Choosing *Merge* with an encrypted document open failed with a message blaming
tpdf's own writer — *"could not read back the document it just built"*. It now
works, and the merged file keeps the open document's encryption. Documents
*coming in* to a merge must still be unencrypted, and that refusal is unchanged:
there is no way to write one file that preserves two documents' protection.

### Fixed: a redaction of a document behind a password is now really checked

After removing marked regions from an encrypted document, tpdf reads the written
file back and reports what it could not prove gone. That check was being run
without the password — so it decoded none of the file, found none of the
removed words in what it could not read, and would have called the result clean.

It never actually said "clean", because a second check further on could not
reopen the locked file either and reported *that* instead. The redaction was
correct throughout and the reason given for not confirming it was the wrong one.
Both checks now get the password, and the reader that decodes nothing refuses to
give a verdict at all rather than an encouraging one.

### Fixed: saving through a shortcut edited the shortcut

If the file you opened was a symbolic link, saving a page change replaced the
*link* — leaving the document it pointed at untouched and the two quietly
diverging — while saving a highlight followed the link and edited the document.
Same file, same gesture, two different outcomes. Both now edit the document the
link names.

### Fixed: saving no longer widens who can read the document

A document you keep readable only by yourself came back readable by everyone
after any page edit: the replacement file was created with the default
permissions rather than the document's. It now keeps the mode the file had.

### Changed: a save that cannot be confirmed now gives up instead of waiting

After writing an update to the end of a file, tpdf re-reads it in a separate
process to check the file is still whole. That check had no time limit, so a
document able to send the reader round in circles would have hung the save
indefinitely — after the document was closed and the bytes were already on
disk. It now gives up after thirty seconds, ends that process and says the save
could not be confirmed.

### Changed: an installed build no longer looks for its PDF engine on the build machine

tpdf looked for its PDF engine first at the path the *build machine* had it,
before looking inside the installed application. On a released build that path
belongs to the machine that produced it, and on some machines it is a path
another user could create. The engine parses every document you open, so that
lookup is now made only by development builds.

## [26.8.11] - 2026-08-27

### Added: mark a region for redaction

**Redact region by dragging**, from the palette or Edit. Drag out a region and it
joins a list, drawn in red over the page — with the words still readable
underneath, because a region you cannot see through is one you cannot check.
Undo takes it back off.

**Nothing is removed, and no file is written.** Marking and removing are separate
steps on purpose: the point of the first is that you look at what you marked
before anything happens. The step that destroys content is not built yet.

It is the same drag as **Crop page by dragging** and the opposite outcome, so the
two never look alike: a crop shades what falls *outside* the rectangle, and a
redaction shades what is *inside* it. A pending region is never black — a black
rectangle over words is what a redaction that did not work looks like.

A pending redaction is an instruction about the document rather than something
added to it. It is kept apart from your marks at every level and cannot be
written into a saved file, a copy or an extract by any route.

### Added: mark a redaction by selecting the words

**Redact selection**, beside *Redact region by dragging*. Select the text and
mark it: one region per line it covers, and no aiming. A dragged rectangle is a
guess about where the words are; a selection names them.

Everything after that is the same — the regions join the review list, the
overlay draws them in red with the words still readable underneath, undo takes
them back off, and nothing is removed until you apply it.

**One region per line, not one box around the selection.** A box drawn around a
selection that runs over several lines also covers whatever sits between them:
the other column on a two-column page, a figure, a note in the margin. A region
you did not mark is a region you cannot check.

### Added: mark every search result for redaction at once

**Redact every search result**, the third way to say what to remove. Search for
an email address, an order number or a reference and mark every match in one
command — a name on two hundred pages is not something you drag or select.

The pattern is whatever is in the find field, so you have already seen the
results before you mark them. Everything after that is the same: the regions
join the review list, undo takes them off, and nothing is removed until you
apply it.

**Above five hundred matches it refuses and asks you to narrow the search.** It
does not mark the first five hundred and tell you it is done — that would
leave you reviewing a list that says less than your own search found, and then
being told the file is clean. Real patterns are nowhere near the limit: across
41 documents an email address matched at most 31 times and a long number at
most 123.

If any page with matches on it cannot be read, nothing is marked and it says
so, rather than marking the pages it managed.

### Added: review what you marked, in the sidebar

**Show redactions** opens a new sidebar tab listing every region you have marked,
down the document, with the page it is on and the words underneath it. Checking
six regions across forty pages no longer means scrolling to each one and reading
the page through a red wash.

A region covering no text says so. That is worth knowing rather than quiet: it
means removing it would take no text out of that rectangle, so whatever is there
is a picture or a drawing.

It is also where a region comes off again. Undo works backwards, so the second
region of six is not reachable that way; every row has its own remove control,
and Delete on a row does the same thing.

The panel says what every row on it has in common: nothing has been removed yet.

### Added: redact, for real

**Redact and save as** writes a new file with the marked regions' text removed
from the page's own instructions. Not covered over, not hidden — the
instruction that drew the words is deleted, so there is nothing left to
uncover.

It then reads that file back and tells you what it found: either that none of
the removed words are in it, or that it could not prove the file is clean and
why. It never just says it worked.

The document you have open is untouched and your regions stay marked, so if you
do not like the result you still have everything you had.

Two things it does not do, and says so rather than leaving you to find out. It
removes **text**, so a region covering a picture or a drawing leaves that where
it is — the row in the redactions panel says so before you commit, and the
report says so afterwards. And it takes whole lines: removing part of a line
means removing the instruction that drew it, so a word beside the one you
marked goes with it. That is deliberate. The alternative is re-encoding the
surviving text, which can silently draw the wrong glyphs.

### Changed: redaction also removes the words a tagged document keeps beside them

A PDF that has been tagged for accessibility writes each line twice — once as the
glyphs you see, and once as text a screen reader speaks. Removing the drawing left
that second copy sitting in the file, in the same place, word for word.

**Redact and save as** now takes it too, along with the two related fields that can
hold the same words. If a marked line is inside a tagged block, the whole block's
alternate text goes — the same rule that already makes tpdf remove the whole line
rather than part of it.

There is one case it will not do, and it says so instead of doing it badly. Some
documents share one block of that text between many pages, and stripping it would
change every page that uses it. When that happens nothing is written and you are told
which block it was.

**Where the words can still be.** This is the copy inside the page. A comment's text,
a form field's value, the document's title, the outline, and a further copy the
accessibility structure can keep elsewhere are all untouched — so redacting a tagged
document will usually still report that it could not be proved clean, and name what it
found. That is the honest answer rather than a missing one.

### Changed: redaction removes the document's title, author and other properties

A PDF carries a description of itself — title, author, subject, keywords — in
two places, and a title routinely says what the document is about. That is the
thing you are redacting, so **Redact and save as** now takes both places out of
the copy it writes.

Whole, rather than only the entries that repeat the words you removed. A title
that *paraphrases* a redacted line matches no search for those words, so there is
nothing to match against and removing the description is the only rule that
reaches it. Measured on 41 real documents: 15 name an author this way, 14 a title.

**The cost is plain**: the copy you release has no title and no author. That is
normal for a released document, and it applies to nothing else — Save a copy,
Extract, Split, Merge and printing all carry the description across untouched.

### Changed: redaction reaches the accessibility text a tagged document files separately

A PDF tagged for accessibility keeps its alternate text in two places, not one:
beside the words in the page, and in a separate tree of elements that describes
the document's structure. The first went already. The second is filed under a
number the page carries and is named nowhere else, so removing the words left a
word-for-word copy in an object nothing on the page points at.

**Redact and save as** now follows that number and takes it, along with the entry
above it in the tree — an entry describing a section restates what is inside it,
including what you removed. The entry for a line you did not mark keeps its own.

The cost of taking the entry above is real and worth knowing: a section entry
covering ten paragraphs loses its description because one word inside it went.
Leaving it would leave a copy of that word.

An untagged document has none of this and is unaffected.

### Changed: redaction also removes a comment sitting on the words

A comment about a passage quotes the passage — that is what a comment is. Until
now the words came off the page and the note about them stayed, displayed by every
reader that opens the file, whether or not it was hidden.

**Redact and save as** now takes any comment whose box overlaps a region you
marked, along with its popup and every reply to it. A comment elsewhere on the
page stays: your other notes are not part of what you asked to remove.

A comment tpdf cannot place — one whose box is missing or malformed — is taken
rather than kept. It is not being shown by anything, and keeping what cannot be
located would decide the safety question by giving up on it.

Two things worth knowing. A mark you added yourself in this session is a comment on
the page by the time this runs, so one over the region goes with the rest — the
file being written is a copy, and the document you have open keeps it. And what goes
is the comment itself, not just its place in the page's list: it is removed from
everywhere in the file that named it, including a form's field list.

### Changed: redaction also removes the bookmarks that name what went

A bookmark's title is the heading it points at, so redacting a heading and
keeping the bookmark leaves the words on screen — in tpdf's own sidebar, in the
file that was supposed to have lost them. Of 41 real PDFs, 163 of 165 bookmark
titles are word-for-word text from the page.

Entry by entry, with whatever hangs under it, and the rest of your table of
contents stays where it was. One redacted heading does not cost you a hundred
bookmarks, and a bookmark naming something else is not yours to lose.

### Changed: redaction also removes the form answers that went with it

A form field holds its answer in the document, not on the page. Redacting the
words drew the widget away and left the value behind it: nothing showed it, and
every search still found it.

A field goes when the widgets under it have all gone, or when its answer is text
that went — which covers a widget on another page holding the same answer, and
covers the default the field was pre-filled from. A field naming somebody else's
answer stays. So does a checkbox, whose value is a state rather than words, and
so is anything shorter than four characters: a form is full of `Yes` and `Dr`,
and matching those would empty it on the first redaction of any line.

**An XFA form is refused rather than half redacted.** These carry a complete
second copy of every answer in a separate XML packet, so removing the fields
would leave everything recoverable while telling you it had gone. tpdf says so
and writes nothing. Saving a copy of one still works: a copy makes no claim
about what it removed.

### Added: redact the file you opened, not only a copy of it

**Redact and save**, beside *Redact and save as*. The same removal and the same
report, pointed at the file you opened rather than at a new one.

**It warns first, and offers to save you a copy.** There is no undo across this
and no original afterwards: the document is closed by the write and opened again
from disk, so the marks go with it along with everything else you had not saved.
The sibling command asks nothing because it leaves you the original; take the
original away and the last chance to stop has to move to before the command runs.

The report is the one you already get — *verified*, or *not verified* and why,
never a bare success — and it arrives when the file is already the redacted one.
That is the reason for the warning rather than an argument against it. Reach for
*Redact and save as* while you are still deciding.

### Fixed: typing a command's whole name now runs that command

Type **Redact and save** into the command palette and the entry that lit up was
*Redact and save as...* — the other command, the one that writes a copy. Press
Enter and you got a file dialog instead of the file you opened being redacted.

The palette ranks what you type against every command's name, and one name being
the start of another was a case it had no rule for: both matched equally well, so
the tie went to whichever was listed first. A name you have typed in full now
wins.

There is one other pair of names like that — **Save** and *Save a copy...* —
and it happened to already be right, for no better reason than the order the two
were added in.

### Fixed: redacting a word no longer reports the rest of the sentence

After removing what you marked, tpdf renders the area back and has an OCR engine
read it, so that words baked into a picture cannot slip through. It was reading
the whole width of the page at that height, not the area you marked — so
redacting a name in the middle of a line reported the rest of the line as though
the removal had left it. It had, and it was right to.

It reads your area now. Across 40 real documents, **redactions tpdf can prove
clean went from one region in six to three in five**, and of the reads that
remain, every one is inside the area that was marked.

Two smaller consequences, both stated because they are visible. Three regions in
that sample moved to *could not be checked* rather than a wrong *still readable*
— a nearly blank picture is harder for an engine to work on, and an honest "not
checked" is the answer tpdf owes you. And *Redact every match* and *Redact
selection* benefit most: both mark parts of lines, which is exactly the case that
was being misreported.

### Fixed: a redaction is no longer refused over something on the other side of the page

Redact a line inside a letterhead, a chart or any other reusable block, and tpdf
would report that it could not prove the file clean — naming pictures that sit
nowhere near the words you marked. It asked the right question of the page's own
drawing and the wrong one of everything inside a reusable block: was it in this
block, rather than was it under your region.

Both are asked the same way now. Across 40 real documents, **15% of every refusal
was about something the region does not cover**, and a redaction is proved clean
where it was previously left in doubt: two regions in three, up from three in
five.

Nothing is proved clean that was not before. Anything actually under the region
is still reported, and a picture tpdf cannot place on the page is still reported
from anywhere — not being able to measure it is a reason to be careful, not a
reason to assume it is elsewhere.

### Changed: a region over a picture now removes the picture

Drag a region over a photo, a figure or a scanned page and it used to remove
nothing — the report said so, but the words were still there. It removes them
now, and the picture's own bytes leave the file rather than just going undrawn.

**A picture is removed whole.** Removing part of one means decoding and
re-encoding it, so the choice is all of it or none of it, and none of it means a
region dragged over a face leaves the face. The redactions panel says how many
pictures a region takes before you commit — worth reading, because a rectangle
over a line of text can cover a background image you were not thinking about, and
afterwards there is no copy of it in the file.

**A picture the document draws more than once is refused instead.** Removing it
where you marked it would leave every other copy, and the picture itself, in the
file.

Drawings are still left where they are, and the report still says so: a rule
under a line of text is on almost every page, so removing those would damage
every redaction.

### Changed: redaction reaches text that a page draws through a reusable block

Some documents draw a line of text not on the page itself but inside a reusable
block the page places — a letterhead, a table cell, a stamp, anything a producer
built once and dropped in several times. Until now you could search for those
words, select them and mark them, and the removal would leave them where they
were and tell you it could not prove the file was clean.

It removes them now. On 41 real documents that is the largest kind of content a
redaction could not take that is made of ordinary text.

**A block the document draws more than once is refused instead**, and the message
says how many times. Removing from it would change every place it appears,
including pages you never marked, so nothing is written at all — that is the
same rule already used for text a tagged document shares between pages.

Two things it still leaves, and the report says so before you commit: a block
drawn inside another block, and a picture or a drawing inside one.

### Changed: a redaction now checks the page as a picture, not only as bytes

After a redaction the file is read back, and until now that reading was a search
through the file's own bytes for the words that were supposed to go. That finds a
word still spelled out somewhere in the file, and it is blind to a **picture** of
that word — text that was converted to outlines is a drawing of the letters, and
a scanned page is an image nothing here reads. Across 41 real documents, 39% of
realistic regions carry something of that kind.

tpdf now also renders the area you removed and asks the operating system's own
text recogniser to read it. If anything comes back, the report says so and quotes
what it read. Nothing is called clean on this evidence unless the recogniser was
first shown to be working: a word from elsewhere on the same page, no bigger than
the smallest thing you removed, is put into the same image and has to be read
back. If it is not, the answer is *could not be checked* — never *clean*. An
engine that cannot read is not evidence that there is nothing to read.

It runs on the file that was written, never on the one you had open.

**On Windows there is no recogniser to ask.** The report says that in one line and
the file is not certified, rather than passing quietly.

This costs about a fifth of a second per area on an ordinary page, on top of a
save that was already reading the whole file.

### Fixed: a highlight could stop showing the words it covers after a deletion

The comments panel fills in the words under a highlight that was left blank, a
page at a time, and kept track of which pages it had already read. It tracked
them by position in the document — so deleting a page, which moves every page
after it up by one, could leave a page permanently marked as read when it never
had been. The highlights on it went on saying *Highlight, no comment*.

### Fixed: a saved file no longer over-reports how many objects it contains

A file records how many objects it holds. A save that removed some — a
deleted page, an extract — left that number where it was, so the file claimed
more than it had. No reader in tpdf notices, and neither does the operating
system's PDF reader; a strict validator does, and calls the file damaged.

The number is now computed from what is actually written, on every save, copy,
extract, split, merge and print job. No file tpdf writes can carry the old
defect.

### Changed: every PDF tpdf writes is checked before it is written

A save, a copy, an extract, a split, a merge and a print job all become bytes in
one place, and that place now looks at what it produced: a PDF header, exactly
one revision, nothing after the end marker, and a cross-reference pointer that
lands inside the file. Anything else is refused and nothing is written.

**What this is not.** It is not validation of the cross-reference table, and
that limit is measured rather than assumed. Given a file whose object count is
deliberately wrong, `lopdf` reports it as fine, so does the operating system's
own PDF reader, and only `qpdf` — which tpdf does not ship — objects. The
rule that looks like the fix was tried and rejected: it refuses correct files,
including tpdf's own output and every incrementally-updated document.

### Fixed: a page you removed no longer travels on inside the file

Extract, Split and Delete-then-save left the removed pages' content in the file
they wrote. The page tree said the page was gone, every reader agreed, and the
text was still there as an object nothing pointed at — recoverable by anyone
who opens the file with a tool that walks the cross-reference table rather than
the page tree.

Measured on an eight-page document: **extracting page 1 produced a one-page file
carrying all eight pages' text**, 4,139 bytes apiece. Deleting a page and saving
left that page's text the same way.

A rewrite that drops or moves a page now collects what it made unreachable. Two
checks hold it from both sides — the pages that went are absent, the pages that
stayed still have their content — because a collection that deleted everything
would satisfy the first one perfectly.

**What this does not do**, and the difference is worth having: it removes what
*this save* orphaned. A document that arrived with unreachable objects in it
still comes back with them, and none of the other places a redaction has to
reach — a comment's text, a form field's value, alternate text, a page
thumbnail — is touched. Saving a copy is still a copy. True redaction is its
own command and is not built.

### Added: Split a document

Name the pages to cut after and get several files. `3,7` on a ten-page document
writes three files of 3, 4 and 3 pages. `Split document...` in the palette and in
the File menu, between `Extract pages...` and `Merge documents...` — the three
read as one-out-of-one, several-out-of-one, one-out-of-several, and it borrows
extract's shape exactly: it reads the working document and writes elsewhere, so
nothing is journalled, nothing is dirty and there is nothing to undo.

**The numbers are the cuts, not the files.** A cut names the *last page of a
file*, because that is how you would describe a document out loud — "the report
ends on page 7" — and because it makes the first file's boundary sayable at all,
which "the first page of the next one" cannot do without naming page 1 and
meaning nothing.

"Every N pages" is a different grammar and is not this one: a bare `3` would have
to mean either "cut after page 3" or "files of three pages", and only the first
composes with a list. Fives on a twenty-page document is `5,10,15`.

**You choose one name and get numbered siblings.** `report.pdf` gives
`report-1.pdf`, `report-2.pdf`, `report-3.pdf`, and the name you chose is not one
of them — writing the first part there would leave one unnumbered file beside
two numbered ones, and the unnumbered one is the one that reads as the whole
document. So the split always says what it wrote and where; a save that succeeds
is otherwise silent, and here the file you named is not among the files that
appeared.

**It refuses before writing anything if a file it would write is already there.**
A save goes to the path you picked in a dialog, so the platform has already asked
you about replacing it. A split derives every name after the first, and those are
names no dialog ever showed you — without this, splitting `report.pdf` in a
folder that already holds `report-2.pdf` would replace it silently.

Refused for the reasons extract is, and one more: a range like `1-3`, which is
extract's grammar in the wrong box and is named as such rather than reported as a
bad page number.

### Fixed: documents stayed open after the window reloaded

The backend released a document only when the reader opened another one in its
place — the one thing that closes a document lived in the page, and a page that
reloads forgets everything it was holding. Every document opened before a reload
stayed open for as long as tpdf was running, with its sandboxed worker processes
alive, reachable by nothing.

A page reloads when it crashes, and on every code change while tpdf is being
developed. Nothing else reclaimed them: no timer, no counting, no owner on the
backend's side.

A freshly loaded page now asks the backend to release anything a previous one
left behind, which is safe because a page that has just started holds nothing —
it has not opened a document yet. Nothing is reported unless something was
actually released, since that means a reload happened and nothing else in a
running tpdf says so.

### Added: Document properties says what was appended after a signature, not just how much

The Covers row learned to report an append separately from the signature's own
container. It still could not say what the append *contained*, and nine
kilobytes of one thing looks exactly like nine kilobytes of another. Two real
documents, both appending about 9 KB:

- a signed contract: `/DSS`, a `/VRI` and seven streams, and the catalog gained
  `/DSS` — the certificates and revocation records a signature needs in order
  to still be checkable years later. Nothing a reader sees changed.
- a document a second person signed: a `/Sig`, an `/Annot/Widget`, and a
  rewritten page — because the new signature field has to be listed on it.

There is now an **Appended** row directly under Covers saying which of those it
is, and whether any page was rewritten:

    Covers:   everything up to the signature, and 8.9 KB (9,101 bytes) were appended afterwards
    Appended: the certificates and revocation records a signature needs to be
              checked later, and no page was rewritten

It is read by parsing the document twice — once truncated to where the
signature's range ends, once whole — and comparing the two object tables.
Scanning the appended bytes instead is cheaper and wrong: a revision's body can
be one compressed object stream with no object header anywhere in the file, and
the scan that was tried first reported three objects as rewritten that the parser
says were never touched.

**It reports and does not conclude.** It never says an append was permitted,
harmless, or a modification. The page count is stated as what it is — a page
object was written again — because a page can be rewritten for reasons that
change nothing on screen.

An append this cannot decompose is reported as unreadable, never as an empty one:
an appendix with no objects in it would render as an append that changed nothing,
which is the reassuring answer and the wrong one.

Costs +3.56 ms on a 126 KB signed document, measured, and only for a document
that has an append to describe. Nothing on the path to opening a file asks for
it.

### Fixed: Document properties overstated what a signature leaves uncovered

The Covers row read *not the whole file — 73 KB (74,637 bytes) lie outside the
signed range* on an ordinary signed contract. Every digit was right and the row
was misleading, because **65,536 of those bytes were the signature's own
container**. A detached signature cannot cover its `/Contents` — the value
holds the hash of the bytes around it, so it cannot be among them — and that
hole is in every signed PDF ever written.

What had actually been written after the signature was 9,101 bytes. The row now
says so:

    Covers: everything up to the signature, and 8.9 KB (9,101 bytes) were appended afterwards

The good case changed too. It used to say *the whole file*, which is false of
every signature for the same reason; it now names the container once, so the
appended case above does not read as though the container were a second problem.

This needed a new reading rather than new wording: the backend reported only how
many bytes were covered, so the panel could compute the uncovered total and
nothing finer. It reports the append separately now.

**What the row still does not tell you is what was appended.** Nine kilobytes of
signature-validation data and nine kilobytes of new page content produce the same
row today. Telling them apart means reading the appended revision and judging it,
and nothing in this panel makes a judgement yet.

### Fixed: three hyphens printed where an em dash belonged

Document properties, the update notice and the after-merge message drew a literal
`---` in the middle of a sentence — eighteen strings in all. It is how this
project's documentation writes an em dash, and it had leaked into text the window
draws.

A check now reads every frontend module with the TypeScript parser and fails on
three hyphens inside a string literal, with the two separator constants and the
console-transcript modules excluded by name.

### Fixed: an empty Results pane put its message in a different place from every other panel

"Type in the find field to search." sat higher than the outline's "This document
has no outline." and in a lighter grey, because Results wrote its message into the
notice bar above the list while the other three panels draw a placeholder where
the rows would be. All four now use the same element and the same style.

## [26.8.10] - 2026-08-25

### Fixed: upgrading from 26.8.8 on Windows stopped with an error, or installed a broken app

If you are on 26.8.8, installing anything newer walked into a wall: an
`Error opening file for writing` box naming `pdfium\pdfium.dll`, with Abort,
Retry and Ignore. Retry could not help. Ignore was the worst of the three —
the installer reported success and left an application that could open no
document at all, which is the very defect 26.8.9 was released to fix.

The cause is 26.8.8's own packaging. It wrote its copy of the PDF engine to a
*file* named `pdfium`, with no extension, which nothing loads — that is why
26.8.8 could open nothing. 26.8.9 corrected the path, and now needs a
*directory* of that name, which cannot be created while the old file is sitting
there.

This release's installer removes that leftover before it copies anything, so
the upgrade runs through without a prompt. There is nothing to do by hand, and
nothing to do at all if you have never run 26.8.8.

The step is only ever needed once, and only by machines that have run 26.8.8;
it is written down in the installer's own comments so it can be deleted when
that stops being a supported starting point.

### Fixed: marks on a turned page were drawn sideways in the saved file

Underline a line on a scanned page and the file you saved had a vertical rule
down the left of the words instead of a line under them. A strikeout crossed the
page the wrong way, a squiggle ran down the side, a stamp came out sideways at
the wrong size, and a text box was broken into a narrow column of one- and
two-letter lines. What you saw while the document was open was right; the file
was wrong.

It applied to any page the document says is turned, which is what a scanner
writes on nearly every page it produces. A highlight and a rectangle were
unaffected, being the same shape whichever way round they are.

The saved file now draws every mark the way you drew it, at every quarter turn.
Files already saved are not changed by this — the marks in them were written
sideways and are still sideways; drawing them again on the repaired build
produces the right file.

### Fixed: the README never mentioned three things this can do

Choosing a colour for a mark, following a link and coming back, and the sidebar
tab that lists your own marks: all three shipped, and the README described none
of them. They are described now.

They had gone unmentioned rather than gone stale, which is why nothing found
them. The check on that document could only refuse a claim that a feature is
*missing* — so a capability nobody thought to write down was invisible to it.
It now runs the other way as well: every command the application offers is
either described in the README or listed, by name and with a reason, as
deliberately left out. A capability added tomorrow turns that red until somebody
decides which it is.

The check that was there could not see eleven of the seventy-seven commands at
all, including all four stamps — it looked for their names in the source, and
those eleven names are assembled while the application runs. It reported a clean
result on a planted claim that stamps do not exist, which is the exact mistake it
had been written for a fortnight earlier. It asks the application now instead of
reading the code.

### Added: Merge documents

Pick any number of PDFs and get one file holding this document followed by all
of them. `Merge documents...` in the palette and in the File menu, beside
`Extract pages...`, whose shape it borrows: it reads the working document and
writes elsewhere, so nothing is journalled, nothing is dirty and there is
nothing to undo.

The open document goes in **as you have it** — edited, marked up, with deleted
pages gone — because it is built through the same writer `Save a copy` uses. The
other files go in as they are on disk, because they are not open and there is no
working document for them to have.

Three things a merge has to get right, none of which fails loudly when it is
wrong:

- **Every incoming page takes its size, box, resources and rotation with it**,
  even where the file states those on the group of pages rather than on the page.
  A merge that copies the page alone produces one that inherits the *destination's*
  size instead — so it lays out at the wrong paper with the wrong fonts rather
  than failing.
- **Object numbers are renumbered past the destination's.** Both files number
  from 1, and a reference that is not moved with its object does not break: it
  resolves to whatever the destination holds at that number.
- **A page is copied without the tree above it.** Following a page's references
  reaches its parent, then the catalog, then the whole file, which is every other
  page and the form fields with it.

What does not come across: the merged-in documents' bookmarks, named
destinations, form fields, attachments and metadata. This document's own
bookmarks survive. Links *inside* a merged document keep working — every page
of it comes across, so a link that names one still finds it — and a link that
addresses a page by name does not.

A merge is refused rather than written when it would silently lose something: an
encrypted document among the inputs, which a rewrite cannot keep encrypted and
which is named in the refusal, or a destination that is one of the files going
in. It reports how many pages it wrote and how many documents went into them,
because unlike a copy there is no other way to see that every file was read.

### Fixed: a rotated page whose size comes from the page tree is laid out wrong

A PDF lets a page take its size from the group it sits in rather than stating it
itself, which is what a producer does when every page is the same size. PDFium —
the engine tpdf renders with — reported the wrong size for such a page when it
was also turned a quarter: the width twice instead of the height and the width.
It was right when the page stated its own size, right when the page was upright,
and wrong only for the combination.

What you saw was a page laid out square, at a shape nothing on it matched, with
most of the content clipped off the sheet. Nothing reported an error. A scanned
landscape document is the ordinary way to end up with one.

tpdf now works the size out from the document's own page tree and hands it to
the engine before the page is drawn, so the page, the text you can select, and
anything you mark on it all line up again. On a document that states its own
sizes — which is most of them — nothing changes and nothing extra is read.

### Fixed: a skip message pointed at a script that cannot produce the fixture

`make_incremental_pdf.py` derives `incr-xrefstream.pdf` from `text-heavy.pdf`, and
when that file is absent it told the reader to `run make_text_pdf.py`. That script
writes `text-base14`, `text-truetype`, `text-cid` and `text-marked`, and none of
them is `text-heavy.pdf` — which no script writes at all. It is the reading
`ci_fixtures.py` corrected in its own list on 2026-08-19, surviving in one more
place, and it sends whoever hits the skip to run something that cannot help. The
message now says the fixture is a real document supplied by hand.

### Fixed: an extract from a file that changed said nothing

`Save a copy` tells you when the file underneath moved while you had it open, so
that you know the copy was built from the newer version. `Extract pages` did the
same work and discarded the answer — while the code's own comment said the
reader "is told the same way". They are now.

### Fixed: two edits made close together could leave the window showing the older one

Every edit is a separate request to the part of tpdf that owns the document, and
the replies could arrive out of order — a thumbnail dragged while a note you
had just committed was still in flight. Whichever reply came back last is what
the window drew, so the page list or the marks panel could go back to how it was
one edit earlier, and stay that way until the next edit happened to correct it.

The saved document was never wrong: what a save writes is read out of the model,
which was ordered all along. Edits are queued now, so a reply cannot be adopted
after a later one. They are queued rather than dropped, because refusing the
second edit would lose the edit you just made.

### Fixed: one very long note made every edit after it slow

A note can be pasted rather than typed, and there was no limit on how long one
could be. tpdf re-wraps every text box in the document each time the document
changes, so a single enormous note made every later rotate, mark or undo pay for
it again — seconds at a time, with nothing else able to proceed while it did.

Two things changed. Breaking a long unbroken word is now one pass over it rather
than one per line, which is the same lines out of the same arithmetic and no
longer costs the square of the note's length. And a note is refused above 65,536
characters, with a message saying how long the one you offered is. That is a long
chapter; nothing anyone types reaches it.

### Fixed: nothing said why Save had been refused

When tpdf cannot take a fingerprint of the file under an open document — it was
removed, or is not readable — Save is refused for that document for the rest of
the session, on purpose: without a fingerprint there is no way to tell whether
the file changed underneath you.

The line explaining that went to standard error, and an application started from
Explorer, the Dock or a file association has no standard error. So the refusal
was visible and its reason reached nobody. It goes to tpdf's log file now, which
is the one diagnostic in the application whose absence a reader would notice.

### Fixed: asking for the uncontained engine switched off the line that says so

tpdf parses documents in a separate, contained process, and `TPDF_BACKEND=in-process`
turns that off — something to do while measuring, never otherwise. The startup
marker and log line that record an uncontained run were emitted only where the
platform has no contained mode to begin with. So the one route that is a
deliberate choice, and the one that cannot be seen from inside the running
application, was also the one that left no trace. Both routes are recorded now.

### Changed: three more bounds on numbers a document, or the window, can hand us

None of these has a symptom to describe: they are refusals where there had been
none.

- **Reading who signed a document** walked the form-field tree with a bound on
  depth and none on how many entries it had visited. A file whose field arrays
  point back at each other costs work out of all proportion to its size. It is
  bounded by node count now.
- **Finding where a signature's blob ends** ran before the size cap rather than
  after it, so the cap governed the answer and not the work — which is the
  opposite of what the threat model said. That document is corrected too.
- **A mark's corners and stroke points** were taken as sent. `1e40` is valid
  JSON, is infinity by the time it is a number here, and gets written as `inf`
  into the middle of a page's drawing instructions. Refused now rather than
  clamped, for the reason a moved mark is already refused: a mark quietly put
  somewhere else is not the mark that was drawn.

### Fixed: the second of those bounds made the test for the first one unable to fail

The cap on a signature's `/Contents` — the most attacker-chosen bytes in a PDF,
handed straight to a certificate parser — had a test written for exactly the
case of somebody deleting it. Putting the new bound in front of the walk made
that test unable to notice: the two refuse in the same way, returning nothing
and counting the same limit, and the size the test asked about is caught by the
new one first. So the guard was still there, still correct, and no longer
covered by anything.

Nothing about the shipped behaviour changed and nothing was ever wrong for a
reader. It is recorded because of how it was found: the mutation table, which
breaks the code on purpose and asks whether the tests notice, is the only
instrument in this repository that could have said so — a green suite says the
same thing either way. It is also the second time a change that only made things
stricter has quietly removed the cover from the check beside it.

### Fixed: the window check for how a comment is drawn had never once run

The check that says a comment is painted as a bubble inside its own box, rather
than as a plain filled rectangle, reported *not applicable* on every document it
was ever pointed at. It asked for a sample of the middle tenth of the mark's
height, and it gave that mark a box twenty points tall — two points to sample,
where the sampler refuses anything under about two pixels. So it declined, on
every fixture, at every zoom.

The name was still in the list of checks, which is what made it invisible: the
run compares the *set* of names it reports across documents, and a check that
skips is in that set. It was found by aiming a mutation at the thing it watches
— the harness refused to start rather than report the mutation as uncaught,
which is the verdict that would have read as a gap in the tests instead of a
gap in this one check.

The box is ninety points now, which is what the text box beside it uses and for
the same stated reason. The check runs and passes on `outline-simple.pdf`,
`comments.pdf` and `multilingual.pdf`, and a second check came back with it —
*no two kinds look the same* needs every kind sampled, so the comment's skip had
been switching that off too. Two more checks now run on each of those documents
than did before.

Nothing a reader sees changed. What changed is that if a comment ever starts
drawing as a red block, something will now say so.

### Fixed: a check that timed out could then wait forever anyway

Internal, and it cost an hour of a release to find. The window check bounds each
run at seven minutes so that a hang ends as a failure rather than as a wait
nobody is watching. The bound fired exactly on time and the run still sat for
twenty-nine minutes, because of what happens *after* it fires: the code kills
the application and then waits to collect its output, and that second wait had
no bound of its own.

Waiting for output is not waiting for a process. A pipe stays open as long as
anything that inherited it is alive, and tpdf's worker processes inherit theirs
from the application — so a worker that outlives the application holds the pipe
open, and a wait with no limit waits for it. That is what happened: the
application had exited and one of its warmed-up workers had not.

The wait is bounded now and gives up on the output when it elapses, which loses
nothing — the partial transcript is captured before any of it. What the fix
deliberately does not do is close every tpdf on the machine, which would
certainly have caught it and would also have shut a reader's own open document.

The worker outliving its parent is the other half, and it is a claim in
`docs/THREAT-MODEL.md` that now has a counterexample rather than a measurement.
Both are written up.

### Fixed: a test that failed about once in every 256 runs, on correct code

Internal, and it stopped this release once. tpdf reads a digital signature's
raw block out of a PDF, and one test checks that a block already in the strict
encoding comes back byte for byte. It built the answer it expected by scanning
backwards for the last byte that is not zero — which is the very shortcut the
code was changed to stop using, because a block whose own final byte is a zero
gets one byte trimmed off it that way.

The signed test files are generated fresh on every run, so that final byte is
effectively random. Roughly one run in 256 per signature produces a zero, the
expected answer is a byte short, and a correct reader fails. That is what
happened: the same commit passed a rehearsal and failed the real thing forty
minutes later, on one of the two signatures in one file.

The expectation now comes from the block's own header, which states where it
ends. Proved both ways: a file patched so both signatures end in zero
reproduces the failure exactly and now passes, and a byte planted after the
stated end still makes it fail.

### Changed: one home for each thing that was written out several times

Internal, with nothing to see from the outside. The bound on decompressing a
document's streams had six copies that agreed by accident; the ink width had two;
the "nothing here yet" line the three side panels draw had three. The temporary
directory four test modules each defined had two versions that left the process
id out of the name, so two test binaries running at once would delete each
other's.

The overlay that draws your marks ended in a catch-all that painted any kind
nobody had written a branch for as a plain filled rectangle — a wrong picture
rather than a missing one, and nothing could go red about it. It is exhaustive
now, so a new kind of mark is a compile error there instead.

Two documents were corrected against the code rather than the other way round:
the threat model numbered two of its residual risks `13`, so every reference to
one by number was one out, and its table of commands that write files said four
where there are five. Four counts in prose that had drifted were removed rather
than corrected — each of them has a command that answers it.

## [26.8.9] - 2026-08-24

### Fixed: the installed Windows build could not open any document

The bundler shipped PDFium under the wrong name. `tauri.windows.conf.json` mapped
`vendor/pdfium/bin/pdfium.dll` to `"pdfium/"`, and a trailing slash there is a
**rename**, not a directory — so the install directory held one file called
`pdfium`, with no extension, and `pdfium_library_dir` found no `pdfium.dll` in
either place it looks. The worker's bind failed, the worker exited 1, and every
document — by every route — reported `worker stopped answering (exited with 1
(0x00000001))`.

It was invisible from this repository because the first place the app looks is the
dev tree, baked in at compile time: an installer built on the development machine
finds the repository's own library and works, while the released binary carries the
CI runner's path, which exists on no machine that installs it. The macOS half of
the same map had been fixed on 2026-07-31 and the Windows half deliberately left
alone, on a prediction that Windows survived it. It does not.

Three changes, and only the first is the bug:

- The Windows map names the file, exactly as the macOS one does.
- A test pins both maps against the name the app looks for, reading both configs
  from whichever host runs — a Mac never parses the Windows config, which is how
  one twin kept a bug the other had fixed. Proved by mutation in both directions.
- A worker that cannot load PDFium now **answers** requests with a sentence a
  reader can act on instead of exiting. Its own message goes to stderr, which a
  GUI process does not have, so the exit code was all anybody could see. The open
  path also records the failure in the diagnostics log, which until now stayed
  empty through a session in which nothing could be opened — indistinguishable
  from a session with nothing wrong.

Anyone already on 26.8.8 can unstick it without waiting for a release: copy
`pdfium` to `pdfium.dll` beside `tpdf.exe` in the install directory and restart.

### Fixed: a control that could not be broken by the one mutation aimed at it

`control: paper no mark was placed on renders identically` is what makes every
coverage reading in the mark-agreement phase mean anything: it reads a band of
the page no mark was placed on and requires it to be identical, so that a render
differing everywhere cannot pass as agreement. One mutation named it, and that
mutation could not redden it — it padded `/Rect`, while the ink is drawn from
the quads, so the box moved and no pixel did. It had survived twice, and the
correction between the two attempts changed the direction of a movement that was
never happening.

A second mutation now drops every quad's lower edge to the page origin, which
moves the ink with the box and reddens the control — measured, `-> 2 red`. The
first is re-aimed at the check it does redden, the coverage reading that had been
reporting 83.0% on screen against 0.0% in the file all along.

### Added: a gate that refuses a front-end mutation which cannot go red

`mutate_frontend.py` runs vitest over a hand-kept `TEST_FILES`, and a suite
missing from it never runs — so a mutation aimed at it can only report
SURVIVED, which reads as a gap in the tests rather than a mistake in the
harness. The harness refuses to start when that happens, and has caught it
twelve times since 2026-08-17 without ever printing a false SURVIVED. It just
cannot answer until a full control pass has run, so each catch costs a run
already in progress — seven mutations refused while `26.8.8` was being cut.

The new `mutations` gate asks the same question against the same source of
names, in about twelve seconds, before anything is edited. Its other half is
`UNMUTATED`: every suite vitest collects is either run under mutation or
excluded with a reason, so a file that is neither is a finding. Its first run
found `viewer.test.ts` listed twice.

Nothing about what the harness runs has changed.

### Fixed: the release page described a narrower product than the release it was on

The notes GitHub shows beside the installers are a literal in the release workflow,
deliberately — reading them out of `CHANGELOG.md` would let a tag pick up a heading of
the wrong shape. The cost is that nothing can make them stale except nobody reading
them, and `26.8.8` was published with **stamps** still listed under *what it is not,
yet*, one release after they shipped, no mention of opening a document behind a
password, and an eraser described as taking ink only. The page itself was corrected
before publishing; this is the same correction in the workflow, so the next release
does not repeat it.

## [26.8.8] - 2026-08-23

### Fixed: Back and Forward were offered when there was nowhere to go

Both were greyed only by "is a document open", so the menu bar offered them on a
document nobody had jumped in and pressing one did nothing. They now grey when
the jump history is empty in that direction — and the history is announced on
every change, which it was not: a jump from a link said so, and the identical
jump from the outline, a search result or a comment said nothing, so Back could
stay greyed with somewhere to go.

### Fixed: two file operations ran on the wrong thread during a save

The last step of a save — verifying and renaming for a rewrite, writing and
reading back for an append — ran on the thread that also serves the window's
messages, rather than on the pool every other part of a save uses. On a large
document that is a hash of every byte, or a whole-file parse, in the way of the
interface. Both are on the pool now. Nothing you can do was different; a very
large save could make the window stop answering for the length of it.

### Changed: a doc comment that documents nothing is now refused by a gate

Thirty-one comments in the frontend had been separated from what they describe
by a later insertion, so they documented nothing — silently, because two of
them in a row is legal and only the last one binds. One of them was a twelve-line
argument against a feature that had since been built. All were repaired, and the
rule is now checked on every commit.

### Fixed: ten mutations could not report on the tests they were written for

Both found by running the front-end mutation table while cutting this release, and
both of the same shape — a check that could not answer, in the tool whose whole job
is to say the tests can fail.

Seven of them, all written for opening a document behind a password, named tests in
two suites the harness had never been told about. It refused to start rather than
calling them survivors, which is that guard working exactly as intended and the
twelfth time that list has been forgotten. The two suites are listed now, and all
seven go red at the test named for each.

The other three were condemned by the harness itself, reported as *"this harness
cannot read its own output"* — off by exactly one, every time. It cross-checks the
failing test lines against the count in vitest's own summary, which is the right
thing to check, and it was counting distinct *names* against a count of *tests*.
Thirteen test names in this repository are defined in two files at once, so any
mutation reddening two of them looked like a broken reporter and was in fact a
mutation the suite had caught. The count and the names are separate quantities now.

Nothing you can do is different. What changed is that all 412 front-end mutations are
proven rather than 409, and the three that were not are the eraser and the box tool.

### Fixed: the README and the threat model each described a narrower product than this one

Both were re-read against the code while cutting this release, which is the step
that exists for it. The README never listed **stamps** at all — an earlier fix
had removed the claim that they could not be made and never added the claim that
they could — said nothing about opening a document behind a **password**, and
still said an encrypted source is refused rather than saved, which stopped being
the whole truth when marks became appendable to one. All four corrected.

`docs/THREAT-MODEL.md` had a sharper error. Its residual-risk list recorded that
a save which only adds marks is prepared in a sandboxed worker now, and read as
though the whole append had moved there. Only the preparation did: the check that
the written file parses and kept its pages re-reads that file in the application
process, on the async runtime rather than the blocking pool the three other
writers use — and the previous revision of that file is the document you opened.
Nothing you can do is different; what changed is that the document now says so.
Two commands added since the last release — moving a mark, and turning a dragged
rectangle into a crop box — had no entry at all and now have one.

### Changed: the eraser takes any mark, not only a drawing's strokes

**Erase marks...** in the Edit menu and the right-click menu, renamed from *Erase
drawing...*. Arm it and drag across the page: a drawing loses the strokes the nib
crossed and keeps the rest, exactly as before, and every other kind — a
highlight, an underline, a strikeout, a squiggle, a box, an ellipse, a text box,
a stamp, a comment you placed — has no parts to lose, so the nib takes it whole.

Until now those could be taken off by one route only: press the mark, wait for
its note box, choose **Remove mark**. That still works and is still the precise
one — it acts on the mark you have named, which is what you want from a menu
chosen with the pointer somewhere else. The eraser is the aimed one, and it is
the only way to take a highlight off without opening a form first.

What the nib takes is decided by the mark's rectangle rather than by its ink, so
a box erases from anywhere inside it rather than only along its border. A press
counts as a sweep of no length, so you can click a mark away without dragging.
Nothing is sent until you lift the pointer, and Escape mid-sweep puts everything
back — while you drag, whatever the nib has taken simply stops being drawn, so
the page shows you what you are about to lose.

It reaches your own marks and nothing else. A comment that came with the file is
never touched by it, because there is no command that could undo taking one.

The status line counts both: *Erasing: 3 strokes, 2 marks* where it used to be
able to say only strokes.

### Added: crop a page by dragging a rectangle

**Crop page by dragging** in the Page menu, or from the command palette. Choose it
and the pointer becomes a crosshair; drag out the part of the page you want to
keep, and that becomes the page. Escape puts the tool away, and a click that never
moved leaves it armed rather than cropping to nothing.

While you drag, everything outside the rectangle is darkened — so what stays
bright is exactly what the page becomes, rather than a dashed outline that leaves
you to work out which side survives. Between arming the tool and pressing, the
status line says *Crop — drag out what to keep*, so choosing it from the palette
and then looking away does not leave you with an unexplained crosshair.

**Crop page to content** is unchanged and still the better answer when it fits: a
scan, or an article whose margins are wider than its column. Dragging is for what
a measurement cannot decide — a figure out of a plate, one column of two, a scan
with a hand in the corner.

The crop is the same crop either way: undoable, carried when the page moves, and
written into a saved file as a real `/CropBox`. A second crop replaces the first
rather than cropping the crop, and **Reset page crop** puts the file's own box
back whichever way the crop was made.

### Fixed: the README said stamps could not be made, one day after they shipped

The *Not built yet* list is checked by a gate for exactly this, and the gate could
not see it: each entry names the command that would exist if the feature did, and
stamps shipped as four commands (`edit.stamp.approved` and three siblings) rather
than as the one name the entry had guessed. The crop entry was wrong the same way
at the same moment. Both are corrected, and the README now says what that check
does and does not cover.

### Added: stamps

Mark a document APPROVED, CONFIDENTIAL, DRAFT or FINAL. Pick one from the Edit
menu or the command palette, then drag out where it goes — the same gesture as
a box or a text box. The word is set to fill the rectangle you dragged, so a
large stamp is a large word.

They are written as real `/Stamp` annotations, so Acrobat and Preview show them
as stamps rather than as a drawing, and they carry the standard name for the
word as well as the picture.

### Added: a check that a mark looks the same after you save it

Nothing compared the mark you see while a document is open with the mark that
ends up in the file — two different pieces of code draw them, and each was
only ever checked against the numbers it was given rather than against the
other. The check now makes one mark of every kind, reads what is on screen,
saves the file, opens it again and reads that.

Eight of the nine kinds come out exactly the same colour. The ninth is a
comment, and it does not: the colour you pick is written into the file
correctly, but tpdf's own page renderer draws comment icons in its own yellow
and ignores it. So a comment you colour looks right until you save and reopen
it. That is not fixed here — fixing it means drawing our own icon, which then
looks foreign in Acrobat and Preview — but it is now known and written down
rather than waiting to surprise somebody.

### Added: Windows can print a range of pages

The print panel's **Pages** field was greyed out on Windows, so a print was the
whole document or nothing. It works now: type "2 to 4" and you get pages 2 to 4,
with your highlights, comments and crops on them, the same as on a Mac.

It was disabled rather than ignored — two numbers tpdf never filled in, which
Windows reads as "this document has no range worth typing", so nothing ever went
wrong and nothing was ever reported. Asking for a range this document does not
have is refused rather than quietly trimmed to fit.

Whether asking for several copies works is left to the printer driver on
Windows: tpdf does not produce the extra copies itself.

### Added: a document behind a password can be opened

Until now an encrypted PDF could be chosen from the file dialog and then not
opened, by any route — tpdf diagnosed it correctly and said so, in a sentence
that ended *"and tpdf cannot ask for one yet"*. It asks now: a locked document
brings up a prompt, the wrong password says so and lets you try again, and the
right one opens the file and everything in it — rendering, search, text, the
outline, comments, links and the properties readout.

The password is kept for as long as the document is open, because it has to be:
tpdf parses in several sandboxed processes and starts new ones as you read, and
each of them meets the same encryption. Without that, a locked document would
show the page you were looking at and refuse the next one. It is not written
anywhere, and it goes when the document closes.


### Added: a mark can be saved onto an encrypted document

A highlight, a note or a comment on an encrypted PDF is saved now, and the file
stays encrypted — it still needs the same password afterwards, and it still
refuses to open without one. What is written is an update appended to the end of
the file, so every byte that was there before is untouched.

Deleting, moving, rotating or cropping a page of an encrypted document is still
refused, and now says so. Those need the whole file rewritten, and rewriting one
would drop the encryption.

### Fixed: some encrypted documents were saved with their encryption removed

A PDF encrypted against *editing* rather than reading — the kind that opens with
no prompt but restricts printing or copying, which is most of the encrypted files
people actually meet — was not recognised as encrypted when saving. Saving a
copy of one, or saving over it, produced a file with the encryption and every
restriction silently gone.

The guard that was meant to stop this was in place and had a test. It asked the
wrong question: the PDF library removes the encryption marker from a document as
soon as it opens it, and it opens this kind without being asked, so by the time
the guard looked there was nothing left to see. Documents that ask for a password
were refused correctly throughout.

### Fixed: the properties panel said those documents were not encrypted

Same cause, one panel over. A document encrypted with an empty password showed no
Security section at all, so a reader was told a restricted file carried no
restrictions. It now shows the method, the revision and all eight permissions for
every encrypted document, whether or not it asked for a password.

### Fixed: printing part of an encrypted document produced an unencrypted copy

Printing a page range of an encrypted PDF, or printing one turned, rebuilt the
document without its encryption — and that copy is what reaches the print
panel, and what Print to PDF writes to disk. Printing the whole document was
never affected: the file is handed over exactly as it is.

Doing this correctly is not possible with the library that writes the job, so a
page range of an encrypted document is refused now and says why. Print the whole
document instead.

### Fixed: comments, links and properties were empty on a password-protected document

A document opened with a password rendered and searched correctly while its
comments panel, its links and its properties readout came back empty — the
password reached the renderer and stopped there, and the parser that answers those
questions was reading a document it could not decrypt. Empty is the reassuring
answer, which is why nothing looked wrong.


### Fixed: ten tests over the save path had never run outside one machine

No behaviour change, and the reason it is worth an entry is that it was invisible.
Ten tests covering what stops a save from damaging a file — the checks that the
file is still the file, that an update was built against the length it is being
written after, and that a failed append puts the file back — asked for a
fixture that no script produces. Without it they returned before their first
assertion, on this machine and on both CI runners, and a test that returns early
is counted as passing. Deleting the guards they cover left every one of them
green.

They now use a fixture the build can generate, so they run everywhere. The
guards themselves were correct throughout; nothing was wrong with the code, and
nothing outside one developer's machine could have told you that.

### Changed: a very large document saves the slow way instead of not at all

Adding a highlight to a document over 256 MiB now rewrites it rather than
appending to it. That is slower and it loses a property worth naming — an
append leaves the previous revision byte for byte intact, so a validator can
still show what an existing signature covered, and a rewrite does not. It is
the better of the two outcomes actually available: measured on Windows, a
361.9 MB scan could not be saved **at all**, because preparing the append needs
about three times the file's size in memory and the worker holding the document
is capped at 1 GiB. The bound applies on macOS too, where the worker has no
memory limit at the kernel and an unbounded parse is bounded by the machine.

256 MiB is a judgement rather than a measurement — the ceiling measured here is
around 350 MB on one machine with one PDF engine and one document's mix of
content, so the bound sits well under it. It rises when the append stops
carrying a discarded copy of the previous revision; `docs/PLAN.md` §3 has that.

### Added: the worker's memory is readable on Windows, where the limit is real

The check that reads how much memory a worker is using ran on macOS and was
skipped on Windows, on the grounds that the job object caps memory in the kernel
so there is nothing to poll. True, and backwards: a limit is what makes the
reading worth taking, because the question is how close the worker came to being
refused. It now reads the peak commit charge — the quantity the limit is
actually charged against — and the probe reports the headroom, with a warning
when it runs thin.

### Measured: what the append costs a Windows worker, rather than what it should

No behaviour change. The append shipped on a reasoned margin: the document's
mapping is not private memory on Windows, so the figure to compare against the
1 GiB limit looked like the 667 MB the append adds rather than the 1029.8 MB the
worker reaches. Measured, the worker peaks at **1027.8 MB** and the margin is
**4.3%**, not 35%. The mapping really is outside the limit; it was outside the
macOS figure too, so subtracting it was subtracting a term that was in neither.
Both platforms turn out to report the same three numbers to within 0.2%.

### Measured: what preparing a save costs, and what that rules out

No behaviour change. Moving the rewrite into the worker as well was the next
step, and measuring first is what stopped it: a rewrite's output buffer is the
size of the file, so a worker asked to hold one for a 337 MB scan would need
roughly another file's worth on top of what it already holds — and a Windows
worker is capped at 1 GB of committed memory by its job object. The design that
looked simplest, because it needed no platform-specific code, is the one the
measurement rules out. `docs/PLAN.md` §3 has the table and the re-ranked options.

The same measurement raised an open question about the save that *did* move, and
it is recorded rather than answered: on macOS a worker holding that document
reaches 1029.8 MB of footprint, of which the append adds 667 MB. Windows counts
committed memory rather than footprint and does not count the document's mapping,
so the margin should hold — but that is reasoning, and nobody has run the probe
against a large document on Windows. `BUILD.md` says so beside the command.

### Changed: saving your marks no longer parses the document in the app process

Every path that writes a document used to read it with `lopdf` inside the process
holding your window, your unsaved edits and your filesystem access. A PDF is
attacker-controlled input — that is the premise this whole application is built
on, and it is why rendering has run in a contained worker process since before
there was a viewer — so a document crafted to make that parser spin presented as
an application that had stopped responding, and took the unsaved journal with it.

The ordinary save — adding highlights, comments, drawings, shapes — is now
prepared in the worker that already holds the document, which has no filesystem
access, a deadline, a memory bound and a restart, and which had already parsed
that document for its comments and links. What comes back is a few hundred bytes
and two numbers; every decision about the file on disk stays where it was.

Nothing about this is visible in use, which is the point. What is measurable is
the boundary: `worker-probe` now has a contained worker build the update section
for a 775-page document — 865 bytes — appends it to the file and re-reads the
result as a 775-page PDF.

A save that *rewrites* — because you deleted, moved, turned or cropped a page —
still parses in the app process, and so do Save a copy and Extract. The obstacle
there is the answer rather than the question: an update section is kilobytes and
fits in a reply, and a rewritten document is the whole file. `docs/PLAN.md` §3
records the three ways out and which is worth trying first.

### Fixed: two ways a save could damage a file it was not asked to write

Both found by an independent read-only review of the whole tree, and both are
reachable without doing anything unusual.

- **Saving over a document that had been replaced by a different one of the same
  size appended to it anyway.** The guard before an append compared the file's
  length and nothing else, while the data structure it was reading from carried a
  full fingerprint — length, modification time and a digest of every byte —
  that no code ever read. A sync client or another editor landing a distinct
  revision of the same size between the moment you pressed Save and the moment
  the bytes were written would have had this save's byte offsets appended to an
  object graph they were never computed for, producing a file that opens and is
  wrong. It now compares the length *and* the modification time recorded when the
  save was prepared, through the open file rather than by looking the name up
  again — the same check a full rewrite has always made before its rename. A
  replacement that preserves both, which is what `cp -p` does, is still not seen
  by either path: catching it means reading and hashing the whole file a third
  time, 582 ms of a 637 ms save on a 337 MB scan, and holding one save path to a
  stricter standard than the other is a worse defect than the one it closes.
- **A save could truncate an unrelated file beside the one you named.** Every
  save staged its bytes at one predictable temporary name derived from the
  destination, and wrote it with a call that overwrites whatever is there and
  follows a symlink. Saving `report.pdf` therefore destroyed an existing
  `report.tpdf-partial`; a link planted at that path sent the bytes elsewhere
  entirely; two saves aimed at one destination shared a staging file and could
  delete each other's work; and the cleanup removed that path whether or not the
  save had created it. Staging now uses a fresh name per save and creates it
  exclusively, so a name already taken is skipped rather than overwritten.

Two smaller things went with them. Everything an in-place append does — the
check, the writes, reading the result back, and cutting the file back if anything
fails — now goes through one open file rather than four separate lookups of one
name, so a rename arriving mid-save cannot land the recovery on a file that was
never ours. And if the name does stop pointing at the file being written, the save
says so instead of reporting success: the edits are complete in the file that had
that name when the save began, and nothing that has it now is touched.

### Changed: a staged save reaches the disk before the rename

The temporary file is flushed to storage before it is renamed into place. Without
that the atomicity was a claim about the directory entry only — a crash just
after the rename could leave the new name pointing at a file of zeros, which is
worse than either outcome the staging split exists to guarantee.

### Changed: release gates run with no authority to write

The release workflow's quality-gate job installed and executed third-party Python
from the network, resolved at the moment the job ran, before any gate — with a
repository token that could write. It now declares read-only access of its own,
checks out without leaving a usable credential behind, and installs exactly the
versions named in a committed file. The same pinning applies to ordinary CI, where
it also makes fixture generation reproducible. The check that keeps the two
workflows' gate jobs identical now asserts all three properties, having previously
compared only what the steps executed.

### Fixed: the README described an older product

It said editing had just begun, listed drawing, shapes, text boxes and squiggly
under *Not built yet*, and stated that the open file is never modified in place —
which stopped being true when Save in place shipped. Exact counts of traps, crates
and bundled libraries have been removed rather than corrected; every one of them
had drifted, and the files they describe carry their own.

A new check refuses a *Not built yet* bullet that names a command the application
actually registers, so that list cannot go on describing an older product. It is
deliberately one narrow claim: an assertion that something is *absent* is the one
kind of prose a registry can contradict, and the rest of the page is a step in the
release checklist rather than a check that pretends to more than it does.

### Fixed: a drawn shape landed on the wrong page, or nowhere at all

- **A box, an ellipse, a text box or a drawing was written to the page *after*
  the one it was drawn on — and one drawn on the last page was dropped with no
  message at all.** Reported from use as shapes vanishing when the button came
  up. The viewer reports which page a gesture happened on by the model's own
  name for it; the call that made the mark treated that name as a position in
  the running order and looked the name up a second time. An unedited document
  numbers the first page 1 and the first position 0, so the two were always one
  apart, and past the end there was nothing to find.
- Nothing was red at any layer: each side was right about its own half, and the
  join between them lives in a file no unit test imports. A page's name is now a
  distinct type from its position, so handing over the wrong one is a compile
  error rather than a mark on the wrong page.

### Changed: placing a comment asks where

- **Add comment now arms the pointer instead of dropping a bubble in the
  corner.** It used to place the comment at the top-left of whatever of the page
  was on screen, which reads as a command that ignores where you are looking.
  Choose it, and the next press on a page puts the comment there.
- **A dashed ghost of the bubble follows the pointer** while the tool is armed,
  at the size and place the comment will actually take, so there is no guessing.
  Escape puts the tool away; Enter places the comment at the old spot, which is
  what a reader who reached the command from the keyboard needs.
- **The status line names the armed tool** — *Comment — click to place*,
  *Box — click and drag* — and how to cancel it. Arming a tool used to change
  nothing on screen but the cursor.
- Right-clicking the page and choosing *Add comment* still places it at once,
  since that gesture has already said where.

### Changed: saving a marked-up document adds to the file instead of rewriting it

- **A save that adds nothing but marks now appends to the file**, leaving every
  existing byte where it is. On a 337 MB scan that is **839 bytes written
  instead of 337 megabytes.** A document in a synced folder is no longer
  re-uploaded whole every time a highlight is added, and the revision that was
  there before survives byte for byte inside the new file.
- **It is not noticeably faster, and it was expected to be.** The plan predicted
  8.2×; measured end to end it is 1.1× on that scan and slower on a small
  document. Nearly all of a save's time on a large file goes on hashing it to
  check it has not changed underneath, which both ways of saving pay. The
  reason to append is what it writes, not how long it takes.
- Anything else — a deleted page, a page moved or turned or cropped — is
  written the way it always was, by rewriting the document. That boundary is
  where the evidence stops rather than where caution does.
- The appended file is read back and checked before the save is called done,
  and anything that fails puts the file back exactly as it was.

### Fixed: printing now puts on paper what is on screen

- **A highlight, a note, a box or anything else a reader marked never reached
  the printer.** Nor did a crop: a page cropped to its content printed at its
  full size, and the print preview showed it that way too. Both had been true
  since marks existed.
- Two causes. A cropped document reported itself as *unchanged from the file*,
  so the file went to the printer byte for byte — the check that decides that
  listed marks, page count, order and turns, and had never been told about
  crops. And printing built its pages with its own code rather than the code
  that saves a document, which is the half that knows how to write a mark.
- There is one writer now. A print job of the working document is produced by
  the same code a save uses, plus the one thing a print job has and a save does
  not: the rotation the reader is viewing at. A page range typed into the print
  panel still means exactly the pages named, which is what it has always meant.

### Added: a check that a mark reaches the document

- **`scripts/mark_check.py` drives the whole chain a mark travels** — the
  command a reader chooses, the gesture on the real viewer, the callback, the
  edit model and the overlay — inside the running application, and asserts
  against what the model holds rather than against the viewer that produced the
  gesture. Nothing had ever run over that join with a document open, which is
  how the page defect above shipped with every gate green.
- Its transcript reader is proved by `--self-test`, six refusals and one
  acceptance. **The launch half has not run yet**: it needs an unlocked screen,
  and `BUILD.md` says so beside the invocation, along with the mutation that
  would prove it can go red.

### Added: drag a mark to move it

- **A comment, a box, an ellipse, a text box or a drawing can be dragged to
  somewhere else on its page.** Press it and move: the mark follows the pointer,
  with its note box, and stops at the edge of the paper. Let go and it stays;
  press Escape mid-drag and it springs back.
- One undo puts a whole drag back, rather than stepping the mark home a fraction
  at a time. A press that does not move still just opens the note.
- **Highlights, underlines, strikeouts and squiggles are deliberately not
  draggable.** Those are made of the words underneath them, so moving one leaves
  a mark over a line it does not mark and nothing to put it back against.

## [26.8.7] - 2026-08-21

### Added: a document properties dialog

- **Document properties** in the palette and at the foot of the File menu shows
  what a document says about itself: its title, author, producer and dates, its
  page count, size and PDF version, whether it carries a structure tree, and how
  many files are embedded in it. Until now none of that was reachable from
  inside tpdf at all.
- **Encryption is reported in words rather than as a number.** A document locked
  against editing shows which of the eight operations it permits — printing,
  copying text, extracting for accessibility, changing the content, commenting,
  filling forms, assembling pages, printing at high resolution — decoded
  against the security handler's revision, because revision 2 leaves four of
  those bits reserved and reading them anyway reports a document as permitting
  what it forbids.
- **Signatures are read, and nothing about them is claimed.** For each signature
  the dialog shows the signer's stated name, reason, location and date, all
  labelled as the document's own claims, together with the handler and encoding
  and any DocMDP certification level. It says plainly that tpdf does not verify
  the certificate, check who issued it, or look for a revocation.
- **The one thing it does check is coverage**: whether the signed byte range
  reaches the file's last byte. A document signed and then appended to fails
  that, and no cryptography is needed to say so. Verified against five documents
  pyhanko signed — an ordinary approval signature and DocMDP levels 1, 2 and
  3 — and by appending twenty-two bytes to one of them and watching the answer
  change.
- A document that needs a password reports that it does, and then claims nothing
  else: its properties, signatures and tagging come back as *not seen* rather
  than as absent. The security summary is still shown, because the encryption
  dictionary is plaintext by necessity.

### Added: the certificate a document was signed with

- **The signer's certificate is read**, not just the name typed beside it. The
  dialog now shows the certificate's subject, who issued it, its serial number
  and the dates it runs between. Until now tpdf showed the `/Name` entry from
  the signature dictionary, which is free text — and which a great many signed
  documents leave empty, so the line was blank for files that name their signer
  plainly one level down.
- **When the two names disagree, it says so.** The name in the certificate and
  the name typed into the document come from different places and can differ;
  that comparison is the one thing a reader could not make by eye from the rows
  above it.
- **A self-issued certificate is reported as self-issued** and not as a problem.
  Every root certificate in every trust store is self-issued, and so is one
  somebody made for themselves this morning; telling those apart needs a trust
  store, which tpdf has not got.
- **Reading a certificate is not checking one, and the dialog says which.** tpdf
  does not build a chain to an issuer it trusts, look for a revocation, ask
  whether the certificate was in date when it was used, or test the signature
  against the bytes it covers. The disclaimer under every signature now names
  all four.
- Verified field by field against `openssl pkcs7 -print_certs`, which shares no
  code with the parser, across all five pyhanko-signed fixtures.
- **A document signed by two different people is read as two signatures by two
  different people.** Every signed test document had one signature by one
  signer, so nothing could tell a reader that lists them correctly from one that
  hands both signatures the same name — which is what happens when the wrong
  certificate is picked out of a signature that carries a chain.
- **A signature grouped inside a form is found.** A PDF form arranges its
  fields in a tree, and a signature can sit two or three levels down it — which
  is how Acrobat writes one when the fields are grouped. tpdf walks the tree.
  Chrome's PDF engine does not, so a document like that shows no signature at
  all there and its signature here.
- **A signature field is named the way Acrobat names it**, by its own name and
  the names of the groups it sits inside, joined with a period —
  `top.group.Signature1` rather than `Signature1`. That matters on a form with
  more than one signature: a field's own name is unique only among its
  siblings, so a document with a `Signature1` under each of two groups gave
  both of them the same heading.
- **The certificate says what its key is for, and the dialog says so.** A
  certificate can state which operations its key may be used for — signing,
  non-repudiation, encryption — and for which purposes it was issued, such as
  email protection or code signing. Both are now shown, with any purpose this
  version cannot name given as its raw identifier rather than left out.
- **A certificate that states nothing and one that states none read
  differently.** No key usage at all means the issuer placed no limit on the
  key; an empty one means it named no use for it. Those are opposite claims and
  the dialog no longer has one line for both. An extension that could not be
  read is reported as unread, and not as one that said nothing.
- Still not a verdict: what a certificate says its key is for is the issuer's
  own word, and tpdf builds no chain to an issuer it trusts, so the disclaimer
  under every signature now names that too.

### Added: when a third party says a signature existed

- **A timestamp on a signature is read and shown.** A signature's own date is
  whatever the clock on the signing computer read, and nothing checks it. Some
  signatures also carry a token from a timestamp authority — a separate
  party's statement about when the signature existed — and that is now shown
  underneath, with the authority named.
- **Still not checked**, and the disclaimer says so: tpdf does not verify the
  token's own signature, look at who the authority is, or test whether the
  token covers this signature at all.
- A signature nobody timestamped says nothing, which is most of them. A token
  that could not be read is reported as unread rather than as absent.

### Added: what a document claims to conform to

- **A document that says it is PDF/A, PDF/UA or PDF/X now says so in the
  properties dialog.** That claim lives in the XMP metadata packet and nowhere
  else in a PDF, so until now nothing in tpdf could show it — of 41 documents
  to hand, 24 carry such a packet and 8 state a conformance level.
- **It is shown as the document's claim, not as a finding.** tpdf does not
  check a document against PDF/A and the row says so; a file stating PDF/A-3B
  may break it in twenty ways.
- A document claiming more than one standard has all of them listed. A document
  claiming none says nothing, which is most of them.
- **A metadata packet that could not be read is reported as unread.** That is
  tpdf failing rather than the document declining to describe itself, and the
  two never share a line.
- **PDFium reads the same signatures independently, and now the two are
  compared.** `signature-probe` puts our reading of a document's signatures next
  to PDFium's own — the count, the encoding, the reason, the signing time, the
  certification level, the signed byte count, and the certificate parsed out of
  each reader's own copy of the blob. Nothing in tpdf's own tests can fail for
  the reasons that comparison can.


### Fixed: signatures that were not written in DER are read at all

- **A signature whose blob uses BER indefinite lengths now reads.** The standard
  for these blobs requires DER; a signer that streams its output writes the
  indefinite form instead, which the decoder tpdf uses refuses by design. On
  such a document — and a real signed contract to hand is one — tpdf showed
  *"could not be read"* where other viewers name a signer. It now walks the blob
  and reads it: the certificate, what the certificate says the key is for, and
  the timestamp a third party attached, all of which had shipped without ever
  seeing a document of this kind.
- **Where a signature ends is read from its structure, not guessed from its
  padding.** A signature is written into a reserved span and padded with zeros,
  and the old rule scanned back to the last non-zero byte. That is wrong twice:
  a blob legitimately ending in a zero lost it, about one in 256, and a blob in
  the indefinite form lost its terminators, which are themselves zero bytes —
  measured at six bytes short on the contract above, with 8,298 bytes of padding
  behind them that no rule reading bytes alone can tell apart.
- **A blob that cannot be walked is still reported rather than passed off as a
  signature with no certificate**, on its own counter, as before.
- Nothing here verifies anything. The dialog says so, in the same words it did
  before.

### Fixed: a document that will not open now says why

- Dropping a PDF that tpdf cannot open — one that needs a password, one that
  uses a security scheme it cannot read, or one that is damaged — reported
  `worker stopped answering (exited with 1 (0x00000001))`. It now says which of
  those it is.
- tpdf had always worked out the right answer. It said it on the render worker's
  standard error, which an application started from the desktop does not have,
  so the sentence went nowhere and the reader was shown the parent's report of a
  dead child instead. Reported on Windows against 26.8.6; the same thing happened
  on macOS, where it had simply never been tried on a document that fails.

### The comments panel lists a highlight by the words it covers

- A document somebody reviewed used to open with rows reading "Highlight, no
  comment" — the file records that a rectangle was drawn and not one word of
  what is under it. A markup annotation nobody typed on is now listed by the
  words it sits on.
- The body still wins wherever somebody wrote one. Covered words are drawn
  dimmed and italic, so a sentence a reviewer wrote is never confused with a
  sentence the document did.
- Finding the words is a text extraction per page, so it is paid for by a reader
  who opens the comments tab and by nobody else — one page at a time, so it
  never queues in front of the page being read, and the rows fill in from the
  front of the document.
- A highlight dragged across a gutter reads column by column, exactly as copying
  the same drag does.
- Covered words are drawn dimmed and italic, and a window check now asserts that
  — against a row whose author really did write something, in the same paint.
  The unit tests cannot reach it: the DOM they run against resolves no styles at
  all, so `own` was the most they could ever assert, and asserting `own` is not
  asserting what a reader sees. The marks panel has had that check since its own
  covered-words work; this panel shipped without it, and a mutation that removes
  the italics survived for want of it.

### The marks panel lists a highlight by the words it covers

- A highlight, underline, squiggly underline or strikeout that nobody typed a
  note on used to appear in the marks panel as "No note". It is now listed by
  the words it sits on, so nine highlights read as nine different phrases
  instead of nine identical rows.
- What the reader typed still wins wherever they typed anything. The covered
  words are drawn dimmed and italic — the way "No note" was already drawn —
  so a sentence the reader wrote is never confused with a sentence the document
  did.
- The words are taken from the selection at the moment the mark is made, which
  is the only moment they are known: a PDF has no entry for the text a highlight
  sits on, so a mark that came back from a saved file has none and says "No
  note" as before.

### Take a mark off from the marks panel

- Each row in the marks panel now carries a remove control, and Delete or
  Backspace on a row does the same thing. Until now the only way to take a mark
  off was to open its note on the page and use the button there.
- That matters most for a mark tpdf could not place on any page. The panel lists
  those — it says "N marks are not on any page" — and every removal path went
  through the note box, which such a mark has no page to open on. They could be
  listed for ever and never removed.

### Fixed: the application menu listed "About tpdf" twice

- The macOS application menu carried two items with that name, one above the
  other. Both worked and each was right on its own: one was the platform's
  standard About panel, added by the Rust side, and one was tpdf's own, which
  writes the version into the header and is the only answer to "which version is
  this" on Windows. The platform's has been removed, so there is one "About
  tpdf" in the menu, it is the same one the command palette offers, and it does
  the same thing on both platforms.
- `scripts/menu_check.py` reads the real menu bar and refuses a menu with two
  items of one name. Nothing could have caught this before: the platform's items
  are never named in our source — the label comes from the operating system —
  and ours arrive from the frontend as data, so the two lists exist together only
  in the bar itself.

## [26.8.6] - 2026-08-20

### A sidebar panel listing your own marks

- **Show my marks** in the View menu and the command palette opens a fifth
  sidebar tab. It lists every mark you have made in the document, in the order
  you meet them reading down the pages: the note you typed, what kind of mark it
  is, the page it is on, and a swatch in its own colour.

- Pressing a row goes to that mark and opens its note, scrolling to it if it is
  off screen. The keyboard works the same way — Tab into the list once, then
  arrow around, Enter to go.

- The selection follows the page, so pressing a mark on the page highlights its
  row, and closing the note clears it.

- It is a separate tab from **Comments**, which lists the annotations that were
  already in the file when you opened it. A mark of yours can be edited,
  recoloured and taken off; a comment from the file can only be read.

### Add a text box

- **Add a text box...** in the Edit menu and the command palette, beside the two
  shapes. Drag out a rectangle and type into its note — what you type appears
  on the page, wrapped to the box.

- Set in Helvetica at 11 point in the mark's colour, so it reads as an
  annotation rather than as part of the document. Saved as a `/FreeText`, which
  Preview and Acrobat both draw — and can edit, because the annotation carries
  the default appearance they need.

- **Text that Helvetica cannot write is refused**, with a message saying so.
  That covers Greek, Cyrillic, CJK and emoji: the font a text box is set in
  holds Latin-1 and no more, and drawing substituted glyphs would look right
  here and be wrong in every other reader.

- Long words are broken rather than allowed to run past the edge of the box,
  where they would be invisible.

### Squiggly underline

- **Squiggly underline selection** in the Edit menu and the command palette,
  directly under **Underline selection**. Select some words and it draws a wavy
  line under them.

- The same in every other way as the three marks beside it: same colours, same
  note box, same **Remove mark**, and it follows the words rather than the page,
  so a mark spanning two lines gets one wave per line.

- Saved as a `/Squiggly`, the fourth and last markup annotation the PDF
  specification defines — tpdf now writes all four. Preview and Acrobat draw
  it, and the comment panel lists it as *Squiggly*.

### Draw an ellipse

- **Draw an ellipse...** in the Edit menu and the command palette, beside
  **Draw a box...**. Arms the tool; the next drag on a page draws one, inscribed
  in the rectangle you drag out.

- It is the box's gesture exactly — drag two corners, in any direction — and
  everything else about the two is the same: the same colours, the same note
  box, the same **Remove mark**, and a press anywhere in the rectangle opens it.

- Saved as a `/Circle`, which is what every other PDF reader calls an ellipse.
  Preview and Acrobat draw it, and the comment panel lists it as *Ellipse*.

### Mark in a colour you choose

- Six colours — yellow, green, blue, pink, orange and red — in the Edit menu
  and the command palette as **Colour: green** and so on. Picking one sets what
  the next mark you make is drawn in, and the status line says so until you
  change it.

- If a mark's note is open when you pick, **that mark becomes that colour too**.
  It is one journal entry, so one undo puts it back.

- The note box has a **row of swatches** at the top, with a ring round the
  colour the mark is. Press another and the mark changes at once; press the one
  it already is and nothing happens.

- **Colour: default** goes back to a colour per kind rather than to any one
  colour: yellow for a highlight and a comment, red for an underline, a
  strikeout, a box and a drawing. With a note open it puts *that* mark back to
  its own kind's colour, so a red underline stays red.

### Rub a drawing out

- **Erase drawing...** in the Edit menu and the right-click menu arms an eraser.
  Drag across a drawing and the strokes under the pointer go. It stays armed, so
  you can keep going; **Esc** puts it away.

- It takes **whole strokes**, not parts of them: sweeping across the middle of a
  line removes that line rather than leaving a gap in it.

- The status line counts what the sweep has taken while you are dragging, and
  the strokes disappear as the pointer crosses them, so you can see what you are
  about to lose before you let go.

- One sweep is **one undo**, however many strokes it took. Rub out the last
  stroke of a drawing and the whole drawing goes — and one undo brings it back
  whole.

- Only drawings. A sweep over a highlight or a comment does nothing; *Remove
  mark* is still how you take one of those off.

### Draw on a page

- **Draw freehand...** in the Edit menu and the right-click menu arms a pen.
  Press, draw, let go — and draw again: **a drawing can be as many strokes as
  you like**, which is how you circle a figure and put an arrow into it. Press
  **Enter** when it is finished, or **Esc** to throw it away.

- The status line says how many strokes you have and names both keys, so the pen
  never leaves you somewhere you cannot see.

- It is saved as one real `/Ink` annotation, so Acrobat and Preview show it and
  can remove it.

- A press that never moves keeps the pen armed rather than counting as a stroke.
  You have not drawn anything yet.

- A stroke has to start on the page the drawing is on. One annotation belongs to
  one page, so a press on the next page down does nothing rather than dragging
  your stroke somewhere you did not put it.

### Documents you opened are in the Dock menu (macOS)

- tpdf now tells macOS which documents you opened, so they appear under the Dock
  icon's **Recent Documents**. It survives quitting: open one file today, and it
  is still listed next time you launch.

- Not **File ▸ Open Recent** — tpdf builds its own menu bar and has no such
  submenu yet. This fills the list that submenu will read.

- Windows has had this since 26.8.5, in the taskbar Jump List. This is the other
  half, and it works the same way — filed once per document that actually
  opened, whichever way you opened it: a drop on the window, a double-click, a
  path on the command line.

### Which version am I running

- **About tpdf** says so, from the palette and from the tpdf menu. It asks the
  network nothing, which is the point: the reason to want the number is usually
  that something is wrong, and an answer that needs a working connection is no
  answer exactly then.

- The version is also on the empty window, under "Open a PDF, or drop one here".

- Until now nothing in the application reported a version at all. That is how a
  reader on 26.8.4 came to file a bug that 26.8.5 had already fixed — there was
  no way to tell which of the two was running.

### When a save is refused, you can act on it

- A refusal because the file changed now arrives with the two things you can do
  about it: **Save a copy...** and **Reload from disk**. The copy comes first,
  because it is the one that keeps your edits.

- **Save a copy now works when the file changed**, and until now it did not.
  Being refused a save told you to save your edits under another name, and
  saving under another name was refused by the same check — so there was
  nowhere at all to put your work. The copy is written from the newer file and
  says so, rather than quietly claiming to be something it is not. A file whose
  *page count* changed is still refused, by both.

- **Reload no longer discards unsaved edits without a word.** With edits
  outstanding it says what reloading costs and offers to save a copy first.
  On an unedited document it just reloads, as before.

### Recent documents on the taskbar

- Right-clicking tpdf's taskbar icon now lists the documents you opened. Every
  way of opening one counts: dropping a file on the window, double-clicking in
  Explorer, a path on the command line, and the Open panel.

- It showed nothing before, and the reason was not a broken setting: nothing had
  ever told Windows a document was opened. tpdf's own recent list — the one in
  the command palette — is a separate thing that the operating system never
  sees, so having one never meant having the other.

- **Needs an installed tpdf.** The Windows jump list hangs off the Start Menu
  shortcut the installer writes, so a copy run straight out of a build directory
  will still show nothing.

- Not on macOS yet. The equivalent is the Dock icon's Recent Documents, and it
  has to be done on the main thread, which the open path does not currently
  guarantee.

### tpdf will not save over a file that changed while you had it open

- If another program writes to the file you are reading — a colleague replacing
  it, a sync client landing a newer copy, a tool re-exporting over the top —
  saving is refused, and your edits stay exactly where they are. Save them under
  another name, or open the file again to start from what is on disk now.

- Until now the only thing checked was whether the **number of pages** had
  changed. Anything that kept the page count went through: your edits were
  written onto a document they were never made on, and the result was a file that
  opened perfectly well and was wrong.

- **Save a copy** is checked too, for the same reason — the difference is only
  that it cannot destroy the original.

- What is checked is the file's length, its modification time, and a hash of
  every byte, recorded when you opened it and compared again the moment before
  anything is written.

- If tpdf could not record what the file looked like when it opened, it refuses
  to save over it and says so. **Save a copy** still works in that case.

- The message you get says what is actually true at the moment you get it. There
  are two: one before anything is touched, which says your edits are still here
  and to save them under another name, and one from the moment just before the
  file is replaced, which says the document has been closed. Until now both said
  the first thing, so a refusal at the second point told you to save edits that
  were already gone — in the same sentence as telling you the document was
  closed.

- A file whose timestamp moved but whose contents did not still saves. A backup
  tool, a sync client or a `touch` all do that, and the file in front of you is
  byte for byte the one you opened — so being sent away from your own save over
  it would be a false alarm at the worst possible moment.

### Fixed: "Check for updates" appeared to do nothing when you were up to date

- It reported a newer version when there was one and said nothing at all when
  there was not, which is indistinguishable from a command that did not run. It
  now answers in every case, and names the running version while it does.

## [26.8.5] - 2026-08-19

### Draw a box on a page

- **Draw a box...** arms the pointer; the next drag on a page draws a red
  rectangle where you dragged. It is in the right-click menu on a page, in the
  Edit menu and in the palette. Like every other mark it takes a note, it is
  removable, and Undo puts it back.

- It is the first mark you place by drawing rather than by selecting text, so it
  is also the first that can go anywhere — round a figure, a table, a signature
  block, a stamp somebody else left.

- The tool is armed for **one** box. After you draw it the pointer goes back to
  selecting text, so you can never be left in a drawing mode without noticing. A
  press that does not travel draws nothing and keeps the tool armed, and Escape
  drops it.

- The box is saved as a real `/Square` annotation with its own appearance, so
  Acrobat and Preview draw the same rectangle in the same place. It is an
  outline, not a fill: whatever you drew it around stays readable.

- A drag that runs off the edge of the page is trimmed to the page.

### Fixed: on a rotated or cropped page, a comment landed in the wrong place

- **Add comment** placed the bubble using the page as it appears on screen rather
  than as the file describes it. On an ordinary upright page those are the same
  thing, which is why it went unnoticed; on a page the file rotates, or one you
  had cropped, the bubble went somewhere else.

- Introduced in 26.8.4 and fixed before it reached any release.

### Save

- **Save** (⌘S) writes your edits into the file you opened. Until now the only
  way to keep a highlight, a turned page or a deletion was **Save a copy**, which
  leaves you reading the file you started with — so every edit had to be saved
  somewhere else and then found again.

- It is offered only when there is something to save, and the document is
  reopened afterwards, at the page you were on. A save cannot be undone: the
  journal describes a file that has been replaced, so Undo starts again from
  what you just saved.

- A save that cannot be done leaves your document exactly as it was — an
  encrypted file, a file that changed on disk under you, a page that cannot be
  written. Nothing is touched until every one of those has been checked.

- **Save a copy** is unchanged, and still refuses to write over the open
  document: that is what Save is for.

### Fixed: on Windows, an installed tpdf could not open any document at all

- However it was started — the Start menu, a desktop icon, a double-clicked
  PDF, or the exe from a PowerShell prompt — 26.8.4 on Windows showed **"this
  process has no stderr to share"** and opened nothing at all.

- It was not caught because the automated checks here read the app's own output,
  which on Windows means handing it a stderr it would not otherwise have. The
  checks therefore created the one condition under which it works.

- Reported by a reader on their first Windows install, on the day 26.8.4 shipped.
  macOS was never affected.

## [26.8.4] - 2026-08-18

### Crop a page to what is on it

- **Crop page to content** trims the margins away so the text fills the window.
  It measures where the ink actually is, so it works on a scan as well as on a
  page of type — on the fixtures here it roughly doubles to quadruples how much
  of the screen is print. **Reset page crop** puts the file's own page back.
  Both are in the Page menu and in the palette.

- The crop is part of the document, so it is undoable, it travels with a page you
  move, and it is written into a saved copy as a real `/CropBox` — other readers
  open the file cropped the way you left it.

- Comments, links and your own highlights stay on the words they were on. So does
  a highlight you make *while* the page is cropped, if you later change the crop
  or take it off.

- There is no crop-by-dragging yet.

### Reach your own marks from the keyboard

- **Next mark** (⌥⌘M) and **Previous mark** (⇧⌥⌘M) walk the marks you have
  made, in the order they sit in the document, opening each one's note as they
  arrive. They scroll to a mark that is off screen, they stop at either end
  rather than wrapping round, and they say so when they do. Both are in the Go
  menu and in the palette.

- The keyboard stays on the page while you walk, so the next press steps again.
  **Enter** moves it into the note to type.

- Until now a pointer was the only way to reach a mark at all: a highlight's
  note could not be read, changed or taken off without one.

### Fixed: keys typed into a note no longer move the page

- Typing a note that contained an "n" turned the page underneath it, "p" turned
  it back, Home jumped to the start of the document, and the space bar scrolled
  the note away. ⌘R turned the view and ⌘C wrote the page's selected text over
  whatever you had just copied out of the note.

### Underline and strike out

- **Underline selection** and **Strike out selection**, beside Highlight. All
  three are in the Edit menu, in the palette, and on a right-click over
  selected text — which is the shortest route to them, since none has a
  keyboard chord.

- They are written as real `/Underline` and `/StrikeOut` annotations, in red, so
  Acrobat and Preview show them as what they are. The line is drawn in
  proportion to the text it marks, so a strikeout across a heading is a line
  rather than a hairline.

- The note box names the mark it is open on, and its button says *Remove
  underline* rather than *Remove highlight*. The Edit menu's item now says
  **Remove mark**: it is chosen with the pointer somewhere else, so it cannot
  know which one you mean.

### Fixed: comments and links on a page you rotated

- **A comment or a link on a page you turned is now where you can see it.**
  Rotating a *page* — Rotate Right on one page, as against turning the whole
  view — moved the picture but not the click: a sticky note stayed clickable
  where it used to be, and clicking where it now is did nothing.

- **Jumping to a bookmark or a search hit on a turned page lands on the page**
  rather than partway down an edge it no longer has, which is what turning the
  whole view has always done.

- **Back, Forward and reopening a document put you back on a turned page**
  rather than at an arbitrary point down it.

- **A page you turn before you have scrolled to it is now laid out the right
  shape.** It was being measured with its turn counted twice, so it came out
  with its width and height swapped and stayed that way until the document was
  reopened.

### Take a highlight off, or write a note on it

- **Click a highlight and a box opens.** Type in it and what you wrote is the
  note on that mark — the same field Preview and Acrobat show when you click
  an annotation, and it is in the file when you save a copy.

- **The note is saved when the box closes.** Clicking away, pressing Escape or
  using the × all keep what you typed; there is no separate save, and nothing
  is discarded for pressing the wrong key.

- **Remove highlight** is in that box, and in the Edit menu while a note is
  open. Undo puts the mark back, with its note.

- Undo also steps over a note on its own, so a note you did not mean to write
  costs one press to take back.

- Not yet: a colour, a note on a comment that was already in the file, and
  reaching a mark from the keyboard — clicking it is the only way in.

- Fixed: **Highlight selection was greyed out in the menu bar** exactly when
  there was a selection to highlight. It had always worked from the palette
  and the right-click menu.

### Highlight what you are reading

- **Drag across a line and choose Highlight selection**, and the words are
  marked. It is in the Edit menu, in the command palette, and in the
  right-click menu over a selection — which is where your hand already is
  after a drag.

- **The highlight is a real annotation.** Save a copy and open it in Preview,
  Acrobat, or anything else that reads PDFs: the mark is there, in the file,
  with your text still legible through it. It is not a rectangle only tpdf
  knows about.

- **Undo takes it off**, like every other edit, and redo puts back the same
  mark rather than a copy of it.

- **It stays on the words when you turn the page or rotate the view.** A mark
  is stored against the page, not against how you were holding it.

- A selection running across a page break becomes one mark per page, because
  that is what a PDF annotation can be. Undo removes them one page at a time.

- **No keyboard shortcut, on purpose.** ⌘H hides the application on macOS, and
  a chord that does nothing whenever there is no selection teaches itself
  badly. Two keystrokes in the palette, one click in the right-click menu.

- Not yet: choosing a colour, and every other kind of annotation. Highlighting
  is the first. (Typing a note and taking a mark off arrived in the same
  release — see above.)

### Right-click a page

- **Right-clicking a page thumbnail offers what you can do to that page** —
  rotate it, move it, delete it. Until now it offered *Reload*, which is the
  web view's own menu and would have thrown away your view of the document.

- **Right-clicking the document offers what you can do with a selection** —
  copy it, search inside it, clear it.

- The menu is built from the same command list as the palette and the menu
  bar, so the three cannot disagree, and each entry shows its shortcut.
  Anything that cannot run right now is left out rather than greyed, and a
  menu with nothing in it simply does not open.

- **The web view's own menu is gone everywhere else.** Its only entry reloaded
  the application.

### A menu bar on macOS

- **Every command tpdf has is now in the menu bar**, under File, Edit, Page,
  View, Go and Find. Until now the menu held only what macOS puts there itself,
  so unless you already knew ⌘K or ⌘\ there was no way to find the page strip —
  and therefore no way to find deleting or reordering a page.

- **The menu is built from the same list the palette uses**, so the two cannot
  disagree about what a command is called, what it does, or when it is
  available. A command greyed out in the menu is one the palette would not
  offer either.

- **Choosing something that needs a value opens the palette** ready for it.
  "Extract pages…" asks for `1-3,5` rather than doing nothing, because a menu
  has nowhere to type.

- **Some items deliberately show no shortcut.** ⌘Z, ⌘C and ⌘A keep meaning what
  they mean inside the find field, and `n` and `p` keep turning pages while you
  are typing — a menu shortcut is claimed before the page ever sees the key, so
  listing those would have taken them away from the text you were editing.

### ⌘\ works on a German keyboard, for the first time

- **Fixed.** Toggling the sidebar — and with it the page strip, and with it
  deleting and reordering pages — was bound to ⌘\, and `\` needs ⌥⇧7 on a
  German keyboard, so the shortcut has never once worked on that layout. It is
  now also the key in the same *position*, which is `#` there, and the menu
  says so.

- **Back and Forward stay broken on that layout, deliberately.** The key in
  ⌘]'s position is `+` on a German keyboard, and ⌘+ already zooms in. Giving
  Forward that position would make one keypress mean two things. Both commands
  are in the Go menu, which is now their route; choosing a different chord for
  them is a decision rather than a fix.

- **The palette names the key you can see**, not the one a US keyboard would
  have. It asks macOS what your keyboard prints and labels the shortcut with
  that, so the palette and the menu say the same thing — ⌘# here.

- Windows is unchanged. A menu bar there sits inside the window, and the
  palette stays that platform's route.

### Extract pages to a new file

- **Extract pages...**, in the command palette. Type `1-3,5` — the form every
  print dialog already uses — and the pages you named are written to a second
  file. The open document is not changed in any way: nothing to undo, nothing
  marked unsaved.

- **The pages come out in document order, whatever order you type them in.**
  `5,1` extracts pages 1 and 5. Extract produces a subset; rearranging a
  document is what the page strip and the two move commands are for, and one
  command quietly doing both would make `5,1` mean something you could not
  predict.

- **A range that runs backwards is refused rather than corrected.** `5-3` is a
  typo, and silently reading it as `3-5` hides it — the same reason typing 900
  in a 775-page document is refused instead of taking you to the last page. An
  overlap is not a typo, so `1-3,2` is simply three pages.

- **The suggested filename says which pages are in it**, because that is the one
  thing you cannot tell from a file called `report copy.pdf`.

- Whatever you have already done to the document comes with it: a page you
  turned is extracted turned, and a page you moved is extracted from where you
  moved it to.

## [26.8.3] - 2026-08-17

### A screen reader heard a wrapped paragraph as one word

- **Fixed.** Where a document tags a paragraph and that paragraph wraps, the space between
  its lines was dropped, so the last word of one line ran into the first of the next. Present
  since the accessibility tree learned to read tagged blocks whole, on 2026-08-01.

- Only tagged documents were affected, and only paragraphs that wrap. A page whose blocks
  tpdf infers from the geometry was never joined and is unchanged.

### Drag a thumbnail to move a page

- **Drag a page in the strip** to put it somewhere else. A line shows where it will land,
  the strip scrolls when the pointer rests against either edge, and Escape abandons the
  drag. It runs the same edit the two palette commands run, so **Undo** puts it back.

- **A press is not a drag until it has travelled 6 px.** Clicking a thumbnail still goes to
  that page and changes nothing else — without a threshold an unsteady click rearranges
  the document, which is the failure a reader meets first.

- **A drag that ends where it began does nothing**, including one released on either side
  of the page's own row. That is not a special case in the drag; it falls out of how a drop
  position is turned into a destination.

### Move a page

- **Move page up** and **Move page down**, in the command palette. They move the page the
  reader is on one slot in the working document; **Undo** puts it back. **Save a copy**
  and **Print** both write the document in the order the reader put it in.

- **No keyboard shortcut**, for a different reason than Delete page has none: there is no
  chord left that reads as "move a *page*" rather than "move the *view*", and rearranging
  a document is work a reader does in the page strip.

- **Off either end does nothing** rather than wrapping. A page that reappeared at the
  other end of the document would look, to the reader holding the key down, exactly like
  one that had been deleted.

- **A saved or printed copy keeps its bookmarks**, which is the opposite of what happens
  when a page is deleted. A bookmark names a page *object*, and moving a page leaves every
  object exactly where it is in the file — so the entry follows its page to wherever the
  reader put it.

- **Printing a rearranged document prints it rearranged.** It would not have: a print job
  built its pages by removing the ones nobody asked for, so a selection came out in the
  order the file had rather than the order it was asked for. That was written down as
  intended behaviour and was harmless until this release; both writers now honour the
  order.

- **A moved page keeps its size, its crop and its rotation**, including where the file
  never stated them on the page itself. A PDF lets a page inherit those from the group it
  sits in, so moving a page between groups is where they silently change — a page that
  comes out of the wrong group is a page at the wrong size, in a document that opens and
  looks plausible.

### Delete a page, and everything that has to move with it

- **Delete page**, in the command palette. It takes the page the reader is on out of the
  working document; **Undo** puts it back where it was, with its own rotation, because
  undo is replay rather than an inverse. **Save a copy** writes the document without it.

- **No keyboard shortcut, deliberately.** Every other page operation has one. This is the
  only command in the application that removes something a reader can see, and a
  mis-pressed chord that does that silently is worse than one extra keystroke — it is
  two of them in the palette, which is what tpdf asks of every command.

- **The last page cannot be deleted**, because a document with no pages is not a document.
  The rule is the model's and the refusal is a message, rather than a guard the frontend
  keeps its own copy of.

- **A page of the file and a page on screen are now different numbers**, and that is the
  substance of this release rather than the command. Everything that addresses a page —
  the tile requests, the text extraction, the search, the links, the comments, the
  outline, the page strip, the accessibility tree, the remembered place — went through
  one translation, `src/lib/pages.ts`, built from the model's own answer.

- **A link on a deleted page goes with it; a link *into* one says so.** "Points at a page
  this document does not have" was already the wording for a destination that resolves
  nowhere, and it is exactly true of a page the reader has deleted. The outline keeps its
  shape: an entry whose page has gone is still a heading with its subsections under it,
  because dropping it would take a chapter out of the table of contents when its title
  page went.

- **Printing an edited document prints the edits.** It did not, and that was live from the
  day page rotation landed: a reader who turned page 3 and pressed print got page 3 the
  way it was on disk. A print job now carries which pages are left and how each is turned,
  read from the model rather than from the frontend's cache — and a document nobody has
  edited is still handed to the printer byte for byte rather than rewritten to produce
  itself.

- **A saved copy loses the document's bookmarks when a page is deleted**, whole rather than
  entry by entry. Their destinations name pages that are no longer in the file, and the
  alternative is worse than it sounds: the pass that removes a deleted page's references
  takes the page reference *out of* each destination array, leaving `[/XYZ 0 792 0]` —
  not a broken destination but a malformed one. Repairing them one by one is its own piece
  of work and is written up in `docs/TRAPS.md`.

- **A page that two page numbers share cannot be half-deleted, and tpdf says so.** A
  malformed `/Kids` array can name one page object twice; removing one of its numbers
  means removing an array *entry* rather than an object, which the deletion mechanism
  cannot express — so it is refused by name rather than silently doing nothing. Removing
  both is accepted, and there is a control for that, since a blanket refusal would have
  passed the first check while denying the case that works.

- **Found on the way: a print job could turn the wrong page.** Resolving the plan against
  the document *after* the unwanted pages had been dropped looked up page numbers that had
  been renumbered by the drop — so a job keeping pages 1 and 4 came back with page 4 at
  its original angle. Caught by an existing check, and only because its fixture keeps the
  first and last pages of a document whose four pages carry four different rotations.

- **Thirteen new checks in a real window, and the discriminating one is about identity.**
  A page count that went down by one is equally true of a viewer that dropped the wrong
  page, or the last one, or that renumbered without moving anything — so what is asserted
  is that the slot below the gap now holds the page that was under it, compared by its
  text. Where a document's pages read alike, the check says that and skips rather than
  passing on a comparison that cannot fail. Three of the thirteen ask the backend for
  real, from inside the running app, so the command's own round trip is covered and not
  only the viewer's response to an order.

- **A saved copy still carries a deleted page's *content*.** The page leaves the page tree
  and its stream stays in the file as an object nothing points at, because a save is a
  serialisation rather than a sanitation — the position `docs/THREAT-MODEL.md` already
  took, now with an operation where a reader could plausibly assume otherwise. It is
  residual risk 16 there. Removing a page's content for real is what redaction means, and
  redaction is not built.

### Turn a page in the document, undo it, and save a copy

- **tpdf can now change a document.** Rotating the *view* has always been possible and
  writes nothing; this turns a page in the file, which is what fixes a scan whose pages
  came in sideways. **Rotate page clockwise** and **Rotate page anticlockwise**, `⇧⌘R` and
  `⇧⌘L`, sitting beside the view rotations on `⌘R` and `⌘L` — the same gesture on a
  different subject, and the titles carry the distinction the shortcut cannot.

- **Undo and Redo**, `⌘Z` and `⇧⌘Z`. Both are withheld while there is nothing to act on,
  in the palette *and* on the keyboard, because those are separate routes and a guard that
  only hid the row would leave the chord reaching an empty journal. `⌘Z` deliberately
  yields to whatever text field a reader is typing in: it is *the* text-undo chord, and
  taking it from the find bar would mean correcting a typo silently undid a page rotation.

- **Save a copy...**, `⇧⌘S`, writes the working document to a new file. A copy, never the
  open one — and the refusal is real rather than a convention: saving in place would leave
  every journalled command replaying against a baseline that is gone, which is the rebase
  `docs/PLAN.md` §5 describes and has yet to be built.

- **An encrypted document is refused rather than quietly decrypted.** `lopdf` drops
  encryption on save without a word, so a copy of a restricted document would come out with
  every restriction gone and no reader any the wiser. 3 of the 39 PDFs in a real Downloads
  folder carry `/Encrypt`, so this is a case a reader meets.

- **A file that changed on disk since it was opened is refused too**, by page count. The
  turns a reader applied name pages that may no longer be there, and writing them onto
  whatever is in those positions is the kind of plausible wrong answer that is only found
  much later.

- **The write is atomic** — a sibling temporary file renamed into place — so an
  interrupted save leaves either the old file or the new one, never a PDF that opens and is
  missing pages.

- **The document model built on 2026-08-12 is now wired to the viewer**, which is what all
  of the above rests on. `docmodel.rs` had 26 tests and no user; a page's turn now goes
  model -> layout -> tiles -> text layer, and every consumer is handed the *sum* of the
  view's rotation and the page's own rather than deriving its own copy of it.

- **The checks for it are built around one difficulty: telling a page turn apart from a
  view rotation.** Every statement about the page that was turned — its shape, its
  discarded tiles, its sideways text — is equally true of a defect that rotated the whole
  view, so the assertions that carry the weight are the negative ones: a page nobody touched
  keeps its shape, its text stays upright, and `viewer.rotation` does not move. Proved by
  mutation in both directions.

- **The page a save writes and the page on screen come from one answer**, not two. The save
  plan is read from the same `EditState` the viewer draws from, so a saved copy and a
  rendered page cannot disagree about what the reader was looking at.

- **Two of the save tests could not fail, and the mutation run said so.** One asserted the
  *effective* rotation of a page nobody turned — which is 90 whether the page states it or
  inherits it, so writing a value onto every page changed no number it read. The other was
  named for atomicity, cited the trap about planting the intermediate in its own docstring,
  and asserted only that the destination ended up correct, which a write straight through it
  also achieves. They now assert the absence of the `/Rotate` key, each with a control, and
  the rename through a hard-linked witness that a write-through would disturb.

- **One exclusion in the command sweep was corrected on the way.** `appcommands.test.ts`
  skipped every command whose id began with `edit.`, which was right while all of them
  reached the viewer and silently stopped covering the page operations the day they landed
  under the same prefix. The three selection commands are now named in full.

### Fixed: a page listed twice in the page tree was turned twice, and could be deleted

- **Two print defects and one save defect, all from one cause**, found by reading the loop
  and then reading `lopdf`'s page walk. That walk keeps no visited set, so a `/Kids` array
  naming one page object twice makes two page numbers resolve to the same object — and
  any code that says "for each page, do this to its object" then does it twice, because the
  second visit sees what the first did.

- **Printing a rotated view of such a document turned the shared page 180 instead of 90.**
  Live since printing landed.

- **Printing a page range could delete the page you asked for**, which is the damaging one:
  the set of pages to remove was built from the dropped page numbers without asking whether
  a kept number named the same object, so "print page 1 only" removed the object page 1
  *is* and produced a blank sheet. Its `/Count` arithmetic was wrong from the other side,
  decrementing once per object where the page tree counts page numbers.

- **Saving refuses only a genuine conflict.** A per-page plan can ask one shared object for
  two different turns, and no output satisfies that — page 3 cannot be at 90 and page 7 at
  180 when they are one page. Turns that agree are applied once. A blanket refusal was the
  obvious move and would have rejected the case that dominates: a document nobody edited,
  where every turn is zero and there is nothing to reconcile.

- **The tests assert the precondition, not only the outcome.** A future `lopdf` that
  deduplicates its page walk would make all three guards unreachable while their outcome
  assertions kept passing, so each fixture check asserts that two page numbers really do
  resolve to one object and says that this is where such a change shows up.

### Links go where they point, and Back brings you home

- **Clicking a cross-reference did nothing.** Measured before writing any of it: 16 of the 39
  PDFs in a real Downloads folder carry link annotations, one of them 7,694 of them with 6,617
  pointing inside itself, and the EU packaging regulation 284. In documents like those the
  links *are* the navigation.

- **Pressing a link goes where it points**, with the pointer changing over one so a reader can
  tell there is something to press — a PDF's link rectangles are usually invisible. Both
  named-destination mechanisms resolve (the PDF 1.1 `/Dests` dictionary and the 1.2 `/Names`
  tree; a reader that knows one silently fails on every link in the half of the corpus using
  the other), and each fit takes its vertical coordinate from its own position in the
  destination array.

- **Back and Forward**, `⌘[` and `⌘]`, and in the palette. They record *positions*, so an
  outline row and a search result are on the same stack — which is what anyone who has used
  a browser expects — and the recording happens inside the one primitive all four jumps go
  through rather than at each of them.

- **A web link is refused and says so, and deliberately does not show where it pointed.** Same
  policy `/URI`, `/Launch` and `/GoToR` have always had in the outline, through the same type,
  so one class of action does not get two answers depending on where the reader met it. A URL
  is a string a stranger wrote, and a prompt built from one is a phishing surface; whether
  tpdf should ever open external links is now an open question in `docs/PLAN.md` §10 rather
  than an unstated omission.

- **The check written to compare tpdf's two destination resolvers found a defect in the older
  one on its first run.** `FPDFDest_GetLocationInPage` is implemented over PDFium's
  `CPDF_Dest::GetXYZ` and answers only for `/XYZ`, so every `/FitH` outline entry had been
  resolving to "no coordinate" and landing the reader at the top of the page rather than at
  the heading — since `outline.rs` was written. It scrolls to the right *page*, which is why
  it read as a slightly loose viewer; the corpus had no `/FitH` entry either, so the gap in
  the code matched a gap in the fixtures exactly. Fixed with `FPDFDest_GetView`.

- **Next link / Previous link** (`⌥⌘L`, `⇧⌥⌘L`, and in the palette), Enter to follow the one
  the keyboard is on, Escape to step off, and a ring drawn over it that follows a scroll, a
  zoom and a rotation. Until this a keyboard reader could move by page, heading and search hit
  and could not follow a cross-reference at all. The order is computed before the view's
  rotation, so "next" means next in the document rather than next down the screen; it starts
  from the viewport rather than the top of the file; and it reports running out rather than
  wrapping.

- **A screen reader is told a link is a link.** The half a sighted reader never sees, and the
  hardest to notice missing: the words are announced either way, so a table of contents read as
  prose is indistinguishable from one read correctly unless somebody is listening. Each reading
  line is split into the characters a link covers and the ones it does not, and the first is
  handed over as a `role="link"` element — never an `<a>`, because the gate that forbids
  creating any URL-bearing element is what keeps document text from becoming a navigation. A
  link tpdf declines to follow is announced as unavailable rather than left silently inert.

- **Not here:** creating or editing a link, and opening one in a browser.

### Jumping to a heading at the top of a page no longer shows the page before it

- **Every `/Fit` destination landed on the wrong page**, and so did every outline entry within
  6 points of a page top, and every destination at all on a rotated view. Jumping deliberately
  leaves a little air above a heading so it does not read as cut off; when the heading *is* the
  top of the page there is nothing above it, and what the air revealed was the previous page.
  The sidebar then highlighted whichever entry belonged to *that* page. Shipped in `26.8.0`
  and fixed here.

- **The tolerance written to prevent exactly this could not reach the case.** It compensates
  for the margin when the entry and the reader are on the same page, and the entry that gets
  dropped is dropped for being on a *later* page than the reader — before the tolerance is
  consulted at all. Correct, asserted, and structurally unable to see the failure it names.

- **Only `links.pdf` could catch it**, and the two corpora built to exercise outlines both
  passed: it is the only fixture in the tree with a `/Fit` entry, so it is the only one whose
  outline names a destination without a coordinate. The corpus built for links found it
  because its outline exists to be compared against the links.

- **Back and Forward replayed a recorded position as though it were a destination**, so the
  same 6 points came off it again on every jump and a round trip drifted a page each time —
  further the more the reader travelled, which reads as "Back is unreliable" rather than as an
  off-by-one. Found on a 775-page document, where Back from the last page reported page 774 of
  775 and Forward returned to 773. Fixed before either command shipped.

### The window harness owns its list of corpora

- **The list lived in whatever shell loop somebody typed**, so a fixture built for a probe was
  swept as a corpus and produced eight red checks, none of them a defect — against a paragraph
  in `BUILD.md` that already said that fixture is separate *because* it reddens two of these
  checks.

- `scripts/viewer_sweep.py` is the list and is a gate. Every `testdata/*.pdf` is either a
  window corpus with a stated purpose or excluded with a stated reason; a fixture matching
  neither is an error rather than an omission, and a corpus named but absent from disk is an
  error too. It also prints the table `BUILD.md` carries, so the numbers there stop being
  transcribed by hand.

- **It asserts what the totals could not say:** every corpus reports the same check names,
  diffed as sets. A check that stops being printed and a check that starts skipping are
  identical in a count, and the count is what a person compares.

- **Its first version got that wrong in the way it was written to prevent.** It recovered the
  names by parsing the printed column, which is padded to 46 characters and does not truncate
  — so every longer name ran into its detail, 14 of 189 lines went unmatched, and the run
  reported two corpora agreeing about a set that was wrong on both sides. A check run now
  prints its own names as a `CHECK-NAMES-JSON` line, the sweep reads that and refuses a bundle
  that does not emit one, and it asserts the roll and the summary agree about how many checks
  there were — the comparison that would have caught it, between two numbers already printed
  on adjacent lines.

- **Two checks were asserting a precondition they had never established.** Following a link
  and activating a thumbnail both require the destination page to be able to reach the top of
  the viewport, which the last page of a short document never can; both now measure it and
  skip with the reason printed. The guard on a third asked how long the document was when the
  question was how far the jump had gone — the same quantity only from a standing start, and
  the check does not start from one.

### A check name that cannot be aimed at is now caught when it is added

- **The rule was written down and enforced by nothing.** A mutation is credited to the check it
  names by prefix, so a name that is a prefix of another can never be the sole target of one —
  and the harness only says so when somebody writes that mutation, possibly months later. It
  had been broken once already.

- All three families that are matched this way were measured and all three are clean: 189
  viewer check names, 75 and 30 from the search probe, 11 from the structure probe. The check
  runs on every sweep and every probe run now, and it names the shadowed name and what shadows
  it rather than reporting a count.

- **The first measurement of it covered 80% and 50% of the names.** Probe output pads to 52
  characters and does not truncate, so longer names run into their detail and a split on runs
  of spaces drops them silently — 15 of 75 in one probe, 15 of 30 in another. Both probes emit
  their names as a `CHECK-NAMES-JSON` line now, the same fix as the viewer harness.

### The crop-box work is now covered where it was only claimed

- **The probe that covers the text half exited 1 on the fixture it was prescribed for.**
  `text.rs`'s crop-box fix needs a live PDFium page, so `BUILD.md` points at `text-probe`
  rather than at `cargo test` — and both link fixtures are 36 rows of even text, which cannot
  detect a y-flip. Two of the probe's four controls landed on ink at 68–87% and were reported
  as failures, so the documented command was red for having chosen the wrong document. They
  are skips now, excluded from the exit code, with a note saying what a green run on such a
  page still proves: placement, not orientation. `text-base14.pdf` reports `[OK]` on all four
  unchanged, which is the control over the change.

- **And it does cover the fix, measured rather than assumed.** Removing the origin shift takes
  `links-cropped.pdf` from 96.4% to 74.8% — red against the 95% threshold — while the fixture
  with no crop box stays at 100%. Narrower than it sounds: a 50 pt inset moves each box by less
  than a line's height, so it is the threshold that catches it rather than a collapse to zero.

- **`annots.rs` had one crop-box test where `links.rs` had three**, for a rule the two modules
  implement separately on purpose. Its intersection clamp — the one that stops an oversized
  `/CropBox` scaling every comment rectangle against a page the renderer never uses — was
  reachable by no test at all. Added, with the two mutations its twin already had.

- **Two guards in `origin_pt` could not be tested at all**, being inline with an FFI call that
  needs a document and a loaded PDFium: normalising a crop box written corner-first, and
  refusing a non-finite one. They now live in a free function over four floats, with three
  tests and three mutations — including an ordinary box asserted inside the non-finite test,
  since an unconditional refusal would satisfy every assertion about refusing.

### Pages displayed from a `/CropBox` put text and links in the right place

- **A page has two boxes and tpdf read the wrong one.** `/MediaBox` is the sheet, `/CropBox` is
  the part displayed — and PDFium lays out, renders and measures the crop box, so the viewer's
  coordinates start at *that* corner. The link and comment scans read `/MediaBox`; text
  extraction was worse, mixing PDFium's cropped size with character boxes in the page's own
  space. Every rectangle and every character was offset by the difference, silently, on a page
  that looks entirely normal.

- **Measured with a control:** a page cropped to `[50 50 545 742]` landed its character boxes on
  ink **0%** of the time; the same page uncropped landed 100%. Both are 100% now. What
  discriminates is the crop box's *origin*, not its size — one that merely shrinks the page from
  (0, 0) was always handled correctly.

- **It is live.** One of the 43 PDFs on a real machine carries an off-origin crop box on all ten
  pages, offsetting every selection by about two thirds of a line. Its 7.8 points are small
  enough that the coarse check still passed on it, which is why the committed fixture insets by
  50: a fixture has to be able to fail.

### The differential that found one bug now runs on every document

- **It needed a manifest, so it ran on exactly one fixture.** `links-probe --mode agree`
  compares tpdf's two destination resolvers and had already found a real defect, but it asserted
  both sides against a file stating what the destinations should be — and only `links.pdf` has
  one. It now also resolves the *same outline* both ways and compares the two lists, which needs
  nothing stated, so any document with an outline is a test. Six assertions on one fixture became
  421 outline entries across 44 real files.

- **That turned a suspicion into a measurement.** PDFium's `FPDFBookmark_GetDest` returns null
  both for an entry with no `/Dest` and for one whose `/Dest` resolves nowhere, so the outline
  cannot tell a heading from a damaged link. Exactly one entry in 421 shows it. Not fixed —
  distinguishing them costs a second parse for one word on a row that is unreachable either way
  — but it is written down where the answer is produced, and the check allows that one pair by
  name and fails on any other difference.

### A locked document is told apart from a broken one

- **"Could not parse this as a PDF" was a wrong diagnosis, not a vague one.** Both open paths
  said the same thing whatever had happened, so a document that is entirely well formed and
  merely password-protected was announced as damaged — and a reader who is told that goes
  looking for another copy of a file that was fine. 3 of the 39 PDFs in a real Downloads folder
  carry `/Encrypt`, so it is not a corner.

- PDFium keeps the reason and it costs one call. A file that needs a password now says so, an
  unsupported security scheme says that, and a file that genuinely is not a PDF says that —
  four sentences chosen in our code, so no error path can carry a string the document wrote.
  tpdf still cannot *ask* for a password; the message says so rather than implying the file is
  broken.

### An empty scan no longer looks like an empty document

- **"This document has no comments" and "nothing could read this document" were the same
  answer.** Both whole-document scans walk the pages `lopdf` finds and bound themselves against
  a page count that came from PDFium; when the two disagree the loop runs zero times, the list
  comes back empty and no bound has tripped. Both now report how many pages they could not
  account for, and the sidebar says so.

- **No fixture on disk makes it fire**, which is stated rather than left to be found: swept
  across every fixture, the two parsers agree about page count on every document PDFium will
  open. The guard is defensive rather than demonstrated and its tests are synthetic, which is
  what `encoding.rs` already did for the same distinction.

- **A justification in the code was half wrong and is corrected.** `encoding.rs` and
  `docs/PLAN.md` both said `lopdf` reports zero pages for `incr-encrypted-pw.pdf` "which PDFium
  paginates normally". The first half is true; PDFium refuses to open that file at all, so the
  two parsers never both see it and it demonstrated nothing. The design it justified is
  unchanged.

### Comments can be read

- **A reviewed document opened as a document with coloured boxes in it.** PDFium already
  paints the marks — `FPDF_ANNOT` has been on since the first render, and it generates an
  appearance stream where a file supplies none, measured at 637 of the 756 pixels inside a
  sticky note's own rectangle. What no reader could reach was the *text*: the author, the
  date, the body and the reply.

- **A fourth sidebar tab lists every comment**, threads replies under what they answer, and
  says so when the scan had to cut something. **Pressing a mark on the page opens its note**,
  anchored to the mark and following it through a scroll, a zoom and a rotation; Escape or a
  press elsewhere closes it. Picking a row opens the same note and moves the keyboard into it.

- **The scan is `lopdf` at document level rather than PDFium per page**, which is a
  measurement rather than a preference: PDFium's annotation API needs a loaded page, and
  `FPDF_LoadPage` costs up to 44 ms on a complex one, so listing a document's comments that
  way is a page load per page. It also does not expose `/IRT` at all, so a reply arrives there
  as an unrelated second note by another author.

- **A comment is the largest body of attacker-chosen prose tpdf has ever shown.** The kind is
  an enum of ours rather than the document's `/Subtype`, a date is rebuilt from parsed digits
  rather than passed through, and `no_comment_field_may_carry_a_url` destructures every field
  exhaustively — so `docs/THREAT-MODEL.md` T8 still rests on a property of the code rather
  than on there being little text to show.

- **`testdata/comments.pdf` is the corpus**, four pages built to be awkward: three text-string
  encodings, a date that is not a date, a 60,000-character body, replies that point in a
  circle, a rectangle written backwards, one at 1e10, a hidden annotation, a `/Link` and a
  `/Widget` that are not comments, an `/Annots` array that is an indirect reference, and 1,200
  notes on one page — with `comments-rotated.pdf` beside it for the page carrying
  `/Rotate 90`. `examples/comments-probe` reads both, 26/26 and 5/5, with a `--mode clean`
  control on a document that has none.

- **It found five defects in the fixture and the harnesses, and none in the product**, which
  is what a corpus written before the code it checks is for. A square rectangle maps to itself
  under a quarter turn, so it could not tell a correct rotation from a missing one. Three
  malformed `/Annots` entries written after the 1,200 notes were never reached. A sidecar named
  `comments-manifest.json` was bound to `TPDF_READING_MANIFEST` by its suffix alone and ended a
  window-harness run sixteen checks in. A `/Rotate 90` page inside an upright document makes it
  mixed-size and turned two rotation checks red against a viewer behaving as designed. And the
  page text had one-character words where the harness double-clicks. All five are in
  `docs/TRAPS.md`, and two of them cost a bisect to attribute correctly.

- **Every check ran, on all twelve corpora.** The window harness reports **171 names** on each
  — 163 plus the eight added here — with zero failures, and `comments.pdf` is the corpus
  where all eight run rather than skip. `BUILD.md` carries the measured table; the split moved
  by exactly one running and seven skipping on every other fixture, which is what says the new
  checks skip for a reason rather than vanishing.

- **Ten Rust mutations and eleven front-end ones** judge the new tests, and two of them
  survived the first run for the same reason: they were aimed at a *route into* a rule rather
  than at the rule. One was fixed by aiming inside the function; the other by writing the test
  that was actually missing — that a body reaches the paragraph-keeping flattener at all,
  which no test had ever asserted.

### A flake removed from the release gate

- **Not a product change.** `viewer_check.py`'s broken-pattern search check waited on a
  condition that two different clocks could satisfy, and failed roughly twice in seven runs
  — in the harness the release checklist requires, where a flake is indistinguishable from a
  regression until somebody re-runs it.

- **The guard was satisfied by the event it existed to exclude.** `viewer.searching` is a
  live read; `seen` is a mirror filled a frame later. The delivery counter added to bridge
  them counted *any* status, and a scan emits one when it **starts** — so on a run where a
  frame lands mid-scan, the counter was satisfied by the start status, the live flag was
  already false, and the mirror still held `problem: ""`. Now both halves read the mirror,
  so only a status taken after the scan stopped will do.

- **The first attempt's reasoning was wrong, and a control is what said so.** It shipped
  with a check asserting the start status always arrives first; that check went red
  immediately, because the start and the completion normally land before the same frame and
  the mirror sees only the final state. The control was then deleted rather than kept: it
  asserted the race rather than the behaviour, so it could only pass on runs where the bug
  would not have fired. `docs/TRAPS.md` carries all three parts.

- **4/4 clean runs against 2 failures in the preceding 7**, name invariant unchanged at 163.

### The first layer of the editing foundation

- **Nothing user-facing yet.** `src-tauri/src/docmodel.rs` is the working document, the
  journal and undo/redo, for pages — the layer every page operation and every annotation in
  Phase 2 will address. Nothing is wired to the viewer, and nothing saves.

- **Commands name pages, never positions.** `Move { page, after }` puts a page behind a
  neighbouring *id*, or at the front. A position shifts under other commands, so a journal
  built from positions replays differently depending on what preceded it — which is the
  defect `docs/PLAN.md` §5 was rewritten to remove, and the type is what removes it.

- **Undo is replay from a snapshot, not an inverse per command.** An inverse is a second
  implementation that has to agree with the first, and the cases where they disagree are the
  ones undo is for. Under replay, undoing a deletion restores the page at its old position
  with its own rotation and crop for free; snapshots every 32 commands keep the cost bounded.

- **A refusal is named, never silent.** A command naming a deleted page and one naming a
  page that never existed are two different refusals, because a tombstone exists exactly to
  tell them apart. A refusal leaves the document and the journal untouched, and a refusal
  during *replay* panics — every entry was accepted against the state its predecessors
  produced, so one being refused means the model is broken and the rendered document would
  no longer be the one the journal describes.

- **26 tests, and 11 mutations judging them** — all 11 caught by the test named for each,
  including the two aimed at claims that were only made in a comment: the statement ordering
  inside a move, and the discard of snapshots the redo tail invalidated.

- **One of those eleven found a test that could not see what it looked like it covered.** The
  general property test walks a mixed journal and every prefix of it, but applies eight
  commands where the snapshot interval is 32, so it never has a snapshot to rebuild from. It
  was caught by a different test and the harness said so, because it compares which test went
  red rather than counting. Both that and a refusal that is not equal to itself when it
  carries a `NaN` are in `docs/TRAPS.md`.

## [26.8.2] - 2026-08-12

### tpdf can update itself

- **The problem it solves was demonstrated rather than imagined.** A defect was found,
  fixed, released and published, and the machine that reported it went on running a
  nine-day-old build, because nothing told it otherwise. Every release until now cost a
  manual download, which is also a quiet argument for batching fixes; from here, cutting a
  release for one fix is free.

- **Check on launch, decide for yourself.** One check per launch, and it is the only network
  request tpdf makes. If there is something newer the toolbar offers it; nothing is
  downloaded or installed until you click. A failed check says nothing and is not retried —
  a viewer that keeps dialling out after being told no is the behaviour this avoids. Two
  palette commands: *Check for updates*, always available, and *Install update and restart*,
  offered only while there is one to apply.

- **Not silent, deliberately.** Swapping the binary under somebody with a document open is
  rude, and for a reader an update is never urgent.

- **Every payload is signed, and verified before it is unpacked.** The signature is checked
  against a public key compiled into the binary, so the archive parsers this adds — `zip`
  and `tar`, which run in the app process — never see bytes an attacker chose. The endpoint
  is one pinned HTTPS URL that resolves only to a *published* release, so a draft offers
  nothing and publishing by hand stays the act that ships an update. `docs/THREAT-MODEL.md`
  §T9 is new and carries the four residual risks, including the one that does not go away:
  the release workflow can sign anything every installed copy will accept.

- **The launch check sits after every spike and check entry point returns**, which is what
  keeps all seventeen harnesses in this repository entirely offline.

- **48 new crates** (325 → 373), all permissive — the licence sweep runs over the whole tree
  and is a gate, not a glance at a README.

- **Costs found and fixed on the way.** `createUpdaterArtifacts` in the main config makes
  *every* build demand the private signing key, which would have put the one secret capable
  of forging an update onto every machine that builds; it lives in a CI-only overlay
  instead. Passing that overlay has two wrong forms that fail only on a tag push, and both
  were caught by control rather than by reading — see `docs/TRAPS.md`.

- **17 tests over the state machine, 7 mutations each killing the test named for it**, plus
  6 over the two new commands. Both are classified `undriven` in the window harness with
  reasons, so the completeness check stays honest: 32 commands registered, 26 driven, 6 not.
  `viewer_check.py` is 143/143 with 20 not applicable, 163 names. What none of that covers
  is a real endpoint and a real signature; `BUILD.md` step 12 schedules that by hand,
  because it cannot exist until two signed releases do.

## [26.8.1] - 2026-08-12

### A document rewritten on disk no longer fails silently

- **A truncated file killed a worker per tile, and said nothing.** The document is a
  `MAP_SHARED` mapping of the real file, which does not pin its length — so a process that
  shortens a PDF while it is open leaves every page past the new end unbacked, and reading
  there is a `SIGBUS` rather than an error. The crash path then replaced the dead worker with
  one built from the same bytes, which faulted in the same place. A reader scrolling into the
  missing tail paid two process spawns and two faults *per tile*, for a region that could
  never render, and saw a blank area with nothing to explain it.

  Now diagnosed and latched: the pool compares the mapping's length against the file's, and
  once bytes are missing every request is refused without spawning anything. Measured at
  0.01 ms worst of twenty against 1.3 ms for the request that diagnosed it — a spawn alone
  is ~12 ms, so the number is the evidence that none is happening.

- **The reader is told.** The refusal carries a sentence rather than a pipe error, the tile
  protocol answers **410** instead of 400, and the scroller stops asking rather than backing
  off — a retry of a vanished document is another refusal, forever. What is already painted
  stays painted, because those tiles are the last true picture of that document there will
  be. 410 is the whole cross-language signal; the frontend never matches the message text.

- **The check is on the descriptor, not the path**, which is what makes it usable at all.
  Writing a temporary and renaming it over the original is how nearly everything replaces a
  file, and it leaves the mapping healthy — the old inode is still there. A path-based check
  would condemn a perfectly good document every time the reader's own editor saved.

- **`rewrite-probe` is the evidence**, and it covers the two benign cases as well as the fatal
  one: a renamed-over file leaves the open document intact indefinitely, an in-place overwrite
  fails closed, and only a truncation faults. Eighteen checks, exit 0.

- Not fixed, because it cannot be: the fault itself. The file can be shortened between any
  check and the read that faults on it. What is guaranteed is fail-stop — the page never
  renders — and that the reader finds out.

- **An in-place rewrite with *valid* bytes is served silently, and this fix cannot see it.**
  Measured rather than left as a worry: two documents of identical structure and identical
  length, differing by one character per page, and writing the second over the first under an
  open document gives page 2 from revision A and page 190 from revision B, with no error. The
  length is unchanged, so the guard above has nothing to compare. Detecting it means comparing
  `mtime` on the mapped descriptor on some schedule, which is a watcher and a separate
  decision. The probe reports it and says on its own output that nothing detects it.

### Reload from disk

- **A `file.reload` command**, in the palette. The message above tells a reader to open the
  file again, and until now the only way to do that was ⌘O and re-picking it. It is useful
  either way, since a document rewritten in the background is not picked up at all.

- **No keyboard binding, deliberately.** ⌘R is the rotate chord, and moving a binding a reader
  already has is worse than a command reaching the palette alone — which is what this
  application is built around. "Show outline" and "Show page thumbnails" have none either.

- **It keeps your place**, and that needed care: `session` is the snapshot loaded at launch and
  is never updated, because places are written over IPC. Reopening the current path would
  therefore restore where the reader was when the *application* started. The place is captured
  at the moment of reload and handed to the open, then clamped to the document's new length —
  so reloading a file that got shorter lands somewhere that exists.

### What the first Windows run of the week's macOS work found

- **A belief about Windows became a measurement.** `Shm::backing_len` has recorded, as a
  belief nothing had ever exercised, that Windows holds a mapped file against truncation.
  It does: `rewrite-probe` gets `ERROR_USER_MAPPED_FILE` (os error 1224), so the fault the
  truncation scenario exists to provoke is unreachable here and the scenario reports it as
  the finding it is. The other three scenarios reproduce macOS exactly — including the
  quiet one, where a valid in-place rewrite leaves page 2 on revision A and page 190 on
  revision B with no error anywhere.

- **The same refusal was fatal in the sibling scenario.** The service-level truncation
  discarded the OS error, recorded `"failed"`, and `return`ed — which dropped three check
  names from the run rather than skipping them, so the Windows name set was 20 against
  macOS's 22 and the summary read like an ordinary single failure. Both are fixed: the set
  is 23 on both platforms and only the verdicts differ. The `return` had also been skipping
  the service's `close`, which the comment below it exists to prevent.

- **`file.reload` was never classified in `viewercheck.ts`**, so its completeness check —
  every registered command is either driven or listed with the reason it cannot be — was
  red on every corpus. The decision to cover the command by unit tests instead was right,
  and the reasoning that it would not move the 163-name invariant was also right; it is
  simply a different claim from "the harness stays green". Recorded in the `undriven` table
  now, which is where that decision belongs. The comment above it said "the two" while
  listing three, and is count-free now.

- **Six corpora green at 163 check names on Windows**, name sets diffed pairwise and
  byte-identical, with every ran/skipped split matching `BUILD.md`'s table exactly:
  `tagged` 132/31, `outline-hostile` 148/15, `columns` 137/26, `mixed` 138/25, `encodings`
  130/33, `multilingual` 130/33. Containment holds throughout — 45--49 modules at peak
  across up to 691 samples, none of them the PDF parser.

- **Neither defect was reachable from CI**, and that is the durable part. `viewer_check.py`
  needs a real window, so both sat under a green 13/13 gate run and two green CI jobs.

### Two commands did their work on the wrong thread

- **`print_document` parsed the whole document on a runtime worker.** The previous
  release left this open by name. Being `async` put it off the main thread, which was the
  whole of the original argument and is half of one: it is `await` that yields a thread,
  not `async`, so a synchronous parse inside an `async fn` holds a runtime worker for its
  duration. It runs on the blocking pool now. This is deliberately *not* the choice the
  seven render-service bridges made — they wait for work happening on the render thread,
  where a bigger pool only raises the bound; here the work is in the function.

- **`session_remember` wrote the session file on the thread the webview draws on.** A
  synchronous `#[tauri::command]` runs on the thread the IPC arrives on — read from the
  macro rather than assumed — and this one is on the scroll path, throttled to one write
  per second. Measured release-profile on a full 32-place session, 2,000 cycles: mean
  **0.911 ms**, p99 **1.381 ms**, max **13.870 ms**. The mean fits inside a 120 Hz frame
  and the maximum does not, so it was an occasional visible hitch rather than a steady
  cost. Both writers are on the blocking pool now.

- **The lock is the part that is easy to miss.** Both writers load, edit and save, which
  is only safe together, and that was true by accident: the main thread serialized them.
  Moving to the pool removes that, and `session_set_invert_pages` bypasses the frontend's
  write chain, so it really can overlap a place write. `SESSION_WRITE` is what the main
  thread used to be. Proved by a race test — sixteen paths from two threads, twenty
  rounds, all of which must survive — that fails on the first round with the guard
  removed.

- **`session_load` stays synchronous**, and already carried the comment saying why: it is
  read once during a ~50 ms startup budget, where a few kilobytes cost less than the round
  trip needed to hand it back later.

### The outline's arrow keys acted on the wrong row

- **ArrowLeft collapsed nothing, one run in three.** `sidebar.ts` looked the row up by
  `focused` — a mirror of the DOM's focus kept by a `focusin` listener — and `focusin`
  is not delivered when the document lacks system focus. The mirror then named a row the key
  had never reached, so ArrowLeft fell through to "step out to the parent" or to nothing at
  all. Real, not only a harness artifact: a reader whose window regained focus the wrong way
  gets arrow keys that operate somewhere else.

- **The row is resolved from `event.target` now**, once at the top of the handler, so
  `move`, `toParent` and `activate` cannot disagree about which row the key reached. This is
  the fix already applied to Enter in August; the arrows were recorded as fixed at the same
  time and never were — what they had was the `focusin` listener, which the same paragraph
  had just finished explaining is not sufficient. `docs/TRAPS.md` carries both halves, and
  the earlier entry's claim is corrected rather than left to contradict the new one.

- **Covered by unit tests that were proved to discriminate.** The first pair passed against
  the unfixed code: `setOutline` leaves the mirror on the first row, so dispatching to that
  row cannot tell the mirror from the target. Only the mutation said so. They move the mirror
  off the target first, and both go red under the old lookup while the two Enter tests stay
  green.

- **Six runs of `outline-simple` on Windows**, three before the fix and three after; the
  three after are green. `BUILD.md`'s row for it is widened to `147--149 / 14--16`, the total
  being 163 in every one.

### The status label no longer shoves the toolbar it sits beside

- **Reported as the find toolbar being "briefly overlaid/replaced" during a fast scroll.**
  Nothing overlaid anything, and the toolbar's own markup was innocent. The header is a
  single flex row and the degraded-state label was second-to-last in it, so every dip in
  coverage put an element into the row and displaced everything to its left — and because
  flex items shrink by default and `.find` carried a `width` but no `flex`, the search field
  was squeezed at the same moment. At scroll cadence that reads as a bar replacing the
  toolbar.

- **Two defects, and fixing either alone leaves a visible fault.** The label moved beside the
  document title, where it grows into slack the spacer already held, so its arrival moves
  nothing a reader is aiming at; the find field and the toggles are pinned with `flex: none`,
  leaving the title as the only item allowed to give way. Separately, `src/lib/degraded.ts`
  holds a transient state back until it has lasted 300 ms, so a scroll that resolves within a
  few frames says nothing at all.

- **Nothing about what counts as degraded changed**, and the delay is deliberately not
  applied to a failure: `failed > 0` is the one state waiting does not fix, and it can arrive
  with the frame loop already quiescent, so delaying it would suppress it rather than
  postpone it.

- **The judgement was already half-made one level down.** The coverage thresholds are `0.999`
  rather than `1` because a tile boundary landing a rounding step inside the viewport leaves
  a fraction of a percent uncovered, and that comment says in its own words that a status
  line which flickers on that is worse than none. The threshold answers whether a dip is
  real; nothing answered whether it is worth saying.

- **12 tests, each shown to go red**, by mutating the ordering that puts a failure ahead of
  slowness, the urgent early return, an episode clock that restarts on the wording rather
  than the episode, one that never restarts between episodes, and the `0.999` threshold. All
  five killed the test named for them. `viewer_check.py` on `text-heavy.pdf` reports
  `143/143, 20 not applicable` against a stashed baseline of the same 163 names.

## [26.8.0] - 2026-08-03

### The first release, and what cutting it found

- **This is the first tag.** Everything below this section is what the tree accumulated
  before anything shipped, kept rather than collapsed into one "initial release" line. What
  ships is a reader — sandboxed parsing on both platforms, search, selection, outline,
  thumbnails, session restore and printing — and nothing in it edits a document. The
  generated release body says so in its first two paragraphs now, because a README's "Not
  built yet" list sits a scroll below the fold and that is not where someone downloading a
  binary reads.

- **Four documents were wrong, and the code was not.** Running `BUILD.md`'s own checklist
  end to end found: its mutation-harness line quoting 23, 85 and 15 against an actual 36, 98
  and 31, and naming three runners where there are six; a dated `8/8` gate count read as
  current when there are twelve; `PLAN.md` asserting in the present tense that Windows is
  "entirely unverified", that "every PDF is still parsed in the app process", and that
  containment is "still not wired in" so "Windows fails open today" — all three closed
  between 2026-07-29 and 2026-07-30, and the last of them contradicted by
  `Backend::default_here` returning `Backend::Worker` on both platforms. The stale claims are
  marked in place rather than deleted, since each names an obstacle the fix had to remove.
  The counts are gone rather than corrected: `--list` is the authority, and a tally in the
  document whose job is to schedule the run is exactly the thing nothing can turn red.

- **`docs/THREAT-MODEL.md` needed no correction, which is the first time.** §3's boundary
  table, §5's two SBPL profiles, §6's Windows row-by-row and §8's re-verify commands were
  checked against the tree: `SANDBOX_PROFILE` still lives where §5 points, both profiles
  match their source constants modulo line wrapping, `WORKER_MEMORY_CAP` is 1 GiB behind
  `JOB_OBJECT_LIMIT_PROCESS_MEMORY`, `JOB_OBJECT_LIMIT_JOB_TIME` is still set nowhere as §6
  says, `sweep::MAX_NESTING` is 256, and `Worker::footprint` still has no caller outside
  `pool-bench` — which is residual risk 2 and is stated as such. Three consecutive rounds
  each found a claim that had become a description of an earlier phase; this one did not.

- **A mutation was refused rather than surviving, and the difference matters.**
  `mutate_frontend.py`'s anchor for *drop the characters PDFium placed nowhere* no longer
  matched `reading.ts`: the sliver conjunction landed the day before and rewrote that line, so
  the mutation was aimed at nothing. The harness said so instead of reporting a survivor,
  which is the whole point of validating anchors — a survivor reads as a gap in the tests.
  Re-aimed, and 36 / 98 / 31 caught across the three harnesses with none surviving.

- **The `text-heavy` row was corrected into a point estimate of something that varies.**
  Yesterday's commit replaced a derived `142 / 21` with a measured `143 / 20`; two runs this
  evening against the release bundle both report `142 / 21`. Nothing regressed — the check
  that moves is the thumbnail-withdrawal race that `BUILD.md` already documents in prose, and
  this fixture is one of the two that note names as landing on both sides. Both rows are
  ranges now. Fixing the arithmetic reintroduced the shape of the original error, which is
  worth stating: a number measured once is still a point estimate of a quantity that varies.

- **The first tag went red on both runners, and the code was fine.** `release.yml`'s `gates`
  job was written from `ci.yml` and the copy dropped one step — the one generating the
  fixtures a hosted runner can build — so `print.rs`'s
  `a_third_parser_checks_a_job_built_from_a_document_we_did_not_write`, which needs
  `rotated.pdf`, failed on macOS and Windows while passing in CI and locally. The release
  gate was weaker than the gate it exists to satisfy: the rule this repository already states
  about hand-copied commands losing a `--locked`, with an entire step lost instead of a flag,
  and in the one place where a weaker gate is worst. The `release` job was correctly skipped,
  so nothing was published. Fixed twice over, and only the second one lasts: the list of
  runner-generatable fixtures is `scripts/ci_fixtures.py` now, so both workflows call one
  line, and a thirteenth gate — `workflows` — compares the two `gates` jobs step for step,
  every `uses:` with its pin and every `run:` body, in order. Names are not compared and a
  control proves it. Worth noting what actually caught the gap: `print.rs`'s
  `assert!(examined > 0)`, which had already caught the same thing on CI's very first run. A
  guard that turns "no fixtures" into a failure rather than a page of skips has now paid for
  itself twice.

- **Then the macOS leg ran for the first time and died on `***: no identity found`.** With the
  gates fixed, the second tag got both gate legs green, built and published the **Windows**
  leg successfully, and failed on *"Sign the vendored PDFium"* — the one genuinely new part
  of the Apple half, since neither sibling repository ships a native library. Nothing had
  imported the certificate into a keychain yet: the step's own comment said the Tauri CLI
  imports it and no manual keychain step is needed, which is true of the CLI and false of the
  job, because the CLI's import happens inside `tauri-action`, two steps later. The dylib has
  to be signed *before* the bundler copies it, so the step's prerequisite was being created
  after it ran. The certificate is now imported into a keychain in `RUNNER_TEMP` during the
  preparation step, and the `***` in that error is GitHub masking the signing identity — the
  one thing a reader needs is the thing the masking removes.

- **That fix was rehearsed locally against a synthetic certificate, and the rehearsal's
  verdict was wrong in the dangerous direction.** `security find-identity -v -p codesigning`
  reported zero identities, which reads as the fix not working; `-v` means *valid identities
  only*, and an `openssl` self-signed certificate is `CSSMERR_TP_NOT_TRUSTED` by construction,
  so it can never be valid whatever the import did. Loosening the check to make the rehearsal
  pass would have removed the one thing that catches a `.p12` shipped without its intermediate
  — which otherwise surfaces forty minutes later at `notarytool`. The flag stays, the comment
  says why not to drop it, and the failure path now prints the unfiltered listing, since one
  identity present-but-untrusted and zero identities want completely different fixes.

- **The third rehearsal got the whole Apple path through, and then its verifier exited 127.**
  The dylib signed, `tauri-action` built and published, the `.app` notarized `Accepted`, the
  DMG notarized and stapled — and *"Verify the macOS build is signed, notarized and
  stapled"* died on `mapfile`, a bash 4 builtin, because macOS ships bash 3.2 as `/bin/bash`
  and that is what a `run:` block gets. Under `set -euo pipefail` it aborted with no message
  of its own, which is the worst shape available here: the release was fine and the checker
  could not run. The tell was that none of the step's own guards printed an `::error::` line
  — **when a step with explicit error messages fails without printing one, suspect the
  script before the subject.** Replaced with the portable `while IFS= read -r` form, and both
  halves reproduced locally under `/bin/bash`, which on this machine is the same 3.2.57 the
  runner has: `mapfile` exits 127 there, the new form returns the one dylib. Every shell body
  in both workflows now passes `/bin/bash -n` rather than whatever bash is on `PATH`.

- **The artifact was verified from outside the workflow, which is why that failure cost
  nothing.** rc3's DMG was downloaded from its draft and checked on a machine that had not
  built it: `spctl` accepts it as `source=Notarized Developer ID` with
  `origin=Developer ID Application: Timo Stein (NVX72G8SJ8)`, the ticket staples on both the
  DMG and the `.app`, both the app and the bundled `libpdfium.dylib` chain **Developer ID
  Application -> Developer ID Certification Authority -> Apple Root CA** with
  `flags=0x10000(runtime)`, and the payload holds exactly one engine and
  `THIRD-PARTY-NOTICES.md`. So signing a bundled native library for notarization — the one
  part of this workflow with no precedent in any sibling repository — works. `rc4` then
  went green with the verification step included.

- **Four rehearsal tags, each failing one step later than the last**, which is the shape of
  running a sequence end to end for the first time rather than bad luck: **the last step of a
  pipeline is its least-tested code, because everything before it has to succeed before it
  runs even once.** `BUILD.md`'s release checklist ended at the commit and never said to push
  a tag; the rehearsal habit is step 10 now, including the detail that deleting a tag does
  **not** delete its draft release.

- **The bundle was checked with the development library moved aside**, and then with the
  bundled one moved aside as well: `text-heavy` 142/142 and `vector-heavy` 91/91 with the
  documented skips, then a deliberate failure naming the paths it tried. A pass alone cannot
  say which candidate resolved; the failure does.

- **Three frontend majors taken**: vite 6 → 8, `@sveltejs/vite-plugin-svelte` 5 → 7 and
  TypeScript 5 → 6. TypeScript 7 is blocked and stays blocked — `svelte-check@4` declares
  `typescript: ^5 || ^6`. Taking the first two together is forced, since the plugin peers on
  `vite: ^8`; `vitest@4.1.10` already declared `^6 || ^7 || ^8`, so nothing there had to move.
  Two consequences the gates caught rather than a human: `esm-env` no longer ships, so
  `THIRD-PARTY-NOTICES.md` was stale and the `notices` gate refused the build until it was
  regenerated; and `allowScripts` still named `esbuild@0.25.12`, which vite 8 does not
  install, leaving an allowlist entry for a package that is not in the tree. Emptied —
  an allowlist naming something absent is how one rots into a blanket permission.

### The macOS corpus run, and a bound that had been raised in the wrong place

- **All eleven corpora are green on macOS at 163 check names**, name sets diffed pairwise and
  byte-identical, every ran/skipped split matching `BUILD.md`. This is the run the Windows
  handover asked for, and it clears the shared `reading.ts` rule — the conjunction of an
  absolute and a relative sliver test — on this platform's fonts as well as the other's:
  `a page reads in the order its generator laid it out` passes on both `multilingual.pdf` and
  `encodings.pdf`, which are the two documents that discriminate and are a different document
  on each machine.

- **`text-heavy.pdf`'s row was arithmetic and was one out**, at `142 / 21` where the machine
  that actually has the document reports `143 / 20`. It is measured now. A derived row in a
  column of measurements looks exactly like the rows either side of it.

- **Two timeouts bounded the same run, and raising the documented one changed nothing.**
  `viewer_check.py` moved its bound to 900 s with a comment naming the corpus that forced it;
  the app's own watchdog kept a 300 s default and calls `process::exit` itself, so the tighter
  budget decided and it was not the one being edited. Measured here: `vector-multi` needs
  **387 s**, so it could not pass unattended at any temperature, and `vector-heavy` **249 s**,
  which straddles the bound — killed on one run and green on the next, same binary. Both are
  the fit-page setup on an A0 page, the operation that defeats spatial culling. The harness now
  derives `TPDF_VIEWERCHECK_TIMEOUT` from its own `--timeout`, so there is one number and the
  watchdog still fires first, which is what makes it print *where* a run stopped.

### A fix that moved its failure to another corpus

- **Nine spike binaries could not find PDFium on Windows without being told where it is.** They
  hardcoded `vendor/pdfium/lib`, which is right on macOS and wrong on Windows in the way that
  is hardest to read: `lib/` exists there too and holds the *import* library, so the path looks
  present and the bind fails much later. They take `tpdf_lib::PDFIUM_SUBDIR` now, which is the
  constant that exists for this. Its doc comment claimed four remained and it was nine — a
  count in prose, inside the one place written to stop this being rediscovered, and the reason
  it was rediscovered a third time. It names the grep now instead of a number. The two
  binaries that keep a literal `lib` are macOS-only, where it is correct. All nine were run on
  Windows without `--lib` rather than only compiled.

- **qpdf is a requirement, not an option, and the prerequisites table said otherwise.**
  `testdata/make_hostile_pdf.py` shells out to it, so without qpdf there is no
  `hostile-manifest.json` and `sanitize-rewrite` cannot start — while `BUILD.md` listed qpdf as
  "optional ... not needed to build or run". The script also failed opaquely, with a bare
  `FileNotFoundError` out of `CreateProcess` that named neither qpdf nor the fixture it was
  building. It checks up front now and says what is missing and what depends on it.

- **A page whose font reports no metrics at all is read as one line.** The rule added a day
  earlier — refuse a character box under a tenth of a point across the line, and re-attach it
  by preceding index — fixed the missing space in `café latte` and broke `encodings.pdf`.
  Page 2 of that fixture is set in a predefined CMap with no embedded font, so PDFium reports
  **every** character 0.018 pt tall; all of them were refused, nothing was placed, and the page
  came back as a single fragment with its two lines, 632 pt apart, joined into one. Read aloud
  and copied that way.

  The rule is a conjunction now: a box is bookkeeping when it is thin absolutely *and* thin
  against `typicalCross`, the median height of the page's placed characters. The two measured
  samples are three orders of magnitude apart on the second quantity and adjacent on the first,
  and `tagged.pdf`'s comma — a third of its letters — is clear of both and stays
  `SHORT_MARK`'s business. Both halves proved by mutation, one red test each; the median proved
  against a maximum, which survived the whole suite until a control was written for it.

  **Nothing aimed at the fix could have caught this.** Its own corpus went green, its unit
  tests went green, and macOS was green on all eleven because its substitute font has real
  metrics. What found it was re-running every corpus and diffing the name sets.

### The macOS half of the Windows work, and the defect only a unit test could reach

- **The five-file `worker.rs` split was a pure move, and the one thing that did not survive
  it was an import.** `use super::Request` sat at the test module's top while its only user
  is a `#[cfg(windows)]` test, so the platform that could see the problem was the one that
  could not compile it — `cargo test` passed it as a warning and only `clippy
  --all-targets -- -D warnings` was fatal. It reads as `super::Request::Open` at the call
  site now, matching the `super::Worker::spawn` beside it, so there is no cfg-gated import
  to fall out of step again. Everything else in the split, `worker_handover.rs` and the
  macOS halves of `worker.rs` and `worker_shm.rs` included, compiled unchanged: gates
  12/12.
- **A space whose font parks its box off the line stays on the line.** `reading.ts` bands
  characters by overlap, and `msgothic.ttc` reports the space in `café latte` as *placed*,
  0.02 pt tall and 0.12 pt clear of the letters' band — so it matched nothing, became a
  fragment of its own, and fell out of the line's ranges. The line read `cafélatte`, aloud
  and on the clipboard. A box under `SLIVER_PT` across the line is now re-attached by
  preceding index the way an unplaced character is, and deliberately *not* absorbed into the
  preceding box the way a combining mark is — a mark is drawn over its base, a sliver
  would drag the line's box down to meet it.

  **The corpus could not have found this and cannot verify it.** The fixture's generator
  picks a font from what the machine has, so the folding page is `msgothic.ttc` on Windows
  and Arial Unicode here, and Arial Unicode puts its space inside the letters' band. What
  discriminates is a unit test carrying the measured geometry, which fails on any platform:
  removing the clause turns it red alone, and raising the threshold until it swallows a
  2.89 pt comma turns its control red instead.
- **`tpdf.log` lands where macOS puts logs**, which no Windows machine could check. Proved
  by forcing a diagnostic rather than by opening a document — every `diag::note` site is
  an exceptional event, so a healthy run writes nothing and "no file" would have been
  indistinguishable from a wrong path. Killing a render worker mid-run creates
  `~/Library/Logs/com.timostein.tpdf/tpdf.log`, directory and all, with the line stamped;
  with `TPDF_LOG_FILE` set the line goes there instead and the default directory is not
  created, which is the half that makes it a measurement rather than a coincidence.
- **`fetch_pdfium.py --check` verifies the library on this machine now.** The July stamp
  predates the digest line, so it warned and fell back to an existence check exactly as
  designed; one re-fetch records the digest and the gate is strong.
- **All eleven corpora at 163 check names, byte-identical name sets**, diffed pairwise
  rather than counted, with `session_check.py` green on all four phases and both controls.
  `text-heavy` read 143/20 before the change and 142/21 after, which is the withdrawal race
  BUILD.md already documents and not a regression — the names are the invariant, and they
  did not move.

### An independent review of the whole tree, and what fixing its findings changed

- **The sharpest finding was in a gate, not in the code.** `fetch_pdfium.py --check`
  certified a stamp it had itself written, and its only fact about the artefact was a
  `*pdfium*` glob that the import library satisfies alone — so deleting or swapping
  `bin/pdfium.dll`, the parser the whole containment story is about, left the gate green.
  The stamp now records the extracted library's own digest and `--check` re-hashes it;
  a missing library, an altered byte and a wrong-platform stamp each turn it red, proved
  by doing each of those things.
- **Rotating the view no longer discards the document's tagged reading order.**
  `turnedView` returned every field but `runs`, so one quarter-turn silently demoted a
  tagged page to geometric order for the screen reader and for copy. Runs are index-based
  and rotation renumbers nothing; they pass through now, with a test that was red first.
- **A selection larger than the text cache copies correctly.** Copy re-read the cache
  after loading, and LRU order is page order for pages loaded once — so past 400k
  characters the front was always evicted while the tail arrived, deterministically, and
  the error blamed the document. The text is taken from each page's own reply as it
  arrives; the cache is an optimization again rather than a correctness dependency.
- **A thumbnail render that finished before its withdrawal landed is dropped, not kept.**
  Rotation and inversion withdraw the in-flight request, but a request that had already
  completed returned in full and was stored in the old orientation, permanently — the one
  of three render paths with no generation check now has one. The withdrawal counter also
  stopped charging rotation and inversion to the contention metric.
- **Four toolbar states joined the status change-detection summary** — the three search
  options and the scoped flag, which could flip without a status event when the query was
  empty, leaving the button and its `aria-pressed` stuck. The scoped fact was also read
  from the searcher's last scan rather than from the viewer's own scope, so it was stale
  even when a status did fire.
- **The Windows title bar shows the file's name rather than its full path.** Three copies
  of a `/`-only basename split became one `paths.ts` helper that knows both separators.
- **`structure.rs` bounds its output as well as its walk.** Depth and element count were
  capped; the per-element mark count and the runs they emit were the document's to choose,
  a `elements x marks x chars` budget with one factor bounded. A page-wide mark budget and
  a run cap set the existing `truncated` flag, and the untagged-character count no longer
  wraps.
- **`parse_bmp` refuses a pixel array shorter than its header declares** — the one field
  it did not validate was the one that decides how much memory GDI reads, including the
  palette and mask block read through the same pointer, and an `i32::MIN` height no longer
  aborts in debug.
- **The trap index has a gate.** The index in `AGENTS.md` had fallen four titles behind
  `docs/TRAPS.md` — the same-commit rule held by convention, and the head commit had
  already broken it. `check_trap_index.py` is the twelfth gate: a title-set diff both
  ways, with the annotation rule the real index taught it. `README.md`'s count of the
  traps is now a shape, not a number, for the reason the number was twelve behind.
- **The sinks gate sees `setAttributeNS` and a computed `createElement`.** Both were
  outside its patterns while a computed `createElement` already existed in the tree —
  whitelisted, but unexamined. Five rules now, each proved to fire by mutation, with an
  exemption marker that warns when it marks nothing.
- **The workflows pin their actions by commit, not by tag.** The release workflow runs
  with the signing secrets in scope, and a moved tag on a third-party action was the one
  supply-chain direction its fork threat model did not cover. Every SHA verified against
  its repository and tag before it was written down.
- **`worker.rs`'s header tells the truth about Windows again.** It opened with "Windows
  has none of this" above the Windows implementation — the two-platform account it
  actually has now, and a sweep of every other module header against its `cfg`s found and
  fixed one more (`render.rs` said workers were the macOS default; they are the default on
  both).
- **`viewercheck.ts` reports through `checkreport.Report`.** The largest harness carried a
  private, already-drifted copy of the machinery the shared module was written to prevent;
  240 call sites migrated with the 109 check names byte-identical, `mutate_viewer.py`
  parses after the marker instead of slicing a column, and a new test pins the line format
  the Python parsers grep — so format drift goes red here before it breaks a parser.
- **The wire types have one owner.** `DocumentInfo` and `PageSize` were hand-mirrored in
  four files, two of them already drifted to a subset; `ipc.ts` owns them now, with
  `render.rs` named as the authority.
- **The page-1 geometry assumption is stated at its true cost.** The scroller comment
  called a mixed-size document "a scrollbar problem"; it is content truncation, since the
  one size decides which tiles are ever requested. The comment and `docs/PLAN.md` now say
  what is actually built, and `testdata/make_mixed_pdf.py` generates the document that can
  discriminate the correction — the corpus was uniform, so no check could go red on any
  of this.
- **And the correction landed.** The scroller holds one size per page, accumulates each
  page's own height into the next page's top, and derives the tile grid, the placeholder
  scale, the centring and the scrollbar extent per page; a page whose size is not known yet
  is laid out at the mean of the sizes that are, which is page 1's until a second arrives.
  Real sizes are learned from the text extraction the frame loop already performs for every
  visible page — no new command, no second request — and correcting one invalidates that
  page alone, re-anchors the reader on the page and the fraction through it, and refits if a
  fit is following. On `mixed.pdf` the A3 insert was drawn cropped to A4 with nothing on
  screen to say so; reinstating the uniform layout now turns three checks red, one of them
  reporting `0% page` where the page's own ink is.
- **What the coordinator diagnoses now survives the run.** Every worker and print
  diagnostic was an `eprintln!`, and a double-clicked Windows GUI process has no stderr, so
  the lines this codebase words most carefully were the ones a user could never send back.
  Nine parent-process sites go through `diag::note` now: stderr gets the line byte for byte
  as before — that channel is what the harnesses parse, and a test re-runs the binary to
  prove no line moved off it — and a UTC-stamped copy lands in `tpdf.log` under the
  platform's log directory, 256 KiB plus one predecessor, `TPDF_LOG_FILE` overriding.
  Residual risk 13 keeps the honest half: a worker's own dying words still evaporate,
  because a contained child holding a writable path would be a hole in the sandbox.
- **`worker.rs` is five files instead of 2,861 lines.** The wire protocol, the shared
  mapping, the macOS handover and the Windows command line each hold their own seam, with
  every public path re-exported so no consumer changed — proven a redistribution rather
  than a rewrite by attributing every moved line to its original, and by 285 tests whose
  names are byte-identical before and after.
- **The JavaScript harness ships, and that is now a recorded decision.** 77 kB of the
  221 kB bundle is the checks — measured two independent ways — kept because they exist
  to observe the artifact that ships, because deleting the entire payload measures at the
  noise floor of a ~250 ms shell floor, and because the two spike commands they can reach
  add denial of service, not authority. The record in `AGENTS.md` names what would reopen
  it.

### The encoding path, opened in a window for the first time — on Windows

- **The feature had never run.** `encoding.rs` to `document_mapping` to `Search` to the
  status the viewer emits to `Results` to `statusFor` is six hops, every one typechecked
  and unit-tested, and none of them had executed in a webview on either platform. Eleven
  gates, 352 frontend tests, 92 Rust tests, 95 frontend mutations and CI on two platforms
  all stayed green, correctly: none of them opens a document.
- **Three checks in `viewer_check.py` now do it** — the backend's count reaching the
  frontend, the line a reader reads, and the accessibility layer withholding a guessed
  page's characters. On `encodings.pdf` the panel says *"2 matches. 1 page could not be
  searched — the text there is not stored as readable characters."*, which is the case
  worth defending: a partial answer presented as a total one is the same defect in a
  quieter form.
- **The expectation comes from the fixture's generator, not from the subject.**
  `encodings.pdf` names its first page `no-mapping`, written by a program that has never
  heard of `encoding.rs`. Waiting for `unsearchablePages` to go positive — the obvious
  shape — would make a backend that always answered zero pass on every corpus, including
  the one built so that it cannot.
- **Two of the three run on every corpus rather than skipping**, so every document with
  nothing to report is the control. A one-sided check here is satisfied by a panel that
  says the sentence about every document.
- **And running it found one.** `a11y.ts` withholds a guessed page's characters and gives a
  reason instead, so the standing check *"the text read out is the page's own text"* is
  false by design there — and went red the first time `encodings.pdf` was opened in a
  window, the day after the feature shipped. The check was wrong, not the code: it branches
  three ways now, on the manifest, so a layer that quietly stopped withholding fails rather
  than skips.
- **`Search.mappingKnown`**, one boolean carried on the status. Without it the negative
  assertion is satisfied before anything happens — the count starts at the value being
  asserted, so a frontend that never asked the backend anything passes.
- **`encoding::` joined `mutate_rust.py`**, which covered `search::`, `structure::` and
  `text::` only, so nothing re-checked the new module. 5 mutations, all caught, 36/36
  overall. The one that matters keys the rule on `/Encoding` instead of the descendant's
  `/Ordering`; only the two synthetic diagonals catch it, because every page of
  `encodings.pdf` has those fields covarying.
- **A stale anchor in `mutate_frontend.py`**, left by the same day's rewrite of `statusFor`.
  The harness reported *"its anchor appears 0 times"*, which is it working — but for a day
  the suite had 94 live mutations and a summary saying 95. 95/95 after re-aiming it.
- **`mutate_viewer.py` runs on Windows**, where `APP` was a macOS `.app` path, the build
  asked for a bundle type that does not exist here, and the probe runners pointed at
  `vendor/pdfium/lib` rather than `bin`. A `viewer-encodings` runner besides, and 3 new
  mutations — one per new check, the middle one aimed at the *control* corpus because on
  `encodings.pdf` a panel that always says the line is indistinguishable from one that says
  it correctly. All three caught.
- **`searchmapping.test.ts` was in no mutation harness**, the same gap `encoding::` had on
  the Rust side: the file's own header says the truncated-versus-guessing distinction was
  established by an ad-hoc mutation, and nothing re-checked it afterwards. It is in
  `TEST_FILES` now, with 3 mutations — folding *unknown* in with *unreadable*, which puts a
  warning on every encrypted document, and both directions of the answered flag. 98/98.
- 2 new unit tests, 3 new traps, 218 in the index.

### Windows, verified against the distributable

- **`BUILD.md` step 8, run for the first time since the notices landed.** The MSI payload is
  **four** files rather than the three recorded: `THIRD-PARTY-NOTICES.md` (469 KB) ships
  beside `tpdf.exe`, `tpdf_lib.dll` and `pdfium.dll`, and only an extraction can confirm
  that a file the licences require actually shipped.
- **With the development library moved aside, and with the negative control the step asks
  for.** Hiding the *bundled* `pdfium.dll` as well fails at `0/1 checks passed`, naming that
  exact path — which is what makes the pass mean the bundled library resolved rather than
  the development tree the run can also see.
- **Build before hiding it, not after**: the bundler copies that DLL as a resource, so a
  build with it already moved aside dies at `resource path ... doesn't exist`, which reads
  like a broken checkout rather than like the sequence being wrong.
- **`multilingual.pdf` could not run here at all**, and the failure looked like a broken
  build: `viewer_check.py` read the app's output with the locale codec, so the first
  Japanese character in a check *detail* killed `communicate` inside its own reader thread
  with `UnicodeDecodeError`, leaving a traceback, exit 1 and a transcript file holding the
  word `None`. Fixing the decode moved it one step to `UnicodeEncodeError` on `print`,
  since Python's stdout encodes with the same codec. Both fixed — the second in
  `live_output.py`, which is where all three harnesses get their streams. The same defect
  the day's own `mutate_rust.py` fix was about, surviving in the third harness.
- **Nine corpora measured on Windows**, against the extracted MSI with the development
  library moved aside: **160 check names** on every one, and eight of the nine are the macOS
  split plus exactly the arithmetic of the three new checks — the same checks skipping on
  both platforms for the same documents, which is a stronger statement than a matching
  total. `multilingual.pdf` is the ninth and differs by one legitimately: its generator picks
  a font per page from what the machine has, so that fixture is a different document here.
- **One failing check on that corpus, and it is not new work.** The folding page reads back
  `cafélatte` where its manifest says `café latte`. PDFium's extraction *does* carry the
  space, so it is lost between extraction and the line's ranges; whether that is a gap in
  `reading.ts` or an artifact of the font this machine laid the page out in is **not**
  settled, and the green macOS run is no evidence either way. Recorded in `BUILD.md`.
- **The fixture list in `BUILD.md` generated neither `multilingual.pdf` nor
  `encodings.pdf`**, while the corpus table below it told a reader to run the viewer check
  against both — so the instruction that produces a fixture and the instruction that
  consumes it disagreed, and the failure is an absent file reported as a broken bundle.
### A markup-sink gate, and the third state a page's text can be in

Recorded after the fact, on 2026-08-02: the six commits these describe added no changelog
entry, so the two largest changes of the day were absent from the release history.

- **`scripts/check_webview_sinks.py`**, the eleventh gate, enforcing `docs/THREAT-MODEL.md`
  T8 — until then the one mitigation in that document held by convention rather than by a
  line. Document text reaches the DOM as data; the gate pins the narrow invariant that
  makes that checkable at all, **no markup-parsing sink anywhere in the frontend**, plus
  four rules closing the routes by which a string that cannot become markup can still
  become a navigation. It refuses a scan that found no files or no `setAttribute` calls,
  since a pattern that stops occurring passes exactly like a clean one.
- **The gate's own first version was not sufficient**, which is why the reasoning is
  written down rather than assumed: it enforced only that an attribute *name* be a literal,
  while the threat model claimed sufficiency — and `setAttribute("href", row.title)`
  satisfies both. Correct about the tree in front of it, wrong about what it guaranteed.
- **`src-tauri/src/encoding.rs`** — the third state between "this page has text" and
  "this page has none". A CID font with no `/ToUnicode` is ordinary in the wild and PDFium
  does not fail on it: it reads glyph ids as character codes and returns text of the right
  length, in the right places, with the right word lengths. The page is therefore not
  textless, so the one honest signal the find bar had did not fire, a reader searching for a
  word they can see was told there were no matches, and the accessibility tree read the
  nonsense out.
- **It is a `lopdf` question, not a PDFium one.** Garbage of the right length cannot be
  told from a language nobody here reads, so every rule over the code points is a heuristic
  that will call a real document broken. The file answers it directly: a font either
  declares what its glyphs mean or it does not. The operative field is the descendant's
  `/CIDSystemInfo /Ordering`, **not** the encoding name — `/Encoding` decides code to CID
  and says nothing about CID to Unicode.
- **A page `lopdf` cannot account for is unknown, never clean.** The two parsers disagree
  about page counts more often than one would like and always in the dangerous direction:
  `lopdf` reports zero pages for `incr-encrypted-pw.pdf`, which PDFium paginates normally,
  and an empty answer reads as "no page has a problem".

### Public, MIT-licensed, and CI on both platforms

- **The repository is public and MIT-licensed.** `LICENSE` had to land *before* the flip,
  not after: a public repository with no licence is all-rights-reserved, and anyone who
  cloned in the gap would have had no grant.
- **No history rewrite was needed**, which is the expensive half of going public and the
  one that cannot be undone cheaply. All 108 commits across every ref were authored and
  committed as the `tstone-1` noreply address; there were no tags, no `refs/pull/*`, no
  forks and no workflow run logs to become visible. Verified by scanning every ref rather
  than by comparing local tags to remote ones — the portfolio records a tag that survived
  a first cleanup round precisely because it was stale on *both* sides and therefore
  matched.
- **The pre-flip audit found two files, and neither was a secret.** The AGPL rationale
  named an employer and its internal systems as its worked example, and `ocr.rs` used the
  employer's name as a test string in five places. Both were associations rather than
  leaks, and the licensing argument reads the same without them. The scan that matters is
  for *values* across the tracked tree, not for gitignored *paths*: `testdata/private/`
  has been gitignored since the beginning against exactly this, and it turned out never to
  have existed, so the only real question was what had been pasted into source.
- **`.github/workflows/ci.yml`** — the gates on `macos-latest` and `windows-2025`, on
  every push to `main` and every pull request. It invokes `scripts/gates.py` rather than
  restating its commands, so the gate list still lives in exactly one executable place.
  Written for a hostile fork: `pull_request` not `pull_request_target`, `contents: read`,
  and no secret referenced — the six `APPLE_*` secrets survive the flip and stay confined
  to `release.yml`, which triggers on a tag push and is unreachable from a fork.
- **`SECURITY.md`**, with a scope section that says what a *correct* answer looks like: a
  redaction reported as `not verified` is by design and is not a finding, and PDFium's own
  defects belong to Chromium, which ships it to rather more people.
- Bundle metadata — publisher, copyright, category, homepage, descriptions — which was
  empty and would have shipped an installer with no author on it.
- **An app icon**, replacing the Tauri scaffold logo that had been in place since the first
  commit. A paper page on a charcoal tile with a black bar across it that overhangs both
  page edges, and a thin amber rule under the bar. The bar is a redaction, which is the one
  capability that is both the differentiator and a hard constraint in the design, and a
  solid horizontal is the shape most likely to survive 32 px. The vector source is
  `design/icon.svg` and the seventeen raster files regenerate from it with
  `npx tauri icon design/icon.svg`. It is kept **outside** `src-tauri/icons/` deliberately:
  this repository has already been bitten once by a bundler enumerating a directory and
  registering what it found there. Two earlier candidates were rejected after rendering
  them rather than by argument — a paper tile with the same bar read as a list with a
  selected row once the page silhouette was gone, and a diagonal cut vanished into the dark
  tile at small sizes. The mobile icon sets `tauri icon` also emits were deleted; this is a
  macOS and Windows application.
- Two present-tense claims about a third-party notice file were written into `README.md`
  and `AGENTS.md` and then corrected in the same session before either was committed. The
  file does not exist; the obligation is real (PDFium is BSD-3-Clause, the crate tree is
  MIT / Apache-2.0, and both require notices reproduced in *binary* distributions) and it
  blocks the first release rather than the repository being public. `BUILD.md` step 6
  exists for this exact failure and it still took writing the sentence twice to catch it.

### A corrupted legal notice, and a pin that matched on the wrong axis

- **The notices file shipped FreeType's required attribution with the copyright sign
  destroyed.** `read_text` decoded with `errors="replace"`, and
  `vendor/pdfium/licenses/freetype.txt` is Latin-1, so its `0xA9` became U+FFFD —
  `copyright <?> <year> The FreeType Project`, in the credit line that licence *requires*
  be reproduced. Exactly one replacement character in 469 KB, which is how it passed
  generation, review, the staleness gate and the cross-platform byte-equality check: the
  corruption is deterministic, so every one of those compared it against itself and agreed.
  Decoding is a codec chain now — UTF-8, then cp1252, then latin-1, which maps every byte
  and cannot fail, so no path reaches `errors="replace"`. A fallback prints a `[note]`
  naming the file and codec. This is the quiet direction of the `text=True` bug above: that
  one raised and cost two rounds of debugging, this one substituted silently and cost a
  wrong legal notice in every installer built since the file was added.
- **`check_toolchain.py` now asserts the host triple, not only the version.** A bare
  `channel = "1.97.1"` carries no target triple, so rustup resolves it against its *default
  host triple* — a different setting from the default *toolchain*, with nothing keeping
  the two in step. On the Windows development machine the default toolchain was
  `stable-x86_64-pc-windows-msvc` and the default host was `x86_64-pc-windows-gnu`, so
  adding the pin silently moved that machine from MSVC to GNU; rustc reported the pinned
  1.97.1, clippy and rustfmt matched its commit hash, the gate said `[OK]`, and the build
  died three gates later on a missing `dlltool.exe`. CI cannot catch it — GitHub's windows
  runners default to MSVC, so the pin resolves correctly there and stays green forever.
  Fixed on the machine with `rustup set default-host`, and in the gate so the laptop and any
  fresh clone are told rather than left to discover it. Proved with the real GNU toolchain
  still installed: same version, same hashes, every pre-existing check passing, only the new
  one firing.

### Third-party notices, and what CI found on its first run

- **`THIRD-PARTY-NOTICES.md`** and `scripts/third_party_notices.py` that generates it —
  325 crates, 4 npm packages and 16 PDFium components — shipped inside both installers as
  a bundle resource. This is the binary-distribution obligation that a root `LICENSE`
  satisfies nothing of, and it is now the ninth gate rather than a step someone remembers.
- **The licensing sweep this project rests on was structurally incomplete, and the gap was
  the part that parses PDFs.** `cargo metadata` sees 531 packages and cannot see inside a
  prebuilt blob, so the **fourteen C++ libraries compiled into libpdfium** — FreeType,
  ICU, libjpeg-turbo, libpng, libtiff, Little CMS, OpenJPEG, zlib, Abseil, AGG, fast_float,
  simdutf, llvm-libc — had never been checked against "no AGPL or GPL, ever". They are now,
  from `vendor/pdfium/licenses/`. Two GPL strings are in there and both are benign:
  `icu.txt` covers ICU4C's autotools scripts under the Autoconf exception, and
  `llvm-libc.txt` is Apache-2.0 WITH LLVM-exception, whose GPLv2 clause *waives* Apache
  terms rather than imposing GPL ones. Allowlisted by file and by mechanism, with a warning
  if an entry names a file that has gone.
- **The npm half was a guess and is now a measurement.** The first draft named the shipping
  packages by hand and was wrong in both directions — `tslib` is not emitted at all, and
  `esm-env` is, as a Svelte transitive marked `"dev": true`. It produced the right *count*,
  four, which is the part worth keeping: a total that matches is not evidence that the set
  matches. It now reads `dist/assets/*.js.map`, the bundler's own account of what it emitted.
- All three of the gate's failure modes were proved by mutation before it was trusted, and
  the script was restored by byte digest afterwards rather than by eye.

- **`.github/workflows/ci.yml` ran for the first time and failed on both platforms, for two
  unrelated and both correct reasons.**
- **Windows had been broken for two days.** `examples/ocr_probe.rs` imported
  `tpdf_lib::ocr_vision` unconditionally, and that module is `#[cfg(target_os = "macos")]`
  — so clippy, `cargo test` and `cargo build --examples` all failed there while the same
  commit showed 9/9 on a Mac. Gates run where you are standing, and a green sweep is a
  statement about one machine that reads exactly like a statement about the product. Fixed
  with the repository's established shape: a refusing `main`, a dispatching `main`, and the
  body in `src/probes/ocr_probe.rs` reached by `#[path]`. `ocr-probe` still passes 6/6 on
  macOS after the move.
- **macOS failed because a test did its job.** `print.rs`'s third-parser check asserts
  `examined > 0` so that six `[SKIP]` lines cannot pass as six successes, and CI generated
  no fixtures. `ci.yml` now generates the two dependency-free ones and **states in the
  workflow which it deliberately does not** — the fonttools ones embed a per-runner system
  font, and `make_incremental_pdf.py` writes ~550 MB on purpose.
- **And the notices file was a function of the platform that generated it**, found on the
  next CI run when macOS went 9/9 and Windows failed `notices` alone. `bblanchon/pdfium-binaries`
  ships the same fifteen licence files in both archives and **nine differ**: eight by line
  endings, which `read_text` already normalised and which were therefore invisible — the
  failure that survives is the one whose sibling you handle by habit — and `licenses/pdfium.txt`
  by carrying a `//` comment prefix on macOS and none on Windows. Stripped per line now, and
  the property is testable rather than claimed: `--cross-check <other-pdfium-dir>` renders
  against a second archive and requires byte equality. Run it after any pin bump.
- Diagnosed **from a Mac**, by staging the Windows archive with `fetch_pdfium.py --platform
  win-x64 --dest`, rather than by waiting on CI. The input that differs can usually be fetched.
- The first fix for it did not work and is recorded: `normalise_licence_text` originally
  stripped the prefix only when 80% of a file's lines carried it, but `pdfium.txt` is
  PDFium's licence followed by a dozen others and only the first block is prefixed — 27
  lines of 196 — so the guard declined and the verification still failed. A threshold
  chosen from an imagined input, off by a factor of five.
- `--check` now prints the **diff** rather than the word "stale", which is the change that
  made any of this diagnosable. A gate that fails on a machine you are not sitting at is
  only actionable if its message carries the evidence.
- **The Rust toolchain is pinned** — `rust-toolchain.toml` at 1.97.1 with clippy and
  rustfmt. There was no pin before: the Macs used whatever rustup had and CI used whatever
  `stable` was that morning, so with `-D warnings` a new lint could turn `main` red with
  nobody having changed anything, landing on whoever pushed next rather than on whoever
  chose to upgrade.
- **The pin is enforced, not merely present, and that was the whole difficulty.**
  `RUSTUP_TOOLCHAIN` overrides `rust-toolchain.toml` completely and silently, and all three
  workflow jobs used `dtolnay/rust-toolchain@stable`. Adding the file alone would have given
  the worst outcome available: the pin visible in the repository, absent from every CI build,
  green either way. Both workflows now run `rustup show`, and `scripts/check_toolchain.py`
  is the new **first** gate — if the compiler is not the one we think, every result after it
  is about a different toolchain.
- Proved by mutation, which also settled the premise rather than trusting an action's
  documentation: `RUSTUP_TOOLCHAIN=beta` produced rustc 1.98.0 against a 1.97.1 pin.
- Two mistakes kept in the trap. A toolchain's components have **unrelated** version schemes
  — rustc 1.97.1, clippy 0.1.97, rustfmt 1.9.0-stable — so the first draft's "the minors
  match" failed on a correct toolchain; the real oracle is the shared **commit hash**. And
  the mutation proving the gate was run through `| tail`, so the exit code read was `tail`'s
  and printed `exit=0` for a run that had correctly failed — in the one command whose entire
  purpose was reading an exit code, with an entry in this repository saying not to.
- `gates.py`'s summary column is derived from the gate names now; `toolchain` is nine
  characters and the hardcoded width of 8 broke the alignment the day it was added. Nothing
  parses that output, but a hardcoded column width is the same shape as the padded-column
  trap.
- **The pin is verified on both platforms**: `pinned=1.97.1 rustc=1.97.1
  RUSTUP_TOOLCHAIN=(unset)` on macOS and Windows alike, so `rustup show` plus the file does
  what the action would have prevented.
- **And the Windows `notices` failure was never staleness.** The script had **crashed**, and
  `gates.py` printed that gate's static reason — "THIRD-PARTY-NOTICES.md is stale" —
  which sent two rounds of investigation after a content difference. `subprocess.run(...,
  text=True)` decodes with the locale codec, cp1252 on Windows, and `cargo metadata` emits
  UTF-8 containing `0x81`: it comes from a crate author's name, `Emilio Cobos Álvarez`, whose
  `Á` is `C3 81`. `.stdout` then arrives as `None` and `json.loads(None)` raises a TypeError
  about JSON types that mentions no encoding.
- This is a trap **this repository already had an entry for**, reintroduced in a new script
  on the same byte, in a session that had read it. Fixed with `encoding="utf-8"` in
  `third_party_notices.py`, `check_toolchain.py`, and `mutate_rust.py` — the last a
  pre-existing latent instance in a harness documented as passing on Windows, which reads
  `cargo test` output from a crate whose sources contain that byte.
- `gates.py` prints the **exit code** on failure and words the reason as "usually means". A
  checker that dies and a checker that reports a failure are different events, and they had
  the same label.
- 5 new traps, 211 in the index.

### Phase 1 — case folding in search

- **The fold case-folds rather than lowercasing.** `char::to_lowercase` is the operation for
  *displaying* text and leaves `ß` alone, since it is already lowercase; `default_case_fold` is
  the one Unicode defines for caseless *matching*, which is what a find bar does. Taken as a
  decision, not a fix: the same operation folds `ﬁ` to `fi`, which `search.rs` had refused.
- **It fixed two of the three consequences, not three** — the prediction was wrong and the
  difference matters. `strasse` now finds `Straße` and `οδος` now finds `ΟΔΟΣ`. `istanbul` still
  does not find `İstanbul`, because that difference is a **combining mark** rather than a case:
  `İ` folds to `i` + U+0307 exactly as it lowercased. Removing the dot is accent stripping, a
  separate decision; Unicode's Turkic mapping would do it and also folds `I` to `ı`, which is
  right only for Turkish and nothing here knows a document's language.
- **And the ligature cost is near-theoretical.** U+FB01 is in the same Alphabetic Presentation
  Forms block as the Arabic this corpus had already shown PDFium normalising, so a page typeset
  `ﬁnal` arrives as five plain letters and the fold's ligature rule is never reached from the page
  side. It is reached from the *query* side: a reader who pastes a ligature into the find bar used
  to get nothing and now gets the word. The trade turned out one-sided.
- `caseless` (MIT), whose only new transitive is `unicode-normalization` (MIT OR Apache-2.0) —
  checked with `cargo metadata` over all 531 packages rather than read off a README.
- One asymmetry that cannot be removed: a **pattern** is not folded, because a regex source is
  not text. It gets the engine's `i` flag, so the length-changing folds do not apply on the
  pattern side.
- A `ﬁnal ﬂour` line on the folding page, 5 new unit tests including one pinning what folding
  does **not** fix, and 2 new mutations; the redundant second one was removed after running it
  showed the first already catches both halves. 2 new traps, 206 in the index.

### Phase 1 — encodings that are absent, broken or predefined

- **`testdata/make_encodings_pdf.py`**, the other half of the Phase 1 sentence about *"malformed
  encodings and custom CMaps"*. Three pages: a CID font with **no `/ToUnicode` at all**, one whose
  `/ToUnicode` maps CIDs to lone surrogates, and `/UniJIS-UCS2-H` over a **non-embedded**
  KozMinPro. A separate corpus from `multilingual.pdf` because the subject differs — those pages
  are correct documents in other scripts, these are documents whose statement of what their bytes
  mean is missing or wrong. `examples/search-probe` reads both unchanged: 23/23 with 7 not
  applicable.
- **A defect in the regex path, and a total one.** A pattern was compiled case-sensitively against
  a haystack the fold had already lowercased, so with match-case off **any uppercase letter in a
  pattern matched nothing**. `compile` now sets the `i` flag — folding the pattern source is not
  an option, since it would turn `\S` into `\s` and `[A-Z]` into `[a-z]`. It survived because
  `compile`'s own doc comment asserted the invariant it was breaking, and because the harness
  builds its pattern from a word on the page, so every corpus with ordinary prose agreed by
  accident.
- **A code-point index sliced with `String.prototype.slice`** in the cross-page phrase check —
  in the two lines directly under a comment about checking the index spaces. Sliced by code point
  now.
- **What the corpus established about PDFium.** With no `/ToUnicode` it does not fail: it returns
  eighteen characters of plausible garbage for eighteen drawn, and the page is **not textless**,
  so the one honest signal the find bar has does not fire and a reader searching for a word they
  can see gets *no matches*. There is a third state between "text" and "no text" that nothing
  represents; a detector needs no heuristic (the font either declares a `/ToUnicode` or it does
  not) and surfacing it is a product decision, recorded in `docs/PLAN.md` rather than built.
  Separately, the vendored build **does** carry the predefined Adobe-Japan1 CMaps.
- **The replacement-character path is now reached by a fixture**, where it had been covered by
  unit tests alone — and the same page pairs two unrelated broken entries into one astral
  character, which is what decoding UTF-16 means and is pinned so the length is not read as a
  defect later.
- 3 new unit tests on the regex switch, 2 new mutations for it, and a new `encodings` runner with
  2 more — all caught. All **ten** corpora report the same 157 check names, sets diffed pairwise.
  Seven new traps, 204 in the index.

### Phase 1 — search on text that is not English

- **`testdata/make_multilingual_pdf.py`**, the corpus `docs/PLAN.md` Phase 1 names as one of two
  items not to be estimated as viewer polish. Four pages, one property each: Japanese with no word
  separators and a Latin token inside the run, Arabic in base letters *and* in presentation forms,
  a folding page (NFC against NFD, a Turkish dotted capital, Greek final sigma, `ß`), and a code
  point above the BMP. Identity-H over a subsetted CIDFontType2 throughout, per-page font selection
  with a hard error naming the missing character, and a self-check that refuses to write a fixture
  that has stopped discriminating.
- **`codes` is now what it always claimed to be: one Unicode scalar per index.**
  `FPDFText_GetUnicode` is a UTF-16 API, so PDFium reported U+20000 as two lone surrogates with one
  box each — `char::from_u32` refuses both, the fold dropped them, and a CJK Extension B ideograph
  was **unfindable while plainly visible on the page**. `extract` joins the pair and unions the
  boxes; an unpaired surrogate becomes U+FFFD rather than being dropped, which would shorten the
  page and shift every box after it. JavaScript had been reassembling the halves by accident, so
  only a Rust-side assertion could see it.
- **A combining mark no longer opens a line of its own.** An acute sits above the x-height and its
  box does not touch a word with no ascender — measured, a 0.96 pt gap — so `resumé` written
  decomposed read as three lines and the accessibility tree announced them that way. `café` hides
  it, because the `f` drags the band up into contact. Keyed on `\p{Mn}`/`\p{Me}` rather than on
  geometry, which answers the question about the character instead of about where it was drawn.
- **`examples/search-probe`**, 60/60 with 9 not applicable: per-page text against the manifest,
  per-query hit **counts**, and per-hit assertions that the indices address the text the match
  claims and that every hit is paintable. Nineteen queries, each labelled *stated*, *measured* or
  *decided* so that a product decision cannot be mistaken for a measurement.
- **What the corpus established about PDFium**, both the opposite of what was assumed: it maps
  Arabic **presentation forms to base letters** on extraction, so a base-letter query finds shaped
  text and a presentation-form query finds nothing; and it recovers **logical order** from a
  right-to-left run, so a query in reading order matches.
- **What it established about our fold**, all one cause and all now recorded as decisions:
  `strasse` does not find `Straße`, `istanbul` does not find `İstanbul`, and Greek `οδος` finds
  neither spelling. `search.rs` had documented *"`ß` lowercases to `ss`"*, which is false — `ß`
  uppercases to `SS`. Lowercasing is not case folding; taking case folding means a dependency and
  also means folding `ﬁ` to `fi`, which the same module says it does not do.
- **Two harness defects the corpus exposed.** `viewer_check.py`'s word picker was `/[A-Za-z]{5,}/`,
  so **seventeen** search checks skipped on a Japanese page while printing *"page 1 has no
  extractable text"* about forty-nine characters — unexercised checks *and* a false reason. Twelve
  run now. And the drag check had no precondition for "there is text where I dragged", so a page
  with lines spread down an A4 sheet read as a defect.
- 10 new unit tests (surrogate pairing, and the index translation no fixture reaches), 5 new
  front-end tests, and 9 new mutations — 3 Rust, 4 front-end, 2 through the new `search` runner of
  `scripts/mutate_viewer.py` — all caught. All **nine** corpora report the same 157 check names,
  sets diffed pairwise.

### Phase 1 — a document's own reading order, read and proved

- **`src-tauri/src/structure.rs`** reads a page's `/StructTree`: the runs in the order the
  document says they should be read, each with the element's type as the document spells it
  (`H1`, `P`, `Note`, `TD`) and the path it sits at. Answers the half of `docs/PLAN.md`'s
  accessibility note that called geometric reading order *"a real limitation rather than a
  missing nicety"*.
- **No second extraction.** `FPDFText_GetTextObject` gives the page object a character was
  drawn by and `FPDFPageObj_GetMarkedContentID` gives that object's mark, so a character index
  resolves to a marked-content id directly and a run lands in **the same character indices**
  selection, search and the accessibility tree already use. Parsing the content stream and
  correlating it with the extractor would have been the third independent extraction here,
  which is the failure `text.rs` opens by warning about.
- **`testdata/make_tagged_pdf.py`**, and the discrimination is the point: page 1's margin note
  reads third by geometry and last by the tags, page 2 is a control tagged in the order geometry
  would infer anyway, and the generator refuses to write a fixture that has lost the difference.
  Poppler's `pdftotext` reads page 1 geometrically, which is external evidence that the fixture
  is not merely self-consistent. `qpdf --check` accepts the file.
- **`examples/structure-probe`**, 10/10 on the tagged fixture with the untagged control. It
  asserts the order matches the tags **and** does not match the geometry, and resolves every run
  through a fresh extraction of the page rather than trusting the run's own report.
- **The bound and the honest invariant.** The tree is hostile input like the outline, so the walk
  is bounded in depth and elements and the truncation is reported. "Every character is claimed"
  is *not* the invariant — PDFium's generated separator between two text objects belongs to
  neither element — so what is asserted is that nothing **visible** is left out.
- 7 unit tests on the span logic, and 4 mutations against the probe, all caught.
  `scripts/mutate_viewer.py` now drives two harnesses, selected with `--runner`; the structure
  one needs no webview and runs in 15 s a mutation.
- One new trap, index now 177.

### Phase 1 — headings announced as headings, and a harness that names its silence

- **`H1`--`H6` reach the accessibility tree as `h1`--`h6`**, and a bare `/H` as `h2`. This is
  the reason to read element types at all: "jump to the next heading" and "list the headings"
  are how a screen-reader user skims, and neither works on a page of paragraphs however well
  ordered. Closes the first half of what `docs/PLAN.md` listed as *"absent: headings and table
  semantics"*.
- **Granularity follows who drew the boundary.** A tagged block is handed over as one element,
  because the producer declared it; an inferred block is handed over line by line, because the
  XY-cut's boundaries are a guess and merging on a wrong one joins two columns into a
  paragraph. `ReadingBlock.tag` is `null` for the inferred case, and that `null` means
  *inferred*, not *unknown* — filling it with `"P"` destroys the distinction the split exists
  for. `readingLines` is now written in terms of `readingBlocks`, so the two cannot disagree
  about the order.
- **Table cells and figures deliberately keep `<p>`.** A `TD` outside a `<table>` is not a
  cell, and building a real table needs to know which cells share a **row** — `TaggedRun.path`
  carries element *types*, so two different `/TR`s are indistinguishable. That needs element
  identity from `structure.rs`; faking it produces a table with one row per cell. A `/Figure`
  needs its `/Alt` text, which is not read yet. Every block carries `data-tag` so a type nobody
  handled is visible rather than silently flattened.
- **`spokenText` selected `p`** and would have read a tagged page short by its headings —
  surfacing as the page's *text* being wrong rather than the selector being narrow. Widened to
  every child. Four new checks, 157 names on all eight corpora.
- **`viewer_check.py` now says which silence a timeout was.** A suspended page and a page stuck
  in a loop both present as no output and a live process, and they want opposite responses.
  `diagnose_silence` samples CPU **time** twice before the kill — a delta, because a single
  `ps -o %cpu` is a lifetime average on macOS and a page that worked and then got suspended
  reads as busy. Three bands: suspended, alive and waiting, alive and spinning. All three proved
  against real processes. `mutate_viewer.py` inherits it; `session_check.py` and `open_check.py`
  do not, and `BUILD.md` says so.
- **The fixture gained a second heading level**, because it had to: with one `/H1` on the page,
  the mutation that announces every heading as `h1` produced the right answer and the check
  passed. A property with one value present is the same as none. `structure-probe` is 10/10 on
  the five-block page.
- 11 new frontend tests, 91 frontend mutations and 5 tagged-viewer mutations, all caught. Three
  new traps, index now 187.

### Phase 1 — a tagged page is read in the order the document says

- **`reading.ts` believes the tags where it has them.** `usableRuns` is the whole decision —
  the runs are used when they claim every *visible* character, and the geometry otherwise —
  and it is the only place either route is chosen, so the accessibility tree and the copy path
  cannot disagree about which one ran. Both consumers go through `readingLines`, so neither
  needed a call-site change; the runs travel on `PageText`, which already crosses the worker
  boundary.
- **The tags decide the order of the blocks; the geometry still decides the lines inside one.**
  A tagged run is a paragraph and a screen reader is handed lines. Emitting a paragraph per
  element is a separate question and is now a change to `a11y.ts` alone.
- **Every character keeps its place.** Runs do not claim PDFium's generated separators, and
  emitting only the claimed characters lost six of them — the page came back six characters
  shorter than the page. Each character now has an owner, so the tagged order is a permutation
  of the page, which is the invariant worth asserting and was not being asserted.
- **A comma no longer opens a line of its own.** Pre-existing in the *geometric* path and found
  by the new fixture: a comma drops below the baseline and overlaps its line by 46% of itself,
  under the banding threshold, and the 0.01 pt-tall spaces then matched the comma's new band. One
  line came back as `inthemaincolumnandclosesthesection` and a second holding `, .` and six
  spaces — read aloud and copied exactly like that. A box too short to be a line of text now
  joins the line it touches.
- **`tagged.pdf` is the eighth corpus** for `viewer_check.py`, and its manifest gained the three
  fields that harness already reads, so the reading-order check asserts its lines in tagged order
  against a file a different program wrote. Two new checks, 155 names on every corpus, sets
  diffed pairwise.
- Adding it exposed **three checks whose preconditions were written as assertions** and had never
  met a two-page document; all three now skip with the reason printed. `mutate_viewer.py` grew a
  `viewer-tagged` runner and now refuses a mutation whose expected check skipped in the baseline
  — which would have reported SURVIVED.
- 11 new frontend tests and 1 Rust test; 85 frontend mutations, 23 Rust, 17 viewer, all caught.
  Seven new traps, index now 184.

### Phase 1 — the command list, moved somewhere a check can reach it

- **`src/lib/appcommands.ts`**: the twenty-nine commands and the window-key routing move out
  of `App.svelte`, which is where `docs/PLAN.md` recorded them as *"covered by nothing"* —
  structurally, since `viewercheck.ts` runs instead of that component ever booting. The move
  was verified mechanically: ids and titles identical and in order, every comment preserved,
  and `App.svelte` outside the two moved blocks byte-identical to `HEAD` bar three imports.
- **36 new checks in `viewercheck.ts`**, 153 names on every one of the seven corpora and the
  name sets diffed pairwise rather than counted. Every command is driven the way a reader
  drives it — open the palette, type the title, press Enter — with the title asserted to
  rank first beforehand, and the ones reaching the viewer asserted against a real viewer
  moving. ⌘K goes through the real routing, asserted closed first and with a bare `k` asserted
  not to open it.
- **A coverage audit that cannot be reopened silently.** Every command is classified as driven
  against the viewer, driven against a recorded action, or not driven *with the reason*; the
  check asserts the table and the registry are the same set, so a command added tomorrow turns
  it red until somebody decides how it is covered.
- **`scripts/mutate_viewer.py`**, the third mutation harness — the other two drive `cargo
  test` and `vitest`, and none of this is reachable from either. 15 mutations, 15 caught. Its
  own cross-check fired on the first run: it read `viewer_check.py`'s stderr as well as its
  stdout and counted the wrapper's `[FAIL] exit 1` as a check, so every mutation came back off
  by exactly one and was reported as a **broken run** rather than as caught or survived.
- Two defects in the new checks, both already-named traps: the phase left the viewer rotated
  and turned eight later assertions red across three phases, and the `enabled` guard was
  written around a shared mutable binding whose behaviour this repository cannot account for
  (see the trap of that name — the check now builds a second registry instead).

### Phase 1 — the three things search could not do

- **Regular expressions.** A third option, matched against the same *folded* sequence a literal
  gets, so a pattern and a literal mean the same thing by the same switches and a hit stays in
  the character indices the highlight already uses. Two consequences pinned by tests and stated
  in the module docs: `\n` never occurs, and `^` anchors to the page rather than to a printed
  line. `regex` was already in the tree transitively, `MIT OR Apache-2.0` read out of `cargo
  metadata`, so declaring it adds no package.
- **A pattern that does not compile is reported, not answered.** `PageMatches` carries a
  `problem`, the walk stops on the first, and the find bar shows the reason where the counter
  goes — "no matches" for `foo(` is a statement about the document.
- **Search within a selection.** The scope is a snapshot taken when the reader scopes the
  search, not a live reading: clicking on the page dismisses a selection, and a live scope
  would widen to the whole document while the label still said otherwise. Applied to the
  results rather than to the haystack, so the whole-word boundary still reads the characters
  either side of a hit on the page and a snippet still shows the page's own context.
- **Matching across a page boundary.** The tail of each page is handed to the request about the
  next one; a straddling hit is anchored where it starts, carries `endPage`, and is highlighted
  on both pages. The break is **whitespace** — a page's text does not end with any, so a plain
  concatenation reads `rasterappearance` and matches nothing — and a word the break splits is
  not rejoined, exactly as a word a line break splits is not. The wrapped walk's one unexamined
  join is closed by a single extra request.
- 10 new Rust tests (46 in `search::`, 221 in the library), 5 new checks in the running app.
  The scoped check took three attempts to become able to fail: first it compared against the
  document total, which the page list alone explains; then it computed its own precondition
  from the results, so a mutation that stopped clipping turned it into a `[SKIP]` instead of
  turning it red.
- **A mutation found a latent hang.** Deleting the whitespace-only guard produced a run with
  no result rather than a red test: `all` is true of an empty sequence, so that guard was also
  what stopped an empty needle advancing the literal walk by zero forever. The empty needle is
  refused first and on its own now, and deleting the whitespace guard turns a test red the way
  a mutation should.
- Five new traps, index now 176.

### Phase 1 — a first OCR engine behind those interfaces

- **`src-tauri/src/ocr_vision.rs`**, macOS Vision implementing `Recogniser`. One crate added,
  `objc2-vision`, `Zlib OR Apache-2.0 OR MIT`, read out of `cargo metadata` rather than
  assumed from the rest of that family; it is the only new package in the tree, since
  `objc2-core-graphics` and `objc2-core-foundation` were already there transitively.
- **`ocr-probe`**, which runs the engine on real rendered pages rather than on synthetic
  geometry. 6/6 on `text-base14`, `text-cid` and `rotated`; `outline-simple` and `form` 5/5;
  `columns` 2/2 with the rest honestly skipped; `vector-heavy` 1/1 against the inverted
  claim, since a page with no text is one where reading nothing is the correct answer and
  reading something is the engine inventing it.
- **The coordinate flip is now verified against the engine, not against arithmetic.** Vision
  reports boxes normalized with the origin bottom-left; everything here is points, top-left,
  y down. `normalised_to_points` had five green unit tests that could not have caught a
  wrong assumption about what Vision *means*, so the probe asserts content-at-a-position:
  the word the document places highest must come back highest. Removing the flip turns that
  red with `read gap -119 pt against 123 pt in the document`, and takes both gate checks and
  two unit tests with it.
- **Three defects came out of running it, all in the checking rather than the gate**, and each
  is now a trap: an engine's bounding box is looser than the pixels it was given, so strict
  containment rejected a control the engine had plainly read; a strip cropped flush to a span
  clips its ascenders and the engine misreads its own text; and matching a span by substring
  found a different occurrence than the one measured, which let the y-flip check pass by 1 pt
  on an 842 pt page. Index now 171.
- 19 tests. The 8 mutations still catch 8, each tripping the predicted test.

### Phase 1 — the OCR interfaces

- **`src-tauri/src/ocr.rs`**, answering `docs/PLAN.md` §10 question 10 by defining the
  interfaces rather than by deciding which phase owns them. §9 was right and §8's
  enumeration of Phase 1 had a gap. No engine is implemented: which engine runs is a
  platform question, and the part that has to be correct is above it.
- **The verdict is three-valued.** Search and redaction verification want opposite things
  from an empty OCR result — for search a poor answer, for §6 step 4 the entire claim, and
  §6 step 4 is the only check that can speak about an image carrier at all. `Legibility` is
  `Illegible` / `Legible` / `NotVerified`; every engine failure lands in the third. A
  two-valued verdict must report failure as one of its two, and it is always the clean one,
  because a failure produces no findings.
- **`Illegible` is reachable only through a positive control** the engine had to read back
  from the same probe image, in a band appended to it, matched by position rather than by
  string, and **sized from the smallest box the redaction covered**. A control drawn at 48 pt
  proves an engine reads 48 pt and says nothing about the 6 pt footnote that was redacted.
- **`RedactedPixels` requires an `Illegible` verdict** and checks the dimensions of the supplied
  buffer. The caller is responsible for supplying pixels from the document it checked.
- **OCR does not run in the parser worker, measured rather than argued.** Vision under
  `SANDBOX_PROFILE` is killed by SIGTRAP; with all of `/System/Library` readable it fails with
  `nilError`; it needs general `file-read`, which is what the profile most needs to withhold
  from a process parsing a hostile document. It does not need that boundary — a recogniser
  consumes a fixed-size RGBA buffer we rendered, not attacker-authored structure — so
  `OCR_SANDBOX_PROFILE` keeps no-network and no-writes, in a separate process because the
  first rung is an engine aborting its host. `scripts/vision_sandbox_probe.swift` reproduces
  the ladder; it applies the profile post-launch, because `sandbox-exec` would apply it before
  `exec` and die in the loader instead.
- 13 tests, all shown to fail: 8 mutations, 8 caught, and each tripped the test predicted for
  it before the run.
- Two new traps, index now 170: *"A control that is easier than the check certifies nothing"*
  and *"macOS Vision cannot run in the parser worker's sandbox, and it aborts rather than
  refusing"*.

### Measurement — the macOS half of the boundary cost, and a cross-check that disagreed

- **`latency-bench` runs on macOS**, closing the "compiles but has never executed there"
  qualifier it shipped with. Expected shape reproduced exactly on all three fixtures — 3/3,
  3/3, and 3/4 with the documented `[SKIP]` on `vector-heavy` — exit 0 throughout, and its
  four mutations re-proved here rather than taken on trust (4/4 caught, control green first,
  file restored by bytes and verified by digest against `HEAD`). The production worker's
  per-tile boundary cost is **0.071--0.103 ms** on macOS against 0.269--0.309 ms on Windows,
  ~3.5x rather than the 1.5--1.8x the other render constants differ by.
- **No sandbox font substitution.** The Mac run existed partly to check this, since a
  sandboxed PDFium has previously substituted fonts silently while still returning `ok`.
  In-process and worker renders agree to within 0.25% on all three fixtures.
- **The cross-check against `worker-bench --mode latency` disagreed by an order of
  magnitude, and the older harness was wrong.** Its `transport` is a residual and it
  baselines on `ping`, a variant that never renders, so the render-noise floor is left in
  the answer. On `text-base14` the subtraction error is 0.014 ms against a reported 0.015 ms;
  on `vector-heavy` it is 46.7 ms against a reported 46.6 ms, and the correctly baselined
  figure goes **negative**. `worker-bench` now prints its in-process residual and the
  `inproc`-baselined figure beside the two `ping`-baselined ones, and warns when the error is
  as large as the answer — which is every fixture measured so far. Proved able to stay
  silent, because a warning that cannot not-fire is a constant.
- **The affected number was already hedged where it was written, and the hedge had not
  travelled.** `docs/PLAN.md` §3 says the shared-memory figure "is indistinguishable from the
  in-process residual"; the same 0.11 ms is quoted flat in the Phase 0 verdict table, in
  question 10's answer, and in `docs/THREAT-MODEL.md`. All three now carry it. No conclusion
  moves — the boundary is cheap on every version of the number, and the production figure is
  still ~30x under the 3.0 ms webview hand-off.
- New trap, index now 168: *"A baseline that skips the expensive step leaves its noise in
  the answer"*. `AGENTS.md`'s own count of its own index was six behind; the sentence now
  names `grep -c '^### ' docs/TRAPS.md` as the authority instead of asserting a number.

### Phase 0 — feasibility spikes

All seven spikes have documented verdicts and the exit criterion is met. The evidence is
in `docs/PLAN.md`; the traps each one paid for are in `AGENTS.md`.

- **Render pipeline.** Raw pixels over the Tauri custom scheme, 1024²--2048² tiles.
  PDFium charges ~1 s per *render call* on a dense A0 page regardless of how small the
  request is, so small tiles multiply a constant rather than dividing the work.
- **Process architecture.** A worker boundary costs 6 µs of control latency and 0.11 ms
  to move a 4 MB tile through shared memory, against 3.0 ms to hand the same tile to the
  webview. Four workers give 3.9× throughput on a 4P+6E machine. macOS only.
- **Startup.** Warm, cold, and first-launch-after-build are three regimes; the last two
  are the OS. The shell floor is ~250 ms before any application code runs. Warm start is
  276 ms with lazy page geometry and a non-default menu, against a 300 ms target.
- **Text-object round trip.** Both routes reproduce the page with zero collateral pixels,
  but only surgical `lopdf` operator rewriting preserves marked content, and only it
  detects an out-of-subset character instead of silently drawing `.notdef`.
- **Sanitized full rewrite.** A collected `lopdf` rewrite matches QPDF on every hostile
  fixture, so QPDF is not required — but `lopdf`'s own collection is quadratic and the
  mark-and-sweep has to be ours.
- **Incremental save.** The update section stays under a kilobyte whatever the document
  weighs, and beats a full rewrite 8.2× on disk at 337 MB. Signatures stay
  cryptographically intact and stop being trusted, at every DocMDP level.
- **Threat model.** `docs/THREAT-MODEL.md`, with the sandbox profile it implies. The
  vendored PDFium has no V8 and no XFA compiled in, so document JavaScript cannot run
  rather than being switched off.

Known failure, recorded rather than smoothed over: the A0 vector page sustains 60 fps
over a screen that is 0--4% sharp. Frame rate cannot distinguish a viewer that keeps up
from one that has given up, so the criterion now carries a coverage floor.

Closed in Phase 1 on 2026-07-27 — by the progressive render API and stale-request
withdrawal, and **not** by the worker pool, which was measured before being built and
takes a screenful of that page from 8.19 s to 2.55 s rather than to anything scrollable.
Read the closure narrowly: the page never falls below its tier-1 placeholder, which is
what the criterion asks, and it stays 6--10% sharp while moving, which is not a good
experience.

### Added

- **Interactive form-field values are drawn by the cancellable renderer.** The raw PDFium
  path now retains a pinned form environment for the document, notifies it as cached pages
  open and close, and overlays `FPDF_FFLDraw` only after a complete base render. A cancelled
  tile remains an explicitly incomplete tile rather than receiving a complete widget over
  partial page pixels.

  A generated text widget with a value and no stored appearance stream makes the pass
  observable: before the fix the safe and progressive paths differed in 4,587 bytes; after
  it they are byte-identical both uninterrupted and through a forced pause/resume. The probe
  that proves it also now finds PDFium through the shared platform path — on Windows it had
  still looked in macOS's `lib/` directory and told the reader to reinstall a valid DLL.

- **Text comes off a multi-column page in the order it is read.** A PDF carries no reading
  order — only glyphs at positions, in whatever sequence its producer emitted them — so a
  two-column page whose producer wrote line by line across the gutter copied as `alpha one
  beta one alpha two beta two`. `src/lib/reading.ts` recovers the order from the geometry by
  recursive XY-cut, which handles a heading spanning both columns as the same operation on
  the other axis. Wired into copy and into the screen-reader tree.

  Rotation is carried inside it: every rule is written over "along a line" and "across the
  lines", with the direction each runs derived from the backend's own coordinate mapping.
  Without the directions the order is right at 0° and 90° and exactly reversed at 180° and
  270°. On `rotated-90.pdf`, where PDFium extracts the lines backwards, 493 of 534
  characters now come out in a different — and correct — position; on a single-column
  document, none do.

  A drag still selects a contiguous range of character *indices*, so on such a page it takes
  in more than was dragged over. Making the drag geometric means carets carrying a reading
  position, which is a change to the selection model and is deliberately not in this.

  20 unit tests, 12 mutations, and two functional checks against a manifest written by the
  fixture's generator rather than by anything under test — plus a differential one that
  needs no manifest, two pages laid out alike and emitted oppositely having to read alike.
  `viewer_check.py` is at **109 names** across seven corpora.

  Two existing checks rested on the assumption this removes, and were corrected rather than
  quietly relaxed; a third turned out to be decoration, and a precondition was wrong twice
  before it was right. All in `docs/TRAPS.md`.

- **Fit page, actual size, and a zoom you can type.** `⌘9` fits the whole page in the
  window, `⌘1` is 100%, and `⌥⌘Z` asks for a percentage through the same palette argument
  the page jump uses — the zoom ladder is deliberately coarse, so 175% was previously
  unreachable. The toolbar's zoom readout is now the button that opens it, and its tooltip
  says what the zoom is following.

  Under it, the fit stopped being a boolean. Both fits have to survive a resize *and* a
  rotation, so the viewer remembers *which* one to re-apply rather than merely that it is
  fitting something; the old `fitting` flag is gone rather than kept beside the mode,
  including out of the session file, because two records of one fact drift. The arithmetic
  moved to `src/lib/zoom.ts`, which needs no DOM: 18 unit tests and 12 mutations, each
  caught by the test named for it. Six functional checks take `viewer_check.py` to **107
  names**, identical across all six corpora.

  One of those six could not fail, and the mutation is what said so — it measured the page
  against the element's own width, which is 12 px wider than the width a page is fitted into,
  the scrollbar sitting in a gutter over that edge. The run still went red, through an
  *older* check, which is exactly why a count is not evidence for a new one. In
  `docs/TRAPS.md`.

- **A Windows distributable builds** — an MSI and an NSIS installer from `npm run tauri build`.
  It did not before, and the cause is a rule about this repository's layout rather than a Tauri
  bug: **`src/bin/` must contain only declared bin sources.** The bundler enumerates that
  directory and registers the first entry no `[[bin]]` `path =` claims; a `.rs` file is always
  claimed, a *subdirectory* never is. So `src/bin/backend_probe/`, which held only `imp.rs`,
  became a phantom binary named `backend_probe` — pointing at an executable that does not exist
  and colliding with the component id WiX derives from the real `backend-probe.exe`. Those two
  `imp.rs` bodies now live in `src/probes/`, reached by `#[path]`, which leaves module parentage
  and every `super::` in them unchanged.

  It had never been caught because Windows packaging had never been attempted. The installer does
  ship all 17 probe and benchmark executables, about 35 MB of spikes; that follows from declaring
  them `[[bin]]` in the bundled crate, is identical on macOS, and wants its own change.

- **A second launch on Windows hands its document to the running app**, as it does on macOS.
  It used to be a second process with its own window and its own worker pool —
  `RunEvent::Opened` is macOS-only and nothing filled the gap. `tauri-plugin-single-instance`
  (Apache-2.0 OR MIT, no new crate refused by the licensing rule) now forwards the second
  process's argv to the first and exits it; the callback feeds the same `Launch` queue and emits
  the same `OPEN_EVENT` as every other route in, so there is one path for "open this document"
  rather than two that can drift. It also unminimises and focuses the window, because a handover
  that loaded the document behind whatever the reader was looking at would read as nothing having
  happened.

  `open_check.py` now runs **five of six** phases on Windows, up from four. Proved by mutation:
  disabling the plugin turns the phase red with *"nothing ever arrived"* while its control still
  passes. The remaining skip is the cold double-click, which is not a gap — Explorer hands the
  path over in `argv`, already covered by the `argv` phase.

- **Printing works on Windows**, which was the last user-facing capability the platform lacked
  — `present_job` returned `Err("printing is implemented on macOS only")`. `print_win.rs` reads
  the job back with `Windows.Data.Pdf`, the operating system's own PDF stack and the direct
  counterpart of the PDFKit readback on macOS: independent of the `lopdf` that wrote the job and
  the PDFium that drew what the reader saw, so it can attest that the output is readable by
  something else. It then rasterises each page onto a printer device context, because Windows has
  no in-box PDF print API at any layer and every Windows PDF viewer does the same. `PrintDlgW`
  runs the panel, on its own thread so the modal loop cannot freeze the window behind it.

  Windows output is therefore **raster at 300 dpi** where macOS is vector. Pages are requested
  from WinRT as BMP rather than the default PNG, which is what lets `StretchDIBits` take the
  bytes directly and keeps an image decoder out of the tree entirely.

  Adds the `windows` crate, and no crate to the dependency graph: it is already there
  transitively through Tauri's WebView2 stack, and it is `MIT OR Apache-2.0`.

- **`print-probe` drives the whole print path to a real spooler, without paper.** "Microsoft
  Print to PDF" is a real driver, and naming an output file in `DOCINFOW.lpszOutput` stops it
  raising a save dialog — so everything except the panel runs unattended and the result is
  re-read by the OS parser. 8/8 checks. It asserts **ink** rather than a page count, because a
  wrong `BITMAPINFO`, a DC in the wrong mapping mode and a bad blit rectangle all produce the
  right number of blank sheets; mutating the blit away leaves the page count green and only the
  ink red. It also reads its own module table: 80 modules mapped, none named pdfium, with
  `Windows.Data.Pdf.dll` named beside it as what *is* mapped — printing parses in the app
  process on both platforms, and what the boundary buys is that the parser doing it is not ours.

  It found a defect in the code it was written to check, which is the point of writing it:
  **every page was printed at half physical size.** A DIB rendered at 300 dpi was placed onto a
  600 dpi printer DC unit-for-unit, and for a page small enough that the fit-scale never engages
  there was nothing to correct it — a wide even margin that looks deliberate. The probe's
  original oracle, printed ink over sent ink with an order-of-magnitude band, read `0.49` and
  passed; the same formula then failed at `0.01` on an A0 page purely because the paper is 16×
  smaller in area. What holds for both is predicting where the ink should land, from the source
  page's extent scaled by the page-to-sheet ratio: 1% error on the reference run, 48% against the
  reverted bug.

- **Large-format pages no longer allocate half a gigabyte per sheet.** `PRINT_DPI` was applied
  relative to the *page*, so an A0 page rasterised to 9933x14043 — 532 MB as BGRA — for a
  sheet that can show 9 MB of it, and `print-probe` on twelve A0 pages did not finish in two
  minutes. Pages now render at the resolution that yields 300 dpi *after* the fit to paper. The
  constant's own doc comment had done the arithmetic for A4, which is the page size that makes it
  look reasonable.

  What remains, measured and not a defect: one A0 page of 200,000 vector operations takes
  **2m51s**, nearly all of it inside the OS rasteriser and largely independent of resolution. A
  raster print path inherits that, and macOS avoids it entirely by handing vectors to
  `NSPrintOperation`. Avoiding it here needs `IPrintDocumentPackageTarget`, which GDI cannot
  express; not started.

- **Three of `print.rs`'s four third-parser checks now run on Windows**, taking `cargo test
  --lib print::` from 14 checks there to 18. They were `#[cfg(target_os = "macos")]` because
  PDFKit used to be the only independent parser available, which said nothing about the property
  under test — so printing, the one subsystem whose output leaves the process, had no
  independent readback check on Windows at all. Shown to buy real coverage rather than merely
  existing: breaking `effective_rotation` turns both rotation checks red here, including
  `rotated.pdf`'s which-pages-survived case. The fourth needs per-page text, which
  `Windows.Data.Pdf` has none of, so it pins the page count and prints a `[SKIP]` naming the gap.

- **The job object's own two limits are measured**, having been claimed by `win-sandbox-probe`'s
  table since it was written and probed by nothing. Its three authority probes are all
  integrity-level properties, so every rung reported on `lowil` and above while
  `JOB_OBJECT_LIMIT_PROCESS_MEMORY` and `ActiveProcessLimit` went unexercised. With the
  uncontained rung as the control: `bare` commits 1 GB and starts a second process; every rung
  with a job is refused with `1455` (commit charge) and `1816` (process quota). Windows charges
  *committed* memory, so a bomb is refused before a byte of it exists — a step earlier than the
  resident-memory polling macOS is limited to.

- **A Windows worker renders, contained.** `Worker::spawn` builds one off macOS for the first
  time: created suspended, dropped to low integrity, assigned to its job object before it
  executes an instruction, then handed two pipes and the document and tile sections as
  inherited handles named in argv. `worker-probe` is the proof — **11/11 checks** on
  `text-base14`, `text-cid`, `vector-heavy` and `rotated`, tiles **pixel-identical** to the
  in-process render, plus text extraction, outlines and search across the boundary. The font
  substitution the macOS sandbox caused did not recur, as `win-sandbox-probe` predicted.

  `Worker` carries both platforms as per-platform **type aliases**, not an enum: a `Contained`
  where macOS has a `Child`, a `File` where it has `ChildStdin`/`ChildStdout`. Two methods have
  two bodies (`pid`, `epitaph`) and the rest are unchanged, so every macOS line in `worker.rs`
  is byte-identical — which matters because none of this can be re-verified on macOS from a
  Windows machine, and a diff touching only Windows code is the strongest available statement
  about what cannot have regressed.

  Three findings came out of testing it rather than writing it. The parent must close its copy
  of the reply pipe's write end or a dead worker is indistinguishable from a slow one — and
  the check for that has to bound its own wait, because the failure it looks for *is* a hang.
  An epitaph asked the instant a pipe reaches EOF says **"still running"**, since handles close
  before the process object is signalled; `Contained::epitaph` now waits 100 ms, and liveness
  polling still does not. And `TerminateJobObject` exited with `1`, indistinguishable from a
  worker failing on its own, where unix has "killed by signal 11" to say otherwise — so a kill
  now uses a customer-flagged NTSTATUS the epitaph names in words.

  Pre-spawning is unimplemented there and says why — a Windows child is given its document at
  `CreateProcess`, so one started before a file is chosen has nothing to be handed.
  `Worker::spawn_shared` takes every open instead, at the ~6.6 ms macOS saves.

- **`backend-probe` runs on Windows, and passes.** The probe was `#[cfg(target_os = "macos")]`;
  its four platform primitives now have Windows bodies — Toolhelp for its own module list and
  for finding its worker children in the process table, `GetProcessHandleCount` for descriptors,
  and `TerminateProcess` for a hostile kill from outside the pool, which is deliberately not
  `Contained::kill` because the pool has to notice a death it did not cause.

  **36/41, 5 skipped** on `text-base14`; **39/41, 2 skipped** on `vector-heavy`, where a tile is
  slow enough for the withdrawal checks to run rather than skip. No failures. The boundary, the
  pixel comparisons, capacity, crash restart, replacement, retirement, close and descriptor
  return all pass, and the 41 check *names* are unchanged, which is the cross-platform invariant.

  **The two failures it first reported were its own, and the correction is the point.** They read
  as a pool grown to six that keeps one, beside a handle count that never moved — two
  independent observations agreeing on "created, used and destroyed rather than pooled", which
  was written into three documents as an open defect. Both were honest and neither could say
  *when* it was taken: `settled_descriptors` waits up to five seconds for a pre-spawned spare,
  Windows has none, and the wait's verdict was discarded, so it spent its whole bound every call
  — longer than the four-second idle timeout the phase runs at. The instrument retired the pool
  and then measured it. The spare clause is now asked for only where a spare can exist, under a
  single named `PRESPAWNS` shared with the spare-lifetime skip, and a wait that expires prints a
  `[WARN]` instead of passing for a slow one. **Nothing in `workers.rs` changed.**

- **Windows pre-spawns workers too.** A worker can now be started, contained and warmed before
  a file is chosen on both platforms. The handover is the only part that differs: macOS sends a
  descriptor as `SCM_RIGHTS`, Windows `DuplicateHandle`s the document section **into the running
  child's handle table** and sends a `Handover` line naming the number it wrote — the direction
  integrity levels permit, so it crosses the boundary structurally rather than by luck. A message
  of its own rather than a `Request` variant, which makes a second handover unsayable instead of
  something the child must refuse. Containment is unchanged and unconditional: the child is
  created suspended, dropped to low integrity and put in its job before it executes an
  instruction, whether or not it has a document yet.

  Measured with `prespawn-bench`: **8.4--9.6 ms saved per open**. The saving has a different
  *shape* from macOS and that is the finding — there ~7.4 ms of it is the system-font walk, here
  ~1.4 ms is, so on Windows pre-spawning buys the fixed floor (`CreateProcess`, the loader,
  mapping `pdfium.dll`, the token, the job) rather than font enumeration. First Windows numbers
  in the repository, labelled as such.

  `backend-probe` now runs the spare checks there: **37/41** on `text-base14` and `text-cid`,
  **38/41** on `outline-hostile`, **40/41** on `vector-heavy`, no failures, with the spare
  identified and excluded from the pool at open and taken with its service at the end.
  `viewer_check.py` re-run on four corpora, since this changes the app's own behaviour — all
  green, 44 modules at peak, no `pdfium` among them.

  Two things it broke on the way, both in checks rather than in code. `closing gives back every
  descriptor opening took` went red at *137 / 145 / 142* — one spare's worth — because its
  three samples were raw and an `open` starts a replacement spare on another thread; macOS was
  winning that race and Windows does not, so they go through `settled_descriptors` now. And the
  test asserting that `prespawn` refuses on Windows failed on its own, which is the evidence the
  behaviour changed; it is replaced by one pinning `PRESPAWNS` against what `prespawn` actually
  does, proved able to fail by restoring the stale value.

- **`pool-bench`, `prespawn-bench` and `tile-bench` run on Windows.** The first two gated the
  `--render-worker` re-exec on `#[cfg(unix)]`, left from before `worker_child` compiled there; a
  binary that re-execs itself as a worker and then refuses to be one is not degraded, it is
  unrunnable. All three hardcoded `vendor/pdfium/lib`, which on Windows exists and holds the
  import library, so the failure lands at `LoadLibraryExW`. `tile-bench` also gained a real
  `peak_rss_mb` there (`GetProcessMemoryInfo`/`PeakWorkingSetSize`) in place of `NaN`, keeping
  the `NaN`-on-failure contract.

  **`tile-bench` had never refused anything** — the documented list of four blocked binaries was
  wrong about two of them, in the direction a list written by reading always errs. `worker-bench`
  is the one real refusal, and its reason is accurate: its own POSIX worker, fd passing and SBPL
  bisection, sharing no mechanism with the job-object model.

- **The render constants are measured on Windows, and `docs/PLAN.md` §4 holds with worse numbers.**
  Same generated A0 fixture, same PDFium pin. Spatial culling intact — a 256² tile is **3.8%** of
  a full render against 4.3% on macOS — and the per-render floor is real but larger: **~1.3 s**
  against ~1 s, with a full page at **35.1 s / 88.3 s** for 1x / 2x against 22.8 s / 48.4 s. The
  ratios that drove the architecture reproduce; every absolute number is **1.5--1.8x worse**, so a
  latency budget written against the macOS figures is optimistic here by about a third. Peak RSS
  532 MB. Cross-checked against `backend-probe`'s independent 1536 ms 512² render of the same
  document on the same machine before being believed. The cheap-page half is flat (0.6--0.9
  ms/Mpixel, no floor), which confirms the asymmetry the plan bets on but is **not** a
  cross-platform comparison — macOS measured a fixture this machine has not generated.

- **A pool buys a screenful 3.6x on Windows, and nothing past six.** `pool-bench` on six 1024²
  tiles of the A0 page: monotone gains to six workers and nothing at eight, the same shape as
  macOS's 3.22x-and-nothing, with six stable to 0.01x across two runs. The intermediate sizes are
  reported as **not** conclusions — pool 4 moved 1.99x to 2.29x between identical runs and the
  per-round warm figures span 20%, so only the six and the flat eight are outside the spread.

- **A dying worker's diagnostic is one write.** Rust's stderr is unbuffered and `write_fmt`
  issues a write per format piece, so with every worker of every pool inheriting one handle the
  pieces interleave — a `pool-bench` run of ~120 workers ended holding `[worker] ` with no
  message, which is indistinguishable from a worker that failed with an empty reason and is the
  one thing that line exists to rule out. It is a `format!` and a single `write_all` now, verified
  by making a worker fail and reading its message back. Every error path reaching it produces
  non-empty text, checked; the fragment did not recur on a stderr channel of its own, which is
  also why the capture channel is now part of the trap.

- **`worker-bench`'s refusal named a Windows design that was measured out.** It cited "restricted
  tokens" and "named section objects"; `win-sandbox-probe` established that a restricting SID
  stops the loader before `main`, so containment is a low-integrity token in a job object, and the
  sections are anonymous because a name is something another process can open. A wrong reason on a
  refusal is worse than a vague one — it is a design instruction, and someone reading it to build
  the spike would have built the two rejected things. It now also says what a spike would measure
  that nothing else does. Two stale `// The child half exists only on unix` comments removed.

- **The threat model's strongest claim is unverified on Windows, and now says so.**
  `worker-bench --mode engine` is the check behind "there is no engine to disable" and "XFA is not
  built in". It spawns nothing — it reads the library file — yet sat inside a `#[cfg(unix)]`
  module, so it had never run on Windows and the claim was untested there rather than merely
  unmeasured. Moved to file scope; on Windows it reports **`[NOT VERIFIED]`**, because the shipped
  `pdfium.dll` carries no local C++ symbols (`CPDF_Document` absent), so `v8::` and `CXFA_` being
  absent from it means nothing. That is the harness's second control working as designed.
  `docs/THREAT-MODEL.md` now scopes both claims to macOS and states that on Windows they rest on
  the asserted asset name and pinned digest — a claim about which file was fetched, not about
  what is in it.

  It also reads the **PE export table**, the one dimension stripping cannot hide, and prints it
  *before* the stripped-binary exit rather than after — the run that most needs it was showing
  nothing. **460 exports, four XFA-named**: `FPDF_LoadXFA` and `FPDF_GetXFAPacket{Count,Name,
  Content}`. Surface, not a contradiction — the three `GetXFAPacket*` calls read `/XFA` streams
  out of an AcroForm dict and need no XFA engine. Whether `FPDF_LoadXFA` is a stub is open, and
  unlike JavaScript it is behaviourally decidable: an `/XFA` fixture makes
  `FPDF_GetXFAPacketCount > 0` a positive control. The old text said the property "cannot be
  tested behaviourally", which is true of JS and over-generalised to XFA.

  Both counts cross-checked against an independent Python PE parse before being written down, and
  every branch exercised: non-PDFium `[FAIL]`s, a non-PE file that passes both controls says "not
  a PE image" rather than printing a zero, a missing `--lib` exits 2, other modes still refuse.
  The bump checklist in `BUILD.md` had the macOS-only `vendor/pdfium/lib` hardcoded; it now names
  both platforms.

- **The last two macOS-only harnesses run on Windows, and one needed nothing.**
  `session_check.py` passed all four phases on the first attempt, both controls included — it
  takes a binary rather than a bundle and `webview_guard` already returns early off darwin, so
  there was nothing to port. `open_check.py` needed a real port and now runs **four of its six
  phases** there (`argv`, `beats`, `control`, and all four launches of `race`). The two that
  cannot print `[SKIP]` with the reason, so the phase-name list is identical on both platforms.

  Those two skips record a **measured platform divergence** that was previously unstated in
  either direction: `RunEvent::Opened` is macOS-only and no single-instance plugin is linked, so
  on Windows **a second launch is a second process** — two `tpdf.exe`, two windows, two worker
  pools, where macOS produces one app that swaps documents. Whether that is the behaviour to want
  is a product decision; the *emit* branch `running` exists to exercise is simply unreachable
  there. `HANDS_OVER_TO_RUNNING` is the one place that distinction lives, and each branching
  phase name is a constant rather than a literal at both call sites.

  That makes **four** documented-blocker lists found wrong this week, always by over-reporting.
  The trap now carries the tally: of six benchmarks and harnesses listed as macOS-only, two were
  genuinely gated, one was trapped behind a `cfg` it never needed, one had only a hardcoded path,
  one needed nothing at all, and one was two-thirds portable.

- **A harness that prints as it goes wrote nothing until it exited.** `BUILD.md` claims these
  scripts stream their results so a partial run names where it stopped. True in a terminal, false
  under a redirect — Python block-buffers stdout off a tty, so an `open_check.py` run held **zero
  bytes** for twelve minutes, indistinguishable from one that died at import. `scripts/live_output.py`
  makes all three line-buffered explicitly, called rather than left as an import side effect.
  A/B'd at the same four-second mark: **0 bytes against 38**. The hazard was already written down
  as a caution in the cross-repo memory and had been read in the same session — which is the
  argument for making it a line of code instead.

  It paid for itself the same hour. With streaming, an `open_check.py` run finished in **45 s**;
  the attempt immediately before it, without, sat at zero bytes for **17 minutes** while the app
  it launched held **0.00 CPU** — hung at the first phase. Both harnesses need a clean process
  table on Windows: a leftover `tpdf.exe` hangs the next run, reproduced twice and cleared both
  times by killing the strays. `webview_guard` returns early off darwin, so nothing guards
  occlusion there, and the tell is the CPU figure rather than the clock.

  `worker_pids` matches a child on its **image name** there rather than on argv, because
  Toolhelp reports a parent pid and an image but no command line. Weaker, and sufficient for a
  stated reason rather than an assumed one: the `caffeinate` shape that forced the argv match is
  a macOS wrapper with no Windows counterpart, and the `--spare-lifetime` child is never started
  because pre-spawning is unimplemented. That check now skips with that reason instead of
  failing.

  `tpdf_lib::PDFIUM_SUBDIR` and `PDFIUM_LOADABLE` are public, because the "`lib/` exists on
  Windows and holds the wrong thing" trap had by then cost two binaries on two separate days.
  Four spike binaries still hardcode `lib`; the next one ported takes the constant.

- **Windows stops failing open.** `Backend::default_here()` selects workers on both platforms
  that have a boundary, which is now macOS and Windows rather than macOS alone. One word of
  code; the rest of the work is the evidence, because the `[WARN]` this replaces was our own
  bookkeeping and removing the line that prints it would have looked identical to fixing it.

  `scripts/win_modules.py` reads the app process's loaded module list from **outside** it,
  through Toolhelp, and `viewer_check.py` now launches the app rather than blocking on it so it
  can sample throughout the run and take the union — the parser is mapped only while a
  document is open, so one look could miss it either way. The module count is printed beside
  the verdict: an enumeration that read *nothing* reports "not mapped" exactly as containment
  does, so a peak of zero is a broken observation and never a pass.

  Run **before** the change it reported the parser mapped, 47 modules at peak. That control is
  why the pass afterwards means anything. After: `outline-simple`, `outline-hostile`,
  `rotated-90` and `vector-heavy` all green with unchanged ran/skipped splits (81/5, 81/5,
  75/11, 52/34), no `[WARN]`, and 44--45 modules at peak with no `pdfium` among them.

  Both `render.rs` tests went red on the one-word change, which is what they are for. One named
  macOS as the only platform with a boundary and now states the platform list independently of
  the code — deliberate duplication, since sharing a predicate would make it agree with
  whatever the code said. The other stopped naming a platform at all: the uncontained mark is on
  the timeline exactly when the default is the uncontained backend. Mutating the mark to be
  recorded unconditionally fails it; mutating it to never be recorded does **not**, on either
  platform that now has a boundary, because the branch no longer executes — measured, and
  written down rather than left to be rediscovered.

- **The viewer runs on Windows**, and `viewer_check.py` passes there unmodified. Four corpora,
  each reporting the **86 check names** that are the invariant, with ran/skipped splits inside
  the macOS ranges: `outline-simple` 81/5, `outline-hostile` 81/5, `rotated-90` 75/11,
  `vector-heavy` 52/34, no failures. The harness needed no porting — `webview_guard` already
  returns early off darwin, and WebView2 wants no bundle identity, so a plain `tpdf.exe` runs
  where macOS needs an `.app`. Windows is still **not supported**: it has no containment, the
  backend falls back to in-process, and it fails open rather than refusing.

- **The uncontained backend announces itself.** Off macOS `Backend::default_here()` falls
  back to in-process, and until now nothing recorded that a document had been parsed in the
  app process — the refusal in `Worker::spawn` guards `TPDF_BACKEND=worker`, a path the
  default never takes. It now records `render::UNSANDBOXED_MARK` on the startup timeline and
  prints a `[WARN]`, once per process. Visibility, not containment, and deliberately not a
  refusal: refusing would make Windows useless rather than uncontained, which is a product
  decision rather than a defect to fix in passing. It matters more now that the viewer
  actually works there.

  The check asserts both halves from one run — marked where there is no sandbox, *not*
  marked where there is — because either alone passes with the code wrong. Two mutations:
  removing the mark turns it red; recording it unconditionally **survives on Windows**, and
  that is stated rather than hidden, since the assertion that would catch it is in the macOS
  branch and no run on this machine reaches it.

- **`sandbox_win`: the containment the probe measured, as a module.** A job object (memory
  cap, one process, kill-on-close, die-on-unhandled-exception) and a low integrity level,
  applied to a child that is created **suspended** so the job exists before the child runs an
  instruction — assigning a job to a running process is a race the process can win, and a
  limit that is usually applied in time is not a limit.

  It fixes the shortcut `bin/win_sandbox_probe.rs` documented in itself: inheritance is
  narrowed by `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` to an explicit set rather than handing the
  child every inheritable handle the parent holds. Marking handles inheritable and naming
  them in the list are two halves of one decision, so `spawn_contained` does both and neither
  can be forgotten separately.

  Two checks were written asserting the opposite of what Windows does, and both were
  corrected by running the call rather than by reasoning: an empty handle list is refused
  (`ERROR_BAD_LENGTH`), so "inherit nothing" is modelled as `Option<AttributeList>` and
  reaches `CreateProcess` as `bInheritHandles: FALSE`; and a zero memory cap is refused by
  the kernel (`ERROR_INVALID_PARAMETER`), not silently accepted. `Job::assign` and
  `make_inheritable` are `unsafe`, because a safe function over a raw `HANDLE` hides a real
  liveness obligation — a recycled handle value applies the operation to someone else's
  object rather than failing cleanly.

  `WORKER_MEMORY_CAP` is a **real** kernel bound, which is the one place the Windows story is
  stronger than the macOS one: `docs/THREAT-MODEL.md` §T3 records that macOS refuses every
  relevant rlimit and the substitute poll can bound a leak but never a burst. Nothing calls
  this module yet.

- **The worker's child half compiles on Windows**, and a contained child can check that it
  *is* contained. The module was `#[cfg(unix)]` and `lib.rs` refused `--render-worker`
  anywhere else; both are gone. Exactly three functions knew the platform and each is now one
  function with two bodies rather than the module being absent: `adopt_tile` and
  `adopt_document`, because macOS inherits a mapping on a number agreed before `exec` while
  Windows inherits a handle whose *value* has to be told to the child in argv; and
  `establish_boundary`.

  That last one is the asymmetry worth stating. macOS **applies** `sandbox_init` and fails
  loudly if it cannot. Windows has nothing left to apply — the token is chosen at
  `CreateProcess` and is in force from the first instruction — so it **verifies** instead:
  `integrity_level` reads the process's own mandatory label, `in_any_job` answers
  `IsProcessInJob`. Neither is sufficient alone, and the second is not sufficient even with
  the first, because a debugger or a terminal host puts a process in a job for reasons of its
  own; a `false` disproves containment and a `true` does not prove it.

  A handle may travel in argv where a path may not: the value means nothing in another
  process and inheritance is what makes it live, so it grants nothing, whereas a path would
  be authority a low-integrity child could act on — low integrity governs writes, not reads.
  Parsed as `usize`, tested with a value above `u32::MAX`, because narrowing would not fail,
  it would produce a *different* valid-looking handle.

  Deleting the `cfg(not(unix))` refusal is the part that needed proving rather than the port.
  It was never load-bearing; `establish_boundary` is, and now has a test that an uncontained
  process is refused. That test does not run on macOS, deliberately: there the call would
  *succeed*, leaving every later test in the process inside a sandbox with no filesystem and
  failing for reasons unrelated to what they assert.

  The containment policy is a pure function of the two facts, and that split is a finding
  rather than tidiness. Written as one function it could not be tested — a test runner fails
  the integrity clause and returns, so the job clause was unreachable and deleting it outright
  passed every test. Two further mutations were **identities** and read exactly like missing
  coverage: a mandatory-label SID has one sub-authority, so indexing its first instead of its
  last changes nothing; and `!=` versus `>` on the level differ only for a level *stricter*
  than low, which is why a test now asserts untrusted integrity counts as contained.

- **A contained child gets pipes, and one was heard.** `spawn_contained` takes an optional
  `Stdio` and sets `STARTF_USESTDHANDLES`. `STARTUPINFO` cannot say "this stream, leave the
  others alone" — the flag makes the child take all three — so a stream left null is a child
  with no stderr rather than a child with the parent's, and `Stdio` has no per-stream
  `Option`. stderr is shared rather than piped for the reason `worker_child.rs` gives:
  nothing is reading a third pipe at the moment a worker dies.

  The stdio handles are folded into the inherit list by `spawn_contained`, not by the caller;
  with a handle list present, a standard handle the child is told to use and that is not in
  the list is simply not inherited. `pipe()` marks **neither** end inheritable, because
  `CreatePipe`'s security attributes would mark both and the end the parent keeps must never
  reach the child — a worker holding the read end of its own reply pipe can watch every
  answer it gives.

  The test is the result rather than the code: `cmd.exe` at low integrity inside a job runs
  and a known string comes back. One test rather than four, because the four failure modes
  are indistinguishable from outside — wrong flag, handle missing from the list, handle not
  inheritable, parent's copy of the write end left open — and the last is a hang, not an
  error.

- **A parent can watch a contained child**: `try_wait`, `kill`, `wait_timeout`, `epitaph`,
  matching what `std::process::Child` offers on the other platform. Two findings, both in
  `docs/TRAPS.md`.

  `GetExitCodeProcess` reports `STILL_ACTIVE` for a live process, and `STILL_ACTIVE` **is
  259** — an exit code any process may legitimately choose. Telling the two apart by value is
  wrong for exactly that one input, and a worker that really exited 259 would read as running
  forever while the pool waited on something already gone. Liveness comes from
  `WaitForSingleObject` with a zero timeout instead, and the code is read only once that has
  answered.

  The lifecycle test could not fail, and how that surfaced is the more useful half. Mutating
  `kill` into a no-op did not turn it red — it made the run take **177 seconds** against a
  180-second harness timeout, and the harness printed `test result: ok` and `[HUNG]` in the
  same output without noticing those contradict. The assertion was "kill, then wait for the
  exit code", and an unbounded wait has two outcomes: pass, or block forever. A blocked test
  is not a failing test. With `wait_timeout` the same mutation fails in 10.02 seconds and
  names the test.

  Still nothing spawns a Windows worker: `Worker` holds a `std::process::Child`, and these
  are the pieces its Windows half will be built from.

- **`Shm` is real on Windows.** Every off-unix constructor previously returned "render
  workers are implemented on macOS only" — which reads like a containment decision and was
  the absence of an implementation wearing the language of a policy. It is now a nameless
  section object: `CreateFileMappingW` with a null `lpName`, so it is reachable only through
  a handle, which is the same property the unlinked temp file buys on the POSIX side. A
  section holds its own reference to what backs it, so `map_file` closes the file handle and
  a child needs only the section — there is no Windows analogue of passing a descriptor
  alongside.

  `raw_fd` is the one method not carried over: a `HANDLE` is pointer-sized and an `i32` is
  not, so returning one would truncate on 64-bit into a value that still looks like a
  plausible descriptor. `raw_handle` and `from_handle` replace it.

  Four mutations. Swapping the halves of the 32-bit length split turns three checks red;
  making the document mapping `PAGE_READWRITE` turns two red with `ERROR_ACCESS_DENIED`,
  because Windows refuses a writable section over a read-only file handle exactly as `mmap`
  refuses `PROT_WRITE` — which is what makes an otherwise unprovable property provable
  without a faulting write. Stripping `FILE_MAP_WRITE` is caught too, but as a
  `0xC0000005` process death with **no** `test result:` lines at all, which is why the run
  was checked for positive evidence rather than grepped for `FAILED`. The fourth survives:
  reversing the drop order changes nothing, and the comment claiming it leaked was simply
  wrong. The order is kept and the comment now says no test pins it.

  `Worker::spawn` still refuses off macOS, which is the refusal that was always about the
  sandbox rather than about missing code. Its check needed a real fixture to keep meaning
  that: it passed `"nonexistent.pdf"`, which was fine while every constructor refused
  identically and would have gone red at "could not open" the moment `map_file` worked.

- **What Windows containment can be, measured** (`bin/win-sandbox-probe`). macOS gets its
  boundary from `sandbox_init`; Windows has no counterpart, so containment there is assembled
  from a job object, an integrity level and a restricted token, and which combination still
  lets PDFium render is not documented anywhere. Six rungs, each rendering the same tile in a
  re-exec'd child and compared **pixel for pixel** against an in-process render — pixels
  because the macOS work already caught a sandboxed PDFium returning `ok` while silently
  substituting a typeface, and the default fixture is `text-base14.pdf` because base-14 faces
  are not embedded and must be found on the system.

  **A job object plus low integrity is the answer**: byte-identical output, and the child
  loses the authority to write `%USERPROFILE%` or `OpenProcess` the parent. It does not lose
  *reads* — an integrity level governs writes — which is why the child is handed its
  document and its output as inherited handles and never a path, the Windows analogue of the
  macOS `dup2`. A restricting SID is the stronger rung and dies in the loader at
  `STATUS_DLL_NOT_FOUND` before `main`, needing Chromium's initial-token / lockdown-token
  handover to reach.

  Two rungs are marked diagnostic and excluded from the verdict, because with `restricted`
  failing either ingredient was a plausible cause and one row cannot attribute it; the
  restricting SID turned out to be the whole cause. Excluding them was not cosmetic — the
  verdict took the last row that worked, which was the one that denies nothing.

  Both mutations went red at the assertion aimed at: disabling handle inheritance broke the
  control and the probe said so in those words, and flipping one byte of the child's output
  turned `identical` to `NO` and reported a one-byte difference. **Nothing uses this yet** —
  `RenderService` still selects in-process off macOS, so Windows fails open exactly as before.
  `windows-sys` is MIT/Apache and was already in the tree transitively, so the dependency adds
  no crate; checked with `cargo metadata` rather than assumed.

- **A `bins` gate** (`cargo build --locked --bins`), because none of the other gates links a
  binary. `scripts/gates.py` reported 7/7 while `npm run tauri build` failed on the same tree:
  clippy stops at metadata, and `cargo test` links each `[[bin]]` with `main` replaced by the
  harness's own, so `backend_probe.rs`'s two unguarded dyld symbols were dead code the linker
  dropped. Proved to fail before being trusted — red in 5.7 s against the un-gated file, in
  the debug profile, checked separately from the release observation because the finding is
  precisely that linking depends on how the target was built.

- **Five checks on the tile origin** (`src/lib/tiles.test.ts`), asserting both platform
  spellings. Four mutations, each matching its prediction: hardcoding the macOS scheme in the
  URL turns one red, in the origin three, dropping the memo one, and encoding the whole path
  two. The mutation harness's own cross-check fired on its first run — it parsed twice as
  many failures as vitest's summary, because `FAIL ` matches the file-level block as well as
  each test — and reported a broken run rather than either number.

- **A print job is now checked against documents `lopdf` did not write.** Every other test
  of `print::build` feeds it a fixture the same serialiser produced, so the module was a
  writer tested against its own reader with only the read-back independent — and printing
  is the one subsystem here whose output leaves the process. The new check builds a subset
  with a quarter turn from five generated corpora, takes both the page list and the expected
  rotations from PDFKit rather than from `lopdf`, and skips loudly per fixture, naming for
  each whether its rotations discriminate *which* pages survived or only the count.
  `rotated.pdf` is the one that does, carrying four rotations on four identical pages.

  Shown to fail by three mutations: a composed rotation that ignores what the page carries
  (`[90, 90]` where `[90, 0]` is right), a selection that keeps the first N pages instead of
  the ones asked for (`[90, 180]`), and a `/Count` left contradicting its `/Kids` — which
  every `lopdf`-side check passes while PDFKit reports four pages for a two-page job, the
  two real ones and two it manufactures to satisfy the count.

- **`scripts/open_check.py` drives two overlapping opens** (`race`), the case `openPath`'s
  queue exists for, issued from inside the app because Launch Services hands over one
  document at a time. Four cold launches, since repeating the round *within* a launch was
  measured and is worse — only the first round is cold, and the rest run against warmed
  workers and land in the same order every time.

- **A per-request deadline on worker calls** (`TPDF_CALL_MS`, default 30 000 ms; zero means
  zero, unreadable values fall back). A request that does not answer within the deadline now
  kills its worker and returns an error — previously it held one of the pool's service
  threads forever, a handful of such requests wedged rendering for every open document, and
  `close` hung on its drain. The kill is announced (`[render] worker <pid>: no reply in
  <n> s; killing it`) and is not retried: a crash retry costs milliseconds, a deadline retry
  costs another deadline of a service thread. `docs/THREAT-MODEL.md` T3 is corrected to
  match what ships — the deadline is wired, `RLIMIT_CPU` is measured and deliberately not
  set, and the footprint poll is measured and *not* wired, which the section previously
  stated as an operating mitigation.

- **A text layer** (`src-tauri/src/text.rs`), which selection, search and the accessibility
  tree will all read — one extraction rather than three that disagree. It carries one
  Unicode scalar per PDFium character index and no string: `FPDFText_GetText` extracts UCS-2
  and drops characters it cannot represent, so its string and the indices the boxes are keyed
  by diverge on exactly the documents nobody tests with.

  Extraction costs **1.42 ms** on a 2,725-character page with the page already loaded, and
  **43.2 ms** on the A0 sheet where almost all of it is `FPDF_LoadPage`. That sheet has zero
  extractable characters, which search will have to say out loud rather than return nothing.
- **Text selection and copy.** Drag to select, across pages; Cmd-A for the page, Escape to
  clear, Cmd-C to copy. Highlights are drawn on an overlay canvas above the tiles, so the
  class that owns the tile cache does not also have to know what a selection is. A copy waits
  for any page whose text has not arrived — a fast drag can reach the clipboard before the
  extraction does, and silently copying the loaded part is a bug found in someone else's
  document.

  **Double-click selects a word and triple-click the line it is on**, and a drag begun with
  either extends by whole units instead of dropping back to characters — which is what makes
  dragging out a sentence land on word boundaries the way it does everywhere else. A fourth
  click has no larger unit to reach for, so it wraps back to a caret rather than repeating the
  line.

  Word edges are runs of letters, digits and combining marks: correct wherever words are
  separated by something, and wrong for Chinese, Japanese and Thai, where a double-click takes
  a whole clause. `Intl.Segmenter` would know better and is deliberately not used — it
  segments a *string*, and this layer works in code-point indices precisely because
  `FPDFText_GetText` drops characters and desynchronises the two spaces.

  The click counter is keyed on where the *document* was clicked rather than the screen, so a
  scroll, zoom, rotation or page jump between two clicks ends the run by construction instead
  of by a `reset()` call at each of those sites. Units are found from the character under the
  pointer rather than the caret beside it: the caret after a word's last glyph names the
  following space, and a word selection built on that selects the gap.
- **Recent documents in the command palette.** ⌘K, then type part of a name. The list itself
  is not new — `session.rs` has kept every document read, most recent first, since session
  restore needed it — but reaching the second entry has never been possible, so a reader
  who wanted yesterday's *other* document went through the file dialog for a file tpdf
  already knew about.

  They are commands rather than a menu, because §8 says every command is reachable in two
  keystrokes through the palette. The registry gained `replace(prefix, commands)` to swap the
  group when it changes, which also drops the replaced ids from the recently-run list — inert
  today and wrong the moment an id is reused for a different document, which is what these
  ids do.

  Labels show the basename and lengthen **only where two collide**, one directory at a time.
  `report.pdf` in three client folders is the normal case, and three identical rows are worse
  than no list; a full path is unique and unreadable at a glance.

- **A search-results sidebar tab.** Every hit in the document, one row each: the page number
  and the words around the match, with the match emboldened. Picking a row moves the document
  to it. `12 of 5712` in the find bar says how much there is and nothing about what is in it.

  The snippets come from the backend, and that is not an optimisation: the words around a hit
  are on the *page*, and the frontend does not have the page — Rust extracts the text,
  matches, and drops it again. Building them here would mean re-fetching every page a hit is
  on. A `Match` now carries `before`, `hit` and `after`, three strings rather than a string
  and two offsets, because an offset into a snippet would be a third index space beside the
  page's code points and JavaScript's UTF-16.

  Rows are appended rather than rebuilt — a 775-page scan reports 775 times — and capped
  at 2,000 with the cap *stated*, while the match count stays exact. Both mutation harnesses
  now refuse a mutation whose expected test does not exist: one of these named a functional
  check that vitest cannot run, and the pass reported SURVIVED, which reads as a gap in the
  suite rather than a mistake in the harness.

- **A bound on the front-end text cache.** Least-recently-used, 400,000 characters — about
  16 MB — with a floor of eight pages kept whatever they cost. It was unbounded, and search
  is what made that matter: a whole-document scan never touches it, but *stepping through* the
  results loads every page a hit lands on, so 5,712 matches over 775 pages is 775 pages of
  characters retained by somebody holding down ⌘G. `peek` counts as a use, so the pages on
  screen are always the youngest and are the last that could be dropped.

  Two of the eight tests written for it could not fail, and both are recorded. One covered a
  correction in `remember` that is unreachable — `load` returns from the cache before it
  issues a request — so the code went with the test. The other asserted that an evicted page
  reads as null, which passes whether or not the *rotated* copy of it was dropped too, because
  nothing reaches that map for a page `pages` has lost. A leak no behaviour can see needs an
  accounting observable, not a cleverer assertion.

- **Matching case and whole words, in find.** ⌥⌘C and ⌥⌘W, two toggles beside the find field,
  or the palette. Both default to off, so a reader who never touches them gets the search that
  was there before. A toggle rescans the current query rather than filtering what it found:
  deciding whether a hit is a whole word needs the characters *next to* it, and having those
  on the front end means shipping a 775-page document's text to answer a question about a
  dozen hits.

  Matching case turns off half the fold and nothing else — whitespace still collapses and
  soft hyphens still disappear, because neither is about case. Whole word is `\b` over the
  folded sequence, so a soft hyphen does not break a word and a line break does. Its word
  class is letters, digits and underscore and deliberately **not** combining marks, which the
  front end's own word selection does count; the consequence is that a whole-word search for
  `cafe` still matches a decomposed `café`, which is what the unrestricted search does anyway.

  `scripts/mutate_rust.py` is new: the backend had no mutation harness, and `search.rs` is its
  densest logic. 16 mutations, each caught by the test named for it. Writing it exposed two
  defects elsewhere — `keys.ts` rendered Shift before Option while its own comment said the
  reverse, unreachable because no binding held both; and the new harness reproduced, through
  `shutil.copy2`, the mtime-restore defect already recorded here as a `mv` problem. It was
  never a `mv` problem, and cargo served the last mutation to every run afterwards.

- **Go to page, and commands that take a value.** ⌥⌘G, or "Go to page…" in the palette, turns
  the palette's input into a value field with a placeholder, live validation and a preview of
  what Enter will do. A 775-page document previously had no way to reach page 400 at all:
  Home, End, and one page at a time.

  The mechanism is general. A command declares a `CommandArgument` — `placeholder`,
  `problem`, `preview`, `run` — and the palette does the typing; `Command` became a union so
  one can no longer be declared with neither `run` nor `argument`, a shape that would
  type-check, list in the palette and do nothing when chosen. Escape steps back to the command
  list rather than closing, so a mistyped number does not cost the palette as well.

  A page past the end is **refused, not clamped**: someone typing 900 into a 775-page document
  has made a mistake, and silently landing on the last page hides it. The registry re-checks
  the value the palette gives it, which is what makes it safe to call from a keybinding.

  Adding ⌥⌘G required fixing `matches`, which **never looked at `altKey`**: every binding
  matched with Option held as well as without, so ⌥⌘F opened find and ⌥⌘G ran find-next. The
  same both-directions bug the Shift check exists to prevent, one modifier over.

- **Find in document.** Cmd-F, search-as-you-type, Enter and Cmd-G to step through hits,
  Shift for backwards, Escape to drop it. Every hit on a visible page is highlighted and the
  current one differently. The scan starts at the page being read and wraps, so a reader on
  page 700 is shown the next hit rather than the first one in the document.

  Matching is in Rust over the **same character codes selection reads**, not through
  `FPDFText_FindStart` — PDFium's search would have been shorter and answers in positions
  into its own extracted string, which is a second index space beside the one the text layer
  exists to be the only one of. A hit is therefore a range of the indices the boxes are keyed
  by, and highlighting one is the selection code with a different colour.

  Case is ignored, runs of whitespace collapse so a phrase spanning a line break still
  matches, and soft hyphens are dropped. Ligatures, accents and hyphen-broken words are
  deliberately **not** normalised: each would make the highlight cover characters the query
  did not contain.

  A whole-document scan of the 775-page corpus for a word that is not in it — the worst
  case — takes **843 ms**, about 1.1 ms per page, essentially all of it extraction. A
  document with no extractable text says so rather than reporting no matches.
- **A command palette on Cmd-K**, and a command registry under it. `docs/PLAN.md` §8 calls
  the palette "the thesis, not a garnish": the complaint about Acrobat is unreachable
  capability, not missing capability, so a palette only helps if every command is in it —
  which means commands have to be data rather than branches of a key handler. That handler
  had reached fifteen branches. Fourteen commands are registered today and the next feature
  registers rather than growing the chain.

  Ranking is subsequence matching scored like a code editor's — word starts, then
  consecutive runs, then position — so `fw` finds "Fit width". It returns the matched
  positions and the palette bolds them, because a highlight that disagreed with the ranking
  would be worse than none. Each row shows its keybinding, so the palette teaches shortcuts
  instead of replacing them. Recents break ties and cannot beat a better match.
- **A screen-reader text layer** (`src/lib/a11y.ts`). `docs/PLAN.md` §8 states accessibility
  as an architectural constraint rather than a later pass, and this lands before thumbnails
  and an outline are built on the same scroller — everything added first is more that would
  have to be rewritten.

  A canvas-rendered, virtualized page list has **no DOM text at all**, so a screen reader
  finds an empty scrolling region. This maintains a parallel, visually hidden DOM of the
  visible pages' text, split into lines from the same character geometry the selection uses.
  Elements are keyed by page and **never recycled**: a page that stays on screen keeps the
  same element, so a reading cursor inside it survives a scroll. The tiles and the selection
  overlay are `aria-hidden`, and the page number is announced through a polite `role=status`.

  Not verified against a screen reader, and not claimed to be: the checks assert that the
  text is present, is the page's own, and survives scrolling. Reading order also comes from
  geometry rather than from a tagged PDF's `/StructTree`, which is strictly worse for a
  document that has one.
- **The document outline, and a sidebar** (`src-tauri/src/outline.rs`, `src/lib/outline.ts`,
  `src/lib/sidebar.ts`). Cmd-`\` shows a real `role=tree` — one tab stop with a roving
  tabindex, arrow keys to move, collapse and expand, and the entry the reader is currently
  inside highlighted as they scroll. Clicking one goes to the destination's *position* on
  the page, not merely to the page.

  This is the first feature whose input is openly hostile, and not by inference: PDFium's
  own documentation for `FPDFBookmark_GetNextSibling` says the caller must handle circular
  references. The walk carries a visited set, a depth limit and an item budget, each
  catching what the others cannot, and reports whatever any of them cut rather than showing
  a truncated table of contents as a complete one. 44 entries of a deliberately malformed
  outline — two cycles, a 200-level chain, a 50,000-character title — walk in **1.6 ms**;
  an ordinary one in **0.17 ms**.

  Building that fixture found a real defect: **`FPDFBookmark_GetDest` follows the bookmark's
  action without checking its type**, so a `/GoToR` meaning "open other.pdf at page 1" comes
  back as an ordinary destination and resolves against the open document. Reading the action
  first removes the fallback's opportunity to fire. `/Launch`, `/URI`, `/GoToR` and
  `/EmbeddedGoTo` entries are shown, marked and explained rather than dropped or silently
  inert.

  17 mutations, all caught — one only after the test it aimed at was rewritten, having
  been unable to fail. Nine viewer checks cover the sidebar itself, three of which went red
  before the fixes they prompted: a roving tabindex that did not follow real focus, an
  arrival highlighting the entry *before* the one clicked, and a fixture whose lines were
  all identical.
- **Page thumbnails in the sidebar** (`src/lib/thumbnails.ts`), as its second tab. The first
  feature that competes with the reader for the renderer: a 150 px thumbnail of the A0 sheet
  costs **1.52 s**, PDFium charges that per render *call*, and the render service is one FIFO
  thread. So the strip keeps at most one request outstanding and **withdraws it whenever the
  viewer has work** — through the same progressive-API cancellation a stale tile uses, which
  returns in 0.25--24 ms. The viewer waits tens of milliseconds for a thumbnail instead of a
  second and a half, and the withdrawn page is asked for again once things settle.

  A hidden strip renders nothing at all. Rows exist only for the visible window plus an
  overscan, so `aria-setsize` and `aria-posinset` are load-bearing rather than decorative.
  Tier 1 is *read* — the placeholder and the thumbnail are the same bitmap, so the page
  being read appears instantly — and deliberately not written, since tier 1 is permanent
  and one entry per page is 98 MB on the 775-page corpus.

  Twelve mutations, all caught by the check each was aimed at — after two of the new
  checks turned out to be wrong in ways only mutation could show.
  One could be **switched off by the defect it was aimed at**: it skipped when every row was
  built, so deleting windowing made it report itself inapplicable rather than fail. The other
  was bounded the wrong way round — "some thumbnail was borrowed" passes *harder* when a
  missing in-flight guard borrows the same page on every scroll, which is what it was doing.
  A new twelve-page fixture, `vector-multi.pdf`, is the only document where a thumbnail is
  slow enough to collide with the viewer at all; elsewhere those checks skip and say so.
- **Front-end unit tests, and a seventh quality gate.** `vitest`, over command ranking and
  line splitting — the first front-end logic with an answer that can be *wrong* rather than
  merely ugly.
  The plan had said `npm run test` would land when there was something for it to check.
  Twenty-two mutations against the new code, all caught; one branch was deleted rather than
  tested, because nothing could make it fail.
- `src-tauri/src/bin/text_probe.rs` — checks the page-space to device-space flip against
  **pixels**, per character, and carries a control that fails the run if the wrong convention
  would also pass. On the four small fixtures: 100% against 4.1--4.8%. On the dense corpus the
  wrong convention scores **69.9%**, so that page cannot tell the conventions apart and the
  probe says so instead of reporting the 100%.
- **A viewer a person can drive** (`src/lib/viewer.ts`). Open a PDF from the file dialog or
  by dropping it on the window, then scroll it with a trackpad, a wheel, the arrow and page
  keys, Home and End, or the scrollbar; zoom by the Cmd-`+`/`-` ladder, a pinch, or Cmd-0
  for fit-width, which then tracks the window. It drives the same `Scroller` the benchmark
  drives, deliberately: the class that knows what a frame costs is not also the class that
  knows where the finger went.

  **The frame loop idles.** It runs only while the scroll is moving or the scroller has work
  that has not reached the screen. A viewer that ran the benchmark's fixed loop would hold a
  core awake for as long as it was open.

  **The status line reports the degraded state** `docs/PLAN.md` §9 recorded as owed — and
  reports the two failures separately, since "no page yet" and "a blurry page" are different
  things. Both numbers are the scroller's own coverage measurement, so a reader is told the
  same number the benchmark reports.
- **A functional check of the viewer** (`src/lib/viewercheck.ts`, `scripts/viewer_check.py`).
  Opens a document in a real webview, dispatches real wheel and key events at the viewer's
  own root, and asserts twenty behaviours. Three of them are controls: idling is asserted in
  both directions, every coverage recovery is preceded by an assertion that the tiles were
  actually discarded first, and a zero-length drag must select nothing.

  Without the second of those, "covers the last page" passed instantly on coverage the first
  screen had already established, while its own detail line read `page 1/775`. Eleven
  deliberate mutations across two passes, one at a time. Nine were caught; one was an
  identity that tested nothing; one found a guard — `Selection.isEmpty` — that no mutation
  could break, now deleted.

  The selection assertion is the second attempt at one. The first checked that the dragged
  text was a **substring** of the page's text, which cannot fail: a selection is a contiguous
  range of character indices, so its string is a substring however wrong the boxes are.
  Inverting the y-flip in `text.rs` passed all twenty checks and returned real words from the
  wrong part of the page. What discriminates is ordering — text dragged near the top of the
  page must come from earlier in the page's text than text dragged further down.

  It does not take focus. The window has to stay visible, because WebKit suspends an occluded
  page, but raising it over whatever someone is doing every time a check runs is its own bug.
  `scroll_bench.py` still focuses on purpose: an unfocused window is throttled, and a
  frame-rate benchmark would be measuring the throttle.
- **Cancellable rendering** (`src-tauri/src/progressive.rs`). PDFium's progressive API,
  driven on raw `FPDF_DOCUMENT` / `FPDF_PAGE` / `FPDF_BITMAP` handles, because
  `pdfium-render` keeps every handle accessor `pub(crate)` and the safe wrapper therefore
  cannot reach it. A render can now be abandoned from another thread in 0.25--24 ms where
  it previously ran to completion over 6.3 s. Uncancelled output is byte-identical to the
  existing path. Not yet wired into the viewer — see `docs/PLAN.md` §Phase 1.
- **Stale tiles are withdrawn from the renderer** (`render.rs`, `protocol.rs`,
  `tiles.ts`, `scroller.ts`). Every tile request carries an id; `tile://localhost/cancel/<id>`
  withdraws it. One that has not started is dropped without rendering, one already running
  is abandoned through the progressive API. The viewer's render service now runs on the raw
  handles throughout, which also removes a full-tile copy — Pdfium renders straight into
  the buffer that is handed on, where the safe path's `as_rgba_bytes()` allocated and copied
  a second 16 MB at 2048².

  Measured against the coverage floor rather than the frame rate, withdrawal being the
  variant: **inert on the text corpus** (100% sharp either way, nothing withdrawn) and on
  the A0 sheet it removes the waste without buying coverage — five finished-then-discarded
  tiles per round become zero, and the visible area stays 6% sharp. The A0 page still fails
  the criterion; that is the worker pool, not the queue.
- **A page-handle cache on `RawDocument`.** `FPDF_LoadPage` re-parses the page on every
  call — PDFium caches nothing — which is 0.18 ms on the text corpus and **44.3 ms on
  the A0 sheet**. Loading per tile request, as `render.rs` still does, costs a six-tile
  screenful 266 ms of re-parsing on the document that is already too slow.
- `src-tauri/src/bin/progressive_probe.rs` — measures the above: pixel identity against
  the safe path, poll frequency and the latency it bounds, and what a cancelled bitmap
  actually contains. Its `identity` mode fails a run in which nothing paused, so a passing
  result cannot be one that never exercised pausing.
- **The first tests a change can break** — 26 of them, over the request-withdrawal state
  machine (`src-tauri/src/queue.rs`, extracted from `render.rs` so the orderings can be
  driven directly instead of provoked) and the `tile://` URL parser. Each was verified by
  mutating the code it covers and confirming the expected test failed; that pass found a
  guard no mutation could break, now deleted, and a test that asserted the wrong half of the
  property it was named for.
- The scroll benchmark drains a variant's outstanding requests before the next one starts,
  and reports the tiles each round withdrew beside the ones it threw away. Without the
  drain the two variants share a render queue: whichever ran first measured better, and
  swapping them swapped the result.
- **Printing** (`⌘P`, macOS). tpdf hands the operating system a **PDF, never pixels** —
  measured: `cupsfilter -d <queue>` against a PDF-native printer returns the input file byte
  for byte, so rasterising first could only throw information away. What is ours is deciding
  *which* PDF: everything unrotated is handed over untouched, a page range deletes pages in
  place so nothing loses an inherited `/Resources`, and the reader's view rotation composes
  onto each page's effective `/Rotate`. PDFKit paginates and runs the panel; the panel's own
  page-range field is why there is no range UI here.

  Every job is re-read with PDFKit — a parser that did not write it — before the panel
  opens. That is not ceremony: a page table left contradicting its own `Kids` array passes
  every `lopdf` check and makes PDFKit report five pages for a two-page document, the extra
  three being blank sheets it manufactures to satisfy the count.

  Page deletion is ours rather than `lopdf::delete_pages`, which runs a quadratic graph walk
  once per deleted page: keeping two pages of a 775-page document costs 620 ms there and
  1.2 ms here, for byte-identical output.

  **Windows is not implemented**, and says so with an error rather than doing nothing.
- **Every document is parsed in a sandboxed worker process** (`src-tauri/src/render.rs`).
  The one Phase 0 constraint that had never reached the running program: the boundary
  existed and was measured, but the viewer still opened documents in the app process.
  `RenderService` now runs on either backend, defaulting to workers on macOS, with
  `TPDF_BACKEND=in-process` selecting the control — and refusing any other value, because a
  typo that silently ran the other implementation would make every comparison between them
  meaningless.

  What says it really moved is not a comment: `backend-probe` reads the **dynamic linker's**
  image table and finds no `libpdfium` mapped in a process that has just opened a 775-page
  document and rendered a tile from it. A startup mark of our own would only report what our
  code believes it did.

  The boundary is transparent on six corpora — tiles byte for byte, and the same page
  geometry, character boxes, search ranges and outlines. It costs **11--16 ms at startup**
  of a ~50 ms application budget: 3.1 ms to spawn and 8.9 ms for the child to bind PDFium,
  sandbox itself and parse. Warm start is 287--295 ms against a 300 ms target, so the margin
  lazy page geometry bought has largely been spent.

  A withdrawal now has two halves that do different jobs — the parent's queue decides what
  the caller sees, the wire withdrawal decides whether the worker keeps burning CPU — and
  the first check for it could not have failed, since `Abandoned` is what the parent
  produces on its own. It now asserts the latency too: 2.2 ms against a 1,125 ms render.

  **Windows still refuses rather than running unsandboxed**, and so defaults to in-process.
- **A worker is started, sandboxed and font-warmed before any document is chosen.** Opening a
  file then costs **0.3--1.1 ms** instead of 8--17 ms, because the process is already past its
  link, its `sandbox_init` and PDFium's system-font walk. The A0 sheet keeps 48 ms of its 56 —
  that is page parse, which no pre-spawn can remove, and it is the row that says the
  measurement is not merely reporting zero.

  The document is handed over **after** the sandbox, as an `SCM_RIGHTS` descriptor: a
  pre-spawned worker has already dropped the authority to open a file, so a path would be
  useless to it even if it were trusted. `bin/fdpass_probe.rs` proves that crossing, with the
  control that the child cannot read `/etc/hosts` at the time.

  One spare, not a pool of them — it is for the *first* worker of a document, which is what a
  reader waits on. A spare that dies falls back to an ordinary spawn rather than failing the
  open.

  A mutation pass afterwards found that **none of the three mechanisms this added was visible
  to any check**: deleting the font warm, skipping the readiness wait and dropping `FD_CLOEXEC`
  each left `backend-probe` green on every corpus. Two were real and are now pinned, and the
  third turned out to be unreachable defence:

  - `bin/prespawn_bench.rs` asserts and exits non-zero instead of printing a table. The
    comparison is between a base-14 fixture and an embedded-font one, because the gap between
    them *is* the system-font walk that warming pays early: 0.35 against 0.80 ms warm, 9.96
    against 0.84 ms with the warm deleted, over a 3.7 ms bound.
  - `backend-probe` gained "a spare does not outlive the service that started it", which runs
    this binary as a short-lived service and asserts the spare died with it. It needs a second
    process because the leak cannot be seen from inside the one that has the socket open.
  - `PreWorker::wait_warm` now *consumes* its receiver and returns a `WarmWorker`, the only
    type `adopt` accepts. The runtime check it replaces could not be made to fail, because a
    spare is only ever published warm — but that was enforced in another module, so the
    ordering moved into the type rather than being deleted. Skipping the wait no longer
    compiles.

- **Tiles of one page render in several worker processes at once.** The worker backend is
  served by a pool of threads over one job queue, and each document has a pool of processes
  they draw from. A screenful of the A0 sheet goes from **3.46 s to 0.83 s, 4.2x**, measured
  through the service itself with interleaved rounds; a cheap page gains 2.7x. Six workers is
  where the curve flattens — neither the core count nor the performance-core count.

  **Growth is lazy**: a document opens with one worker and gains another only under
  contention, so a reader turning one page at a time never pays for a second parse of it.
  A fully grown pool on the A0 sheet is about 290 MB, which is given back again once the
  scrolling stops — see the retirement entry below.

  The in-process backend is deliberately *not* pooled: concurrent PDFium in one process is
  undefined behaviour whatever the handles are.

  Two of five mutations first survived, and both pointed at the design rather than the tests.
  With one thread per worker the pool's own capacity bound was unreachable — the thread
  count was enforcing it — which also meant six tiles of a slow document could occupy every
  thread and starve a second document whose workers were idle. Threads are now `pool + 2`.
- **An idle worker is retired, so a burst of scrolling no longer decides what the session
  keeps.** A worker untouched for 30 seconds is killed, down to one per document. On the A0
  sheet that returns **242.5 MB of a 289.9 MB pool** and charges the screenful after the
  pause **+65 ms on 811 ms**; on the text corpus, 56 MB and +15 ms. Both measured over two
  runs by `pool-bench --mode retire`, pairwise within interleaved rounds.

  **One worker is kept rather than zero.** Nothing breaks at zero — the checkout path
  spawns from an empty pool and the close drain is trivially satisfied by it — but the
  saving is one process against a spawn and a full re-parse charged to the next page turn,
  which is the moment someone is watching. Retiring to one already returns five sixths.

  The reaper thread holds a **weak** handle to the pool. A strong one would keep every worker
  and every document mapping alive after the last handle to the service was dropped, which is
  a larger leak than the one being fixed and is invisible to any check running against a live
  service — so `backend-probe` now drops a service and asks the OS whether its processes
  went with it.

  Eight checks, and six mutations all caught. The one that matters is the *control*: a sample
  taken before the timeout expires, without which "the pool shrank to one" is equally
  satisfied by a reaper that kills everything on every sweep.
- **A document is released when the reader moves to another file.** Until now nothing ever
  removed one, so a session that opened a dozen files held a dozen documents — which the
  process boundary turned from a heap allocation into a dozen sandboxed children at
  7.8--48.2 MB each.

  A released id leaves a **hole** rather than being removed, and is never handed out again.
  The `Vec` index is the id, so removing the entry renumbers every document after it and a
  request naming the closed one is answered in full from a file the caller never asked about
  — demonstrated by mutation, which returned a perfectly good tile of the wrong document.
  Whether a request might still be in flight needs no answer at all: the render thread is
  FIFO, so a close lands behind everything already queued.
- **A worker that dies is replaced, and the request retried once.** Isolation that ends the
  reading session is isolation nobody wants: a crash caused by anything other than the
  request in hand is now invisible to the reader. The replacement is handed the **same
  document mapping**, not the same path, so a file rewritten in between cannot silently
  become what is on screen — and a 337 MB scan is not read twice. A live worker that
  answers with an error is *not* replaced; only one the kernel says has exited.

  The bound on a crash loop is the single retry rather than a restart budget. A page that
  faults deterministically then costs one process per attempt, which is bounded by the
  reader's own requests — a counter on top would be defence nothing could reach, and
  `AGENTS.md` says to delete those rather than keep them.

  `backend-probe` kills the worker out of the OS process table and asserts the same pixels
  come back from a *different* pid. Six mutations, five caught; the survivor is recorded
  with its reason. Two of the findings were about the checks: `SIGSEGV` does not kill a Rust
  process the first time it is sent, and a check nested inside a lookup for the thing under
  test disappears rather than failing when the defect removes it.
- **A parent that does not trust its worker's arithmetic.** A reply states how many bytes of
  the shared mapping it wrote; that claim is checked against the mapping's size and, for raw
  pixels, against `width x height x 4` exactly. Reply lines are bounded at 32 MB, because
  `read_line` on a pipe is otherwise unbounded and a worker made to emit an endless one would
  take the app down with it — perfect isolation, dead application.
- `scripts/fetch_pdfium.py` — installs the pinned PDFium build (`chromium/7881`),
  verifying its SHA256 before extracting and refusing a V8 asset. A clean clone could not
  previously build: `vendor/pdfium/` is gitignored and nothing fetched it.
- `scripts/gates.py` — runs every quality gate and *is* the definition of them, so the
  checklist in `BUILD.md` cannot drift from what actually gates.
- `BUILD.md` and this changelog.

### Changed

- **Document opens are serialised by `src/lib/serial.ts`** rather than by four lines inside
  `App.svelte`. The behaviour is unchanged — one open at a time, in call order, a failure
  never stopping the next — but the invariant now has tests that can fail, which it could
  not while it lived in a component with no harness. The end-to-end check that exercises it
  through the running app is a race, and a race is a smoke test rather than a gate: measured
  with the queue removed, it reports the defect in roughly two runs out of three.

  Writing it turned up unreachable code of its own. The chain was built with both `then`
  arms calling the body, copied from the original; a mutation reducing it to one survived
  the whole suite, because the tail is assigned a promise with both outcomes flattened and
  therefore can never reject. The arm is gone and the line that makes it impossible now says
  so. Three mutations of what remains — no queue, no flattening, a tail that never advances
  — each go red on the test aimed at them.

- **The tile-retry backoff moved into its own module** (`src/lib/backoff.ts`), with unit
  tests for the properties the scroller relies on: a failed request is not reissued before
  its wait, each further failure doubles the wait up to 8 s, an already-due entry reports no
  wake (the busy-loop guard), success forgets the entry. The clock is a parameter, which is
  also the fix for a dropped wake — the frame and the retry scheduler previously read the
  clock at two different moments, and an entry falling due between the two readings got no
  wake and stayed blank until unrelated input. Tile and thumbnail failures also now name
  their reason on the console, once per request rather than once per attempt.

- **`displayedSize` exists once** (exported from `scroller.ts`) instead of three times —
  the odd-turn dimension swap was independently implemented in the scroller, the viewer and
  the page strip, and a rotation fix applied to one would not have reached the other two.

- **The eager startup open is only collected for the path it was started on.** A first open
  naming a different file than `TPDF_STARTUP` now falls through to a normal open instead of
  silently receiving the pre-opened document.

- **The worker pool moved out of `render.rs` into `workers.rs`.** That file held the service,
  both backends, the pool, the spare slot and the reaper at 1,958 lines. Nothing changed in
  the move — verified by asserting every top-level item HEAD defined exists in exactly one of
  the two files, that no test name was lost, and that the moved block diffs clean against
  `HEAD` apart from the accessors that replaced `RenderService` reaching into `SpareSlot`'s
  fields. `render.rs` keeps the service, the `Engine` trait and the in-process control;
  `pool_size` and friends are re-exported on the path the benchmarks already import.


- **Lazy page geometry is the default**, with `TPDF_EAGER_GEOMETRY` to restore the walk.
  Enumerating every page of a 775-page document costs 86 ms on the critical path to buy a
  scrollbar exactness the scroller estimates anyway; it is what takes warm startup from
  374 ms to inside the 300 ms target, and shipping the opposite default meant the Phase 0
  exit criterion was met by a variant nobody ran. Warm start measures **276 ms median,
  267--293**, with the dialog plugin now linked in.
- **The single-canvas `viewport` layout is what the viewer uses**, applying the verdict
  §4 reached and had not yet acted on.
- The app's window is the document, not the spike harness: the manual A/B benchmark button
  and its `src/lib/bench.ts` are gone, superseded by the automated `autobench` path that
  every published transfer measurement was actually taken with.
- `scroll_bench.py` and `viewer_check.py` share their lock-screen and display guards
  (`scripts/webview_guard.py`) rather than carrying two copies of a long message that only
  matters at the moment someone is working out why nothing happened.
- **Corrected the worker-pool scaling claim.** `AGENTS.md` and `docs/PLAN.md` §3 said to
  size the pool from the performance-core count, on the strength of 3.89x across four
  workers. That was one tile from each of many pages of the text corpus; across six tiles
  of one A0 page — what a viewport actually asks for — the same machine gives 2.56x on
  four, 3.22x on six and nothing at eight. `worker-bench` grew a `--grid` work list to be
  able to ask, since its old one walked pages and the A0 fixture has one.
- **The scroll benchmark reports a coverage floor**, the worst single frame of the worst
  round, beside the mean it already reported. "Never below the tier-1 placeholder" is a
  claim about a minimum, and a mean that rounds to 100% is equally consistent with a frame
  that showed nothing — so the criterion could not be tested by the number that was being
  read for it.
- **The single-canvas scroll layout should be the default, not the fallback.** Over ~3,300
  timed frames it dropped no frames where the canvas-per-tile layout dropped three and
  stalled once, at identical coverage, and its per-frame cost is 3--4x lower.
- **Corrected a load-bearing architectural claim.** `AGENTS.md`, `docs/PLAN.md`,
  `docs/THREAT-MODEL.md`, `render.rs`, `Cargo.toml` and `worker_bench.rs` all stated that
  `pdfium-render`'s `thread_safe` feature serializes every PDFium call behind one global
  mutex, and that multiple document handles therefore render sequentially but safely. It
  does not, and they do not. There is no mutex in the crate's native path; the feature
  only makes `Pdfium` `Send + Sync`. Two threads rendering the A0 page **segfault**, while
  four threads on a simple document returned pixel-correct tiles six times out of six at a
  3.85x speedup — then crashed on the next round. `src/bin/thread_probe.rs` is the
  measurement. The conclusion (render in worker processes) is unchanged; its justification
  is now that threads are undefined behaviour rather than merely futile.

- **Rotating the view**, clockwise on Cmd-R and anticlockwise on Cmd-L, both also in the
  palette. Preview's bindings rather than Acrobat's, whose Shift-Cmd-`+`/`−` produce the same
  `key` as the zoom shortcuts on this keyboard. It turns the *view* and never the document:
  rotating pages in the file is a page operation and belongs with the ones that write.

  PDFium's render call takes a rotation and composes it with the page's own `/Rotate`, so the
  renderer's half is one argument threaded from the tile URL down — plus the dimension swap
  it needs, since PDFium fits the page into the rect it is given and passing the upright size
  squeezes a landscape page rather than turning it. Character boxes cannot go the same way,
  being a property of the document, so they are turned in our own code where the cache hands
  them out. The two implementations are tied by a rule asserted over all sixteen
  combinations: turning a device box after `to_device` must equal `to_device` of the summed
  turn — which is how the frontend's turn inherits the verification `text-probe --mode
  align` did against pixels.

  **Both cache tiers go.** A zoom step keeps the tier-1 placeholder because it is only
  stretched; a rotated one is a different picture, and keeping it would leave the page
  sideways under its own sharp tiles. So a rotation on the A0 sheet goes grey for the ~1.5 s
  that placeholder costs to produce again.

  **An outline destination is not placed while the view is rotated.** It carries an offset
  down an upright page; at a quarter turn that axis is the screen's horizontal one, and at a
  half turn it counts upwards while the reader scrolls down. Navigation and the outline
  highlight fall back to page granularity — which is what `/Fit` means, and what
  `outline.rs` already returns for a destination it cannot place.

  Fourteen mutations, all caught by the check aimed at them. Three of the six new checks
  exist because a mutation survived first: "the same lines come back out of a rotated page"
  derived its drag positions from the very boxes it was testing and so passed with the text
  layer never told about the rotation; nothing in the harness looked at a pixel, so dropping
  the rotation from the tile URL passed everything; and the viewer and the scroller each keep
  a rotation, so a scroller laying every page out upright survived a check that only measured
  the zoom.

- **Session restore.** tpdf reopens the document you were reading, on the page you were on,
  at the zoom and rotation you had, with the sidebar as you left it — and opening a document
  you have read before puts you back where you were in it. One place per document, 32 of
  them, kept in `session.json` in the app config directory and written through a temp file
  and a rename so a crash mid-write leaves the previous session rather than a truncated file.

  **A malformed session file is an empty session, never an error**, and a field out of range
  is repaired rather than refused — the opposite of what the tile protocol does with a bad
  parameter, because a file that has sat on disk across upgrades is not a live instruction,
  and rejecting it would discard every other document's place over one bad number. A
  remembered page is clamped to what the document has *now*: a path is not an identity, and
  the file may have been rebuilt shorter since.

  Positions are written at most once a second, and chained through one promise — not for
  throughput, but because `invoke` resolves out of order under load and two writes a second
  apart can otherwise land in the other order, the older place overwriting the newer.

  Checked by `scripts/session_check.py` across **four launches of the real app**, because
  restoring is part of the boot and a harness that replaced the application — which is what
  every other one here does — would be checking a second implementation. Two of the four
  assert nothing about restoring: that the app does *not* open in the remembered state by
  itself, and that nothing opens when nothing is remembered. Without the first, "restored to
  page 7" is satisfied by an app that happens to open there.

- **Dark mode.** Two things wear that name and only one was missing. The chrome already
  followed the system, being built on `Canvas` / `CanvasText`; the scrollbar and the surround
  around the page had escaped that and now follow it too. The surround needs two literals
  rather than a formula, since it has to be darker than the paper in *both* themes.

  The page gets an explicit command instead — **Invert page colours**, ⌘⇧I. Named that and
  not "Dark mode" because the chrome is already dark when the desktop is, so a command called
  dark mode would appear to do nothing for the reader who most expects it to. Inverting a
  document changes what it looks like, and a reader who darkened their desktop has not asked
  for that, so it is never inferred from the system theme.

  It inverts HSL **lightness**, holding hue and saturation, so blue headings stay blue where a
  plain `255 - c` would turn them yellow. That has a closed form — chroma is unchanged by the
  inversion, so every channel moves by the same `255 - max - min` — which needs no float, can
  never clamp, and is an exact involution. Applied in the renderer rather than as a CSS filter,
  because a filter is applied by the compositor and its pixels cannot be read back: a check
  could then only assert that a style was set.

  Photographs come out as negatives with the right hues, as they do in every reader that
  offers this. That is why the mode is off by default and asked for explicitly.

- **File associations.** Double-clicking a PDF, "Open With", dragging one onto the icon, and
  `tpdf file.pdf` from a terminal all open it. Declared as `role: Viewer` rather than Tauri's
  default `Editor`, deliberately: `Editor` tells Launch Services tpdf can edit a PDF, and it
  cannot yet. Rank stays `Default` — not `Owner`, since tpdf does not create PDFs, and not
  `Alternate`, which ranks it below every other viewer.

  A macOS double-click puts nothing in `argv` — it is an Apple Event, and it can arrive
  before the webview exists — so paths are queued until the frontend is listening and
  emitted directly after, with the drain and the flag flip under one lock. The event's name
  is fetched from Rust rather than duplicated as a constant on both sides, because a constant
  that drifts fails by silence: the app keeps working and merely stops noticing documents
  opened while it is already running.

  A handed-over document beats a remembered one, since someone who double-clicked a file is
  asking for that file. Checked by `scripts/open_check.py` across nine launches and 31
  checks, six of them controls — and the checks themselves by eleven mutations, all of
  which behaved as predicted, including one predicted to survive.

### Added

- **A release workflow, firing on a CalVer tag and on nothing else.**
  `.github/workflows/release.yml` gates both platforms by invoking `scripts/gates.py` — not
  by re-listing its commands — then builds, signs, notarizes and publishes a draft release.
  macOS is Apple Silicon only: `fetch_pdfium.py` installs one architecture, and an x86_64
  slice carrying an arm64 engine would fail at bind time on a machine nothing here can test.

  The part with no precedent in the portfolio is signing the bundled `libpdfium.dylib` —
  neither `screenpick` nor `dblitz` ships a native library, and notarization requires every
  Mach-O in the bundle to be Developer ID signed with the hardened runtime. It is signed in
  `vendor/` before the bundler copies it, which holds whether or not Tauri re-signs nested
  resources.

  **Nothing in the macOS half has run yet.** Its verification step fails rather than warns,
  because a skipped notarization exits 0 and yields an app Gatekeeper rejects on any machine
  that has never seen it.

### Changed

- **The installers no longer ship the development spikes.** All 17 probe and benchmark
  harnesses were `[[bin]]` targets of the crate Tauri bundles, so every installer carried
  them — a sandbox prober and a hostile-document harness included. They are `[[example]]`
  targets now, which the bundler does not enumerate: the MSI payload is three files, and the
  MSI went 16.7 → 8.0 MB with the NSIS setup 8.8 → 5.8 MB. On macOS this is also 17 fewer
  binaries for the hardened runtime to sign and notarize.

  Invocations move with them — `--example <name>` rather than `--bin`, and artifacts land in
  `target/release/examples/`. Clear out any probe executables left in `target/release/`;
  nothing rebuilds them and an older documented path still resolves to a frozen copy.

  The `bins` gate takes `--examples` now, and that flag is not decoration: the file that
  motivated the gate is one of the moved ones, so without it the gate would link only the app
  and pass in under a second looking exactly as it did when it covered seventeen targets. An
  undefined symbol called from an example's `main` turns it red with `LNK2019`.

- **`backend-probe`'s Windows figures were a commit behind, and read as a missing check.**
  `BUILD.md` and `AGENTS.md` recorded `37/41 ... 40/41` there against 42 on macOS, and the
  gap was carried as an open question — which check is macOS-only? — with the parent's
  memory poll as the candidate, since `worker-probe` really does skip that one on Windows.
  None is. The 41s were taken at `df1ca61` and `9fb728f` added a check immediately after, so
  the two counts differed by a commit rather than by a platform. Re-measured on Windows:
  **38/42, 38/42, 39/42, 40/42** across `text-base14`, `text-cid`, `outline-hostile` and
  `vector-heavy`, no failures, and the name sets byte-identical across all four when diffed
  rather than counted. `BUILD.md`'s flat *"all 42 names appear"* was right as written and
  stays flat; the proposal to weaken it into a per-platform statement is what the
  mismeasurement would have cost. New trap: *Two counts from two commits are not a platform
  difference*.

- **`latency-bench`, closing the last measurable Windows gap.** `worker-bench --mode latency`
  decomposes what one tile costs — render, encode, the parent reading it, and everything left
  over — and cannot run off unix: it carries its own worker, `dup2` handover, socket pair and
  SBPL bisection. Its own refusal named that decomposition as the single thing a Windows spike
  would measure that nothing else does. This is that spike, and deliberately not a port: it
  drives the **production** worker, so it is portable by construction and macOS can cross-check
  it against an implementation sharing no worker code with it. **Every figure below is Windows,
  and it has never been run on macOS** — that it compiles there is a claim about a compiler,
  not a result.

  There is no `pipe` variant, which is a finding rather than an omission — production sends
  every tile payload through the shared mapping and never inline, so a pipe row would measure a
  route no tile takes. Differencing `raw` against `png` recovers the same quantity from two
  paths that are real.

  Windows, 1024² tile: crossing the boundary costs **0.263--0.283 ms**, a round trip carrying no
  tile **0.039--0.068 ms**, and moving bytes through the mapping **0.0051--0.0058 ms per 100 KB**.
  The boundary cost is a property of the boundary, so the number to read is that it varies by
  0.02 ms across fixtures whose render times differ by three orders of magnitude.

  Its own defects were found by running it rather than by reading it, and each is now a trap. It
  misparsed the outline reply as an array, so a defaulted zero printed *"the document has no
  outline"* for `outline-simple.pdf` while its own control timing four lines above said
  otherwise. It estimated the boundary cost by subtracting two ~2.7 s end-to-end figures, which
  on the A0 sheet reported **-265.822 ms**. It guarded payload differencing on ordering rather
  than materiality, so a page that barely compresses divided noise by a 68 KB gap. And the check
  added to stop the bad estimator returning was itself too weak twice over: requiring only that
  the figure be positive caught the defect just on the runs where the noise happened to fall
  that way, and the replacement compared a spread against a figure derived separately, so a
  mutation moved one and left the other sound. Both now come from one per-round vector.

  Verdicts go through a recorder that pads every label to seven at column 1 — an indented
  `[SKIP]` had been invisible to the repository's own width recipe, which then passed by never
  examining it — and the tag vocabulary is back to the four every other harness emits, a
  `[NOTE]` invented here having been dropped silently by anything grepping the set. The run ends
  with `N/M checks passed` and exits non-zero on a failure. 4/4 mutations caught, restored by
  bytes and verified by digest.

- **Every reference to a spike's path now resolves.** The 2026-07-31 move of 17 harnesses from
  `[[bin]]` to `[[example]]` left 34 `bin/<name>.rs` references across docs and doc comments
  naming a path that no longer exists. Repointed with each target verified to exist; the dated
  entries in this file and the trap describing the move itself keep their original paths, because
  a historical record naming a historical path is correct.

### Fixed

- **The installers shipped no PDF engine.** `tauri.conf.json` declared no `bundle.resources`,
  so nothing ever copied PDFium into a bundle, and the resource-directory fallback in
  `pdfium_library_dir` pointed at a directory the bundler never created. Every installer built
  before this produced an app that opens a window and cannot parse a document on any machine
  without this repository checked out at the same absolute path. `tauri.windows.conf.json` and
  `tauri.macos.conf.json` now carry the library, because the two archives disagree about where
  the loadable one lives.

  It survived because every check ran where the dev tree exists, so the bundled branch was
  never exercised — `viewer_check.py` against the bundle passed either way. Now proved against
  the extracted MSI with the dev library moved aside: **102/102 checks passed on the bundled
  library alone**, against a negative control with no PDFium reachable that fails and names the
  path it looked in. The lookup tries two bundled candidates, because Tauri's WiX template
  ignores a resource map's target directory and puts the DLL beside the executable.

- **The macOS half of that fix did not work, and the check found it** (2026-07-31, verified on
  a Mac). `"...libpdfium.dylib": "pdfium/"` produced neither bundled layout: the macOS bundler
  reads the value as a target *path* and renamed the dylib to the **file**
  `Contents/Resources/pdfium`. Both candidates missed, and a bundle with the dev tree hidden
  reported `0/1 checks passed` with three `could not load Pdfium` lines. `tauri.macos.conf.json`
  now names the file (`"pdfium/libpdfium.dylib"`); with the dev library hidden the same bundle
  reports **102/102 checks passed, 7 not applicable, 109 names**. `tauri.windows.conf.json` is
  unchanged on purpose — WiX ignores the target either way, and that platform cannot be re-run
  from a Mac.

  Every cheap observation agreed with the working case: the build exits 0, the bundle is the
  right size, `find` prints a path containing `pdfium`, and `viewer_check.py` from the repo
  passes. What discriminates is `-type f` against `-type d`. See the trap of that name.

- **`backend-probe` and `worker-probe` mis-aligned their own output on the rows that passed.**
  Both built the verdict as `"[{}] {name} ..."` with `OK` or `FAIL` interpolated, and `[OK]` is
  two characters shorter than `[FAIL]`/`[SKIP]` — so passing rows started two columns to the
  left, in the terminal and in anything parsing them. `BUILD.md`'s documented `cut -c8-47`
  recipe for extracting a check-name set then sliced those rows short, and diffing three
  `backend-probe` corpora reported **"the name sets diverge"** for three runs whose sets were
  identical. The count agreed throughout, which is what made it look like a real regression
  rather than a broken read. Both labels are padded to seven now, matching every other harness,
  so one recipe reads all of them; `prespawn-bench`'s summary line had the same shape and is
  fixed with them. `BUILD.md` says the `8` is a property of the harness and how to check it.

- **The Rust test gate printed a bare `error:` line while passing.** Two Windows checks spawn
  a worker whose child is the libtest harness, which has no `--render-worker` dispatch and
  says so on the stderr every worker inherits by design. That refusal is the checks' control,
  but it landed on the gate transcript as `error: Unrecognized option: 'render-worker'` above
  its own `ok` line, so a clean run of 205 tests was indistinguishable from one that failed
  and reported it badly. A test-only guard now points the process's stderr at the null device
  for the length of the spawn and restores it on drop — the console changes, the child does
  not, and no `cfg(test)` branch enters the code under test. The gate transcript now contains
  no `error:` line at all.

  **The `#[cfg(unix)]` arm compiled and ran on macOS for the first time on 2026-07-31, and the
  claim it was written on turns out to be false there.** The noise does not occur on macOS:
  removing the `install()` call changed no output over 40 runs, while the same harness invoked
  directly prints `error: Unrecognized option: 'render-worker'` and exits 101. Holding the
  `PreWorker` for 400 ms before dropping it makes the line appear exactly once, which names the
  mechanism — `prespawn` returns as soon as `fork`/`exec` is issued, the test drops the child
  at once, and the kill lands while it is still in dyld, before libtest parses argv. Windows
  creates the process suspended and resumes it, and loses that race. The guard is kept rather
  than deleted, because the impossibility lives in another type's drop timing rather than in
  this arm, and the doc comment now says so.

  Proved by removing the guard, which puts the line back. `docs/TRAPS.md` records why that
  mutation has to be run single-threaded: the window is process-wide, so with the module's
  other checks running beside it the deletion printed nothing and read as a guard nothing
  needed.

- **Enter on a page thumbnail or an outline row could go to the wrong place.** Both the strip
  and the outline tree activated `focused` — their own record of which row has focus, kept up
  to date by a `focusin` listener — rather than the row the key actually reached. That record
  is a mirror, and `focusin` is not guaranteed to arrive: a document without system focus moves
  `activeElement` without delivering any focus event. A stale mirror sends the reader to
  whatever it still names, which is page 1, since it starts there. Both now read the row from
  the event itself and keep the mirror only for a key that landed on the container rather than
  on a row.

  Found from a single `viewer_check.py` failure on `vector-multi` that has never recurred, so
  it is an identification by mechanism rather than by catching it twice — `docs/TRAPS.md` has
  what that does and does not establish. Each class has a unit test that was shown to fail
  first and a control on the fallback; `sidebar.ts` had no unit tests before this.

- **A harness phase could time out with no transcript at all, because render workers inherit the
  app's stdout.** `open_check.py`'s handover phase captured the app through a `PIPE` and waited on
  `communicate()`, which returns only at EOF — and the workers are re-execs of the same binary
  holding the same descriptor, so one outliving the app by a moment produced `run timed out` with
  nothing printed before it. That reads as the app hanging on one phase while an adjacent phase
  passes 7/7. It now redirects to a file and waits on the *process*, so there is no EOF to wait
  for, and a timeout keeps whatever the run had already written.

  Two smaller fixes fell out of it. `scripts/stray.py` clears leftover instances of the binary
  under test before the first launch and prints a `[WARN]` naming the pids when it finds any: on
  Windows a stray instance **silently absorbs** every later launch through the single-instance
  plugin, so a run that needed clearing is a run whose earlier phases are suspect. And the
  handover's scratch directory tolerates cleanup errors, because the inherited handle can still
  hold the log file for a moment after every check has passed.

- **`session_check.py` reported a wrong page instead of a wrong fixture.** Its target page is 7
  and `Viewer.goToPage` clamps to the last page, so a document with fewer than eight pages gave
  *"it opens on the remembered page: page 0, wanted 7"* — stably, on a session restore that was
  working perfectly (verified afterwards at 7/7 on twenty pages). There is a named check for the
  precondition now. The first version of it read the count immediately after the viewer appeared
  and reported "0 pages" for every document, because the status it comes from is published a frame
  later; it waits for the value and keeps "never became known" distinct from "too short".

  **The named check did not finish the job, and the rest of it is fixed here.** It fails inside
  the `record` phase, which returns — but the Python driver cannot see that, accumulates with
  `ok &= report(...)` and launched the other three phases anyway. So a short fixture still
  produced eleven failures, ten of them describing a restore that was never attempted, and the
  transcript still *ended* on `it opens on the remembered page: page 0, wanted 7` and `session
  restore is not verified`. The correction was only visible above the noise it was meant to
  correct, and these harnesses are redirected to a file and read from the tail — which is why
  `live_output.py` exists at all.

  The driver now reads that check's verdict out of the transcript, skips the recorded-file
  comparison and the remaining three phases *by name*, and ends with `[FAIL] session restore was
  not tested: <fixture> has too few pages to reach page 7`. On `text-base14.pdf`: eleven failures
  to one, three launches not made, exit code still 1. The good fixture is unchanged — 19 checks,
  same name list, exit 0.

  The check's name is duplicated into `session_check.py` to make that possible, which is a
  coupling rather than an assertion, so its *absence* from the transcript is reported as a failure
  of the script rather than read as "the fixture is fine". Proved by mutation: renaming it turns a
  green run red with *"this script cannot find a check named ... it has been renamed in
  sessioncheck.ts, so the too-short-fixture path below is now dead code"*. Verdicts are matched by
  splitting on the `[FAIL]` label rather than by column, because `Report` pads names to a fixed
  width and a parser that encodes the padding breaks silently the day a name grows past it.

- **The render deadline was not a deadline on Windows, and said it was.** `workers::kill_pid` —
  the only thing that bounds a request that never comes back — was `#[cfg(not(unix))] fn
  kill_pid(_pid: u32) {}`, and its own comment had named the trigger in advance: *"if a worker
  ever starts on Windows this has to become `TerminateProcess`, or the deadline silently stops
  being one."* Workers started there the day before.

  It did not merely fail to enforce. `kill_overdue` counted the pid, set the killed flag, and
  printed *"worker killed for exceeding its deadline"* — so the caller got a deadline error, the
  log recorded a kill, and the process went on holding a hung PDFium render forever: one leaked
  worker per hung document, with a line in the log saying otherwise. The three tests covering the
  mechanism were `#[cfg(unix)]` too, so the platform where the guard had stopped working was also
  the platform where nothing tested it, and the suite was green.

  Now `OpenProcess` + `TerminateProcess(sandbox_win::KILLED_EXIT)`, using a distinct exit code
  because Windows has no signal number to carry "did not choose to exit". The three tests are
  un-gated, with a `ping`-based sleeper — Windows has no `sleep`, and `timeout.exe` exits
  immediately under a redirected stdin, which would have made every assertion pass for the wrong
  reason. Proved by mutation: restoring the no-op turns
  `the_supervisor_kills_the_process_holding_an_overdue_call` red with `ExitStatus(0)` and takes
  the suite from 0.06 s to 5.08 s, the sleeper's own lifetime.

- **No tile was ever painted on Windows, and nothing reported an error.** `tiles.ts` fetched
  `tile://localhost/...`, which WebView2 cannot resolve — it registers no custom URI schemes,
  so Tauri serves them at `http://tile.localhost/...` there. PDFium bound, the document parsed,
  pages laid out, the frame loop ran and every coverage check read `sharp=0.0%`: everything
  that does not need a tile worked. The origin now comes from Tauri's own `convertFileSrc`,
  for the origin *only* — handed a whole path it percent-encodes the separators the server
  splits on. `shell.html` carried a second copy of the URL and now derives it the same way.
  The CSP names `http://tile.localhost` beside `tile:`; it already named `http://ipc.localhost`
  beside `ipc:`, so the convention was known and had been applied to one scheme and not the
  other.

- **`progressive::bind` was public so probes would not copy it, and lived where they could
  not reach it.** The doc comment said as much — *"public so a probe can exercise this
  binding rather than a copy of it"* — while the function sat in `worker_child`, which is
  `#[cfg(unix)]`. So on Windows the one shared binding was the one unreachable, and three
  probes had already written their own. Moved to `progressive`, re-exported from
  `worker_child` so `fdpass_probe.rs` still imports it beside the genuinely macOS-only
  `apply_sandbox`.

- **`viewer_check.py` discarded a passing run's stderr**, so every warning the app prints was
  invisible to exactly the runs that succeed. Adding the uncontained-backend `[WARN]` and
  then seeing a full-marks Windows run show no trace of it is how this surfaced; the first
  reading was that the warning had not fired. `[WARN]` lines are now echoed on a passing run,
  and nothing else is, so the webview's ordinary teardown noise does not come back with them.

- **`backend-probe` did not link off macOS**, which is what broke `npm run tauri build` on
  Windows. It is now a thin entry point over `backend_probe/imp.rs` that refuses off macOS —
  the shape `fdpass_probe.rs` already used, and the honest one: every claim the probe makes is
  about a worker backend that cannot exist there, so it exits 2 with a reason rather than
  printing a table nobody should read.

- **A tile or thumbnail that arrived after its owner was destroyed leaked its bitmap.**
  Three paths, all the same shape: teardown withdraws everything outstanding, but withdrawal
  races the renderer, so anything that had already finished still lands. The scroller pushed
  it onto an arrival queue drained by a frame loop that no longer runs; the page strip kept
  it in a map that had just been emptied, including a *copy* it makes of a bitmap the
  scroller owns. An `ImageBitmap` is GPU-backed and released only by `close()`, so each of
  those is memory held until the process exits, once per tile in the race window.

  The guard is `src/lib/lifetime.ts`, and the reason it is a class rather than the boolean
  the earlier fixes used is that a boolean would not have fixed these: a continuation that
  sees a dead owner and merely returns early leaks exactly as much as one that queues the
  bitmap. `Lifetime.claim(live, dispose)` makes the disposal a required argument, so the
  guard cannot be written without saying what happens to the value it declines. The viewer's
  own `destroyed` flag is now one of these, unchanged in behaviour.

  Nine mutations, each caught by the test aimed at it — except one that survived and was
  the point of running them: the strip's borrow path was unreachable from its fixture, whose
  `placeholderFor` returned null, so the disposal there had no test at all until a fixture
  that actually borrows was written. Every disposal test is paired with a control asserting
  a live arrival is still kept, since an owner that closed everything would pass the first
  set perfectly while drawing nothing.

- **A document closed while a text extraction was outstanding left the old viewer's frame
  loop running.** `destroy()` set no flag and `wake()` restarted the loop unconditionally, so
  a text load landing after destroy — guaranteed, since the loader never rejects —
  resurrected the dead viewer: fresh tile requests for a closed document, re-woken by its own
  backoff every 8 s for the life of the process, and status callbacks overwriting the *new*
  document's header and sidebar. A `destroyed` flag is now set first in `destroy()` and
  checked at the single choke point every continuation reaches.

- **"Select all on page" issued an unbounded stream of extraction calls on a page whose text
  could not be read** — the retry re-entered on every resolution and a failed load caches
  nothing, so each iteration was a fresh IPC invoke, surviving destroy and document close.
  The continuation now re-enters only when text actually arrived.

- **A file that failed to open tore down the reader's current document.** The error path
  cleared the title — which unmounts the document body — even when the failure happened
  before anything about the current document was touched, leaving a live viewer on detached
  DOM and a header describing a document with no body under it. The cleanup now runs only if
  the old document was already released, and the header state is cleared together with the
  title, never separately.

- **Copying a selection spanning a page whose text could not be read put a silently
  incomplete string on the clipboard** — the exact bug the copy path documents itself as
  existing to prevent. Completeness is now re-checked after the loads; a copy that cannot be
  completed reports instead of writing, as does a clipboard that refuses the write.

- **A post-fork descriptor shuffle could close the descriptor it had just installed.** `dup`
  returns the lowest free descriptor, so the scratch copy could land on a target number
  (document on 3, tile on 5, hole at 4), where the second `dup2` overwrote it and the cleanup
  then closed the installed copy — a worker dying on a closed fd, intermittently, as a
  function of the parent's fd-table holes. Scratch descriptors are now identified against the
  same table that drives the installs, so the two cannot drift.

- **The page strip kept fetching after the document closed; Cmd-O could stack file dialogs;
  a pending find-debounce could fire at the newly opened document; a `tile://` request posted
  after the render service stopped left the webview's fetch pending forever.** Four small
  teardown holes, each now closed where the state lives.

- **A tile that failed was re-requested every frame, forever.** `Scroller.request()` runs on
  each frame and issues any wanted tile that is neither resident nor in flight; the failure
  paths deleted the in-flight entry and recorded nothing, so the next frame asked again — and
  the frame loop could not idle out, because the re-issued requests kept `pendingWork` above
  zero. Under the worker backend each attempt costs a `kill`, a fresh `fork`/`exec` and a full
  re-parse, so a page that faults deterministically had the application spawning and killing
  sandboxed processes at display cadence for as long as the document stayed open, with nobody
  touching the machine.

  `docs/THREAT-MODEL.md` §7 stated this was "bounded by the reader's own requests". It was
  not: the reader makes one and the frame loop made the rest, which is a bound written in
  prose and enforced nowhere. Now a per-request exponential backoff (250 ms doubling to 8 s),
  cleared only by a reader's own zoom, rotation or inversion — nothing on the frame path
  clears it. `Viewer` schedules exactly one wake per backoff so a transient failure still
  recovers, and `nextRetryMs` deliberately reports nothing for a request already due, or that
  wake would rebuild the busy loop one level up. `thumbnails.ts` gets the same treatment
  through its own `failed` set, and `RunStats`/`ViewerStatus` now carry a `failed` count, so a
  renderer erroring on everything no longer looks identical to one that is merely slow.

- **Two document opens could interleave, closing a live document and leaving two viewers on
  one element.** `openPath` suspends three times while mutating `openDoc`, `viewer`, `sidebar`
  and `openPathName`, and two of its six callers fire it without awaiting anything — the drop
  handler and the `OPEN_EVENT` listener. Double-clicking a second PDF while a large one was
  still opening had each call read the *other's* freshly-set `openDoc` as its `outgoing` and
  release the document the other was about to build a viewer on, while the second
  `new Viewer` overwrote the first without destroying it: two sets of live `wheel`, `keydown`
  and `pointerdown` listeners on the same element, and two sidebars in the DOM, since
  `Sidebar` appends rather than replacing. Opens are now serialised through a promise chain.
  The body no longer awaits `firstPaint()`, so a queued open waits for the real work and not
  for a one-second grace period that has nothing to do with it.

- **A tile request was bounded by the wire format and not by the mapping it is delivered
  through.** `protocol::parse` accepted any size up to 65535², and the refusal happened in the
  worker *after* `progressive::render_tile` had allocated `width × height × 4` and drawn into
  it — about 17 GB at the maximum, inside the process holding the attacker's document. Now
  refused at parse time. `doc`, `x` and `y` are range-checked there too rather than `as`-cast:
  a negative document number silently became `u32::MAX` and an origin past `i32` wrapped to a
  plausible one, which is the quiet coercion that parser refuses everywhere else.

- **The recursive graph walks in the print path had no depth bound.** `sweep::references` and
  `print::forget_in_object` run on a document we did not write, in the **app process**, and
  recursed until the stack ran out. Both now stop at `sweep::MAX_NESTING` (256) and **refuse**
  rather than truncating: a mark-and-sweep that stops early has an incomplete reachable set,
  so it would delete live objects and hand back a document that still parses and has holes in
  it. `collect` and `drop_pages` propagate that as an error.

- **⌘O was advertised in the palette and reached no handler at all, and ⌘P turned the page as
  well as printing.** The palette's shortcut labels were hand-written strings sitting twenty
  lines from the handlers that implement them, with nothing checking the two agreed — which
  `App.svelte` said out loud and called "a real gap and a small one". Both defects were in
  that gap: no ⌘O branch was ever written, and the viewer's `p` arm tested the key without the
  modifier, so it sat below the ⌘-guarded arms and caught ⌘P on the way past. Bindings are now
  data in `src/lib/keys.ts`; the label is *rendered from* the same modifiers `matches` tests,
  so the two cannot drift, and the table is covered by `keys.test.ts`.

- **`Queue` tracked one in-flight request while the pool ran several.** `inflight` was an
  `Option<(u64, CancelToken)>`, correct when the render service was one FIFO thread and wrong
  once the worker backend served the same queue from `pool + 2`: a second claim evicted the
  first, so withdrawing the older of two concurrent renders matched nothing in either table
  and cancelled nothing. The worker's own copy of the queue still stopped the render, so
  nothing looked broken — a safety net that could not fire. Now a `HashMap`, with `release`
  keyed on the request.

- **Closing a document left its renders in the queue.** `Scroller.destroy()` withdrew only
  tier-2 requests, and only when the `cancel` variant flag was set — a flag that exists so the
  benchmark can measure what withdrawal is worth. A teardown is not a variant: everything
  outstanding is now withdrawn unconditionally, so the outgoing document's tiles stop sitting
  in front of the first page of the file the reader has just opened. The placeholder arrival
  queue is closed with it.

- **`copySelection` issued one extraction per selected page at once.** A selection dragged to
  the end of the 775-page corpus named 775 pages and `Promise.all` put all of them on the FIFO
  queue that also draws the page in front of the reader — the cost `prefetchText` and
  `TextCache` both go out of their way to avoid, re-entering through the copy path. Chunked at
  16, rather than capped: a copy has to be complete.

- **`backend-probe` had a vanishing check of its own**, the second found in a day and by the
  same method. "The page asked for is one a wrong page number would betray" disappeared on
  one-page documents rather than skipping, and the only trace was the name count moving from
  32 to 31 between corpora. All six now report 32.

- **A viewer check vanished instead of skipping, on every one-page document.**
  `searchesFromHere` records two check names, and its two early returns skipped only the
  first — so on a document with one page, `"finds something from the end of the document"`
  did not pass, did not fail, and did not appear at all. It had been that way since the check
  was written, through every green run and every mutation pass.

  Nothing red found it. It surfaced as an inconsistency *between corpora*: 86 check names on
  five of them and 85 on `text-cid`. That invariant — the set of names is fixed, and a count
  that moves is itself a defect — was written down when a check disappeared inside an
  `if let`; this is the first time it has caught one. A static scan for names that are
  recorded but never skipped is not a substitute: it returns 48 candidates, nearly all false,
  because a skip can be reached through a `const` or a call it cannot see. Diffing the name
  sets across corpora costs one `diff` and names the missing check exactly.

- **The test guarding `path_from_url`'s scheme check could not fail.** The behaviour was
  always correct; the test was not. `Url::to_file_path` rejects `https://example.com/a.pdf` on
  its own, because the host is a domain — so deleting our scheme check broke nothing, which
  by the standing rule marks it a guard to delete. It is not: a `localhost` host is treated as
  *no host at all* whatever the scheme, so `https://localhost/a.pdf` resolves to `/a.pdf`. A
  second case covers that direction and goes red alone when the guard is removed.

- **A macOS double-click crashed the app before it could open anything.** `RunEvent::Opened`
  fires *before* Tauri's setup hook, so state registered there is not yet managed and
  `state::<Launch>()` panicked — on precisely the path it existed to serve. No error, no
  output, an empty window, and `EXC_CRASH SIGABRT` in the crash reports. Registered on the
  builder now, before the event loop exists, and read with `try_state` so the same mistake
  would cost one document rather than the launch.

- **Every automated check reported success through its exit code, whatever it printed.**
  `AppHandle::exit(code)` ends Tauri's event loop; `App::run` then returns normally, `run()`
  returns, `main` returns unit, and the process exits **0** regardless. So
  `scripts/viewer_check.py`'s closing `return completed.returncode` could not fail, and had
  not been able to since it was written. The mutation harnesses read `[FAIL]` lines out of
  the transcript rather than `$?`, which is why their results were nonetheless correct — the
  exit code was the one consumer with nothing to cross-check it.

  `spike_exit` now flushes stdout and calls `std::process::exit(code)`. Verified in **both**
  directions: a failing run exits 1 and a passing one exits 0, because a fix tested only
  against failure would be satisfied by exiting 1 unconditionally.

- **Character boxes and outline destinations on a page carrying `/Rotate`.** PDFium reports
  the page size *after* rotation and renders to match, but reports character boxes and
  destination coordinates in the page's own *unrotated* space — so the flip against the
  reported height was correct at `/Rotate 0` and wrong at every other value. Measured with
  `text-probe --mode align` on a new fixture: 100% of character boxes landed on ink at 0 and
  **0.0% at 90, 180 and 270**. Every selection, every search highlight and the whole
  screen-reader reading order was elsewhere on any scanned page, in tidy rectangles.

  The turn is one function with two callers, and the probe now reports what each *wrong*
  rotation scores rather than only what the flip does — on a rotated page those are
  different questions.

  Fixing it exposed a second defect that the first did not imply: characters are grouped into
  lines by vertical overlap, which on a page whose text runs down the screen puts each one on
  its own line, so the screen reader read the page **letter by letter**. Every text assertion
  still passed; what caught it was a comparison against an independent extraction, 877
  characters against 534.

  Reading the rotation needs a loaded page, which took the outline walk from **0.17 ms to
  7.5 ms** on a twelve-page fixture — about 1 ms per distinct page named. The outline is
  therefore now requested after the first screen is painted rather than at open, since the
  render thread is FIFO. Thirteen mutations, all caught.


- **The viewer check printed nothing unless it reached the end.** Every result was buffered
  and emitted in one block, so a run that stopped midway was indistinguishable from one that
  never started — which is exactly what happened when an occluded window suspended the
  page, and is why that took an afternoon to identify rather than a minute. Results now
  print as they are recorded, chained through one promise so the transcript cannot arrive
  out of order.
- **The watchdog says when a page was never executed at all.** Every spike entry point
  begins by asking Rust for its path, which records a `webview alive` mark; a timeout
  without one now prints that the page never ran a line of JavaScript, and why, instead of a
  mark list that has to be interpreted. It fires on a raw `cargo build` binary — which
  runs no webview content at all, WKWebView needing the bundle identity — and stays quiet
  on a bundled one.
- **`TPDF_RAISE=1`** raises the window for a check that has nowhere visible to put one.
  WebKit suspends a page whose window is fully covered, and an unlocked screen is not a
  visible window. Opt-in: raising a window over someone's work on every run is its own bug.
- **The sidebar's roving tabindex now follows focus that arrives from outside it** — a Tab
  into the tree or a programmatic focus previously left every arrow key aimed elsewhere.
- **An outline destination no longer highlights the entry before the one clicked.** The air
  left above a heading on arrival is measured in points rather than CSS pixels, with a
  matching tolerance in the highlight.
- **A zero-length render slice ran to completion instead of pausing immediately.** The
  pause deadline used 0 as its "no deadline" sentinel, and `Instant` on Apple Silicon ticks
  at 41.67 ns — so arming a zero slice right after taking the origin produced a genuinely
  zero elapsed time and hit the sentinel. Intermittent, and invisible to every identity
  check, because a render that never pauses is byte-identical to one that never had to.
- The PDFium install path assumed the macOS archive layout. Windows ships the loadable
  DLL at `bin/pdfium.dll` and only an import library in `lib/`. The fetch script now knows
  both; `pdfium_library_dir()` in `src-tauri/src/lib.rs` still does not, and is recorded
  as a known Windows defect.
