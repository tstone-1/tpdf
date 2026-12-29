# Existing-text editing: what the editor admits

Moved verbatim from `AGENTS.md` on 2026-09-24, where it sat under *Stack* and was loaded
before every task. `AGENTS.md` keeps one index line per topic. Code comments and other
documents that say "`AGENTS.md` records ..." about text editing mean this file.

Existing-text editing admits exact 90/180/270-degree text matrices with positive
orientation after composition; editable runs require diagonal page CTMs. Decoded page content
is bounded to 1 MiB and 16,384 operators. These budgets apply to the saved
stream and its emitted operators. A newline separates adjacent streams. The final
newline used for parsing trailing comments and computing the edit revision stays
out of the saved bytes. Adjacent positioned text fragments are grouped
within a line, without crossing graphics/text state changes. Saving a group
replaces its first show and empties its other shows, preserving every authored
positioning operation. Rectangular clips remain active during preview and saving;
partly clipped text no longer blocks the page, and hit targets respect that clip.
Compound rectangular paths retain their winding/hole semantics. Identity-H fonts
also admit bounded Unicode mappings, with glyph indices, widths and outlines
validated against their embedded TrueType program. Without an explicit layout,
replacements need existing validated glyphs and must fit the original width.
`text-edit-probe --roundtrip <input.pdf> <requests.json> <new-output-directory>`
checks contained preview/save pixel agreement and unchanged adjacent pixels;
request examples are in `src-tauri/src/probes/text_edit_roundtrip.rs`. Keep private inputs,
request files and outputs in ignored directories, never in fixtures or assertions.
A replacement containing a soft hyphen (U+00AD) is refused before font selection.
WinAnsi encodes it as a visible hyphen. The bundled Noto font can extract the
requested character while painting the same pixels as an ordinary hyphen.
The preview uses the placement computed for the complete pending batch. Before saving,
the writer compares the replacement lines across edits on each page, using the line's
cross-axis to measure grazing at every page rotation. Installed-font lookup can proceed
even when the bundled fallback has no glyph for the replacement.

Line movement and both hit/ink envelopes use the transformed text axes. Skew and
mirrored final text are not offered for editing. `textedit/rotation_tests.rs` checks crop/page turns, clipping on
every edge, bounded replacements and preserved positioning.
`tabs_check.py --phase textedit-passport` edits the vertical label on page 16 of
the unchanged passport guide in `testdata/textedit-public-corpus.json`.
Independent readers accept `--passport --page=15` with the usual before/after
filenames (`testdata/make_textedit_embedded.py --check` and
`scripts/text_edit_pdfkit.swift`). Selection reads the edited vertical label and
retains its order through every view turn. `PageText.char_turns` carries PDFium's
per-scalar clockwise directions relative to the unrotated page, omitted when all
are zero. Reading groups directions separately before ordering their lines;
caret placement and selection highlights use those same character directions.
Arbitrary skew retains the existing upright fallback. Mixed untagged directions
are treated as separate regions; author-defined tags still decide block order.
`uv run --with pypdf scripts/text_direction_check.py <text-probe>` verifies all
16 text/page rotation combinations through real extraction (`--mode json`).
`TextEditor` focuses with `preventScroll: true`: ordinary
focus can scroll an overflow-hidden overlay and displace every hit target.

Explicit text layouts support width/height, font size and wrapping within one
editing area. `textedit/layout.rs` restores the original font, spacing, line
matrix and cursor after drawing each replacement. Later text stays where it was
only when the replacement fits in the room its producer left; otherwise the editor moves
it, and a move that would land on text staying where it is gets refused:

- **Along the line.** A replacement that grows past the room before the next run pushes the
  rest of the line along (`textedit/push_tests.rs`), and stops at the next column
  (`BUILD.md`, *Columns on tagged pages, the gutter, and the space before a pushed word*).
  The push stops at an annotation as it does at a drawing, since an annotation is not in the
  content and would stay where it is: a highlight, a note, a link with an appearance. A link
  with no appearance and no QuadPoints over a pushed run moves with it. A page whose
  annotation list cannot be read refuses any push (`textedit/push_tests.rs`).
  The line ends at the page's edge, at a clip, or at the bounds its table states, whichever
  is nearest, and only the page's edge and a column are where it may wrap. A clip that ends
  the line within half a point of the page's edge is the page's edge (`layout::PAGE_CLIP`):
  LibreOffice Writer draws every page under a clip of the sheet's own size less a rounding.
  A clip further in is a box its producer cut the text to, and still refuses with *the
  document clips the space after it*.
- **Down the page.** A wrapped replacement moves every block below it down by the lines it
  added, cutting the next run at a space where only part of it fits (*The blocks below a
  wrapped paragraph move down with it*; *A run after the edit is cut at a space*). A
  paragraph break keeps its blank line unless the page has no other room: then each break
  may give up half a pitch (`layout::BREAK_GIVE`; *Half a paragraph break when the page is
  full*). A list item of one line starts its new lines under its words, the first text
  after its label, and not under the label (`wrap::plan`, `Inspection::labels`).
- **With the line.** A link annotation over a moved line moves with it (*Links over lines a
  wrap moves*), and so does a thin solid-colour rule inside the line's box, such as the
  rectangle Word draws for an underline, up to a quarter of the line's depth
  (`layout::UNDERLINE`; *Underlines move with their lines*). Read-only text of a line or a
  block that moves goes with it, drawn from the bytes it had at another position
  (`wrap::carried`; *What moves with a wrap on such a page* below has the rule and what it
  leaves out).
- **Never twice.** Two wraps in one batch that would each move the same run or rule are
  refused with the wrap-conflict message (`two_wraps_that_both_move_one_paragraph_are_refused`
  in `textedit/wrap_tests.rs`); until 2026-09-26 the second move silently replaced the first
  and the paragraph was saved on top of a column's new line. Save between the two edits.

`vendor/fonts/manifest.json` pins four OFL Noto Sans styles and upright regular/
bold Noto Sans CJK SC for automatic or explicit fallback. Automatic mode keeps
the original font when it covers the replacement, then tries Noto Sans and CJK.
CJK uses Simplified Chinese glyph forms, including its mapped traditional Han,
kana and Hangul; it does not choose regional forms by language or synthesize
italics. Every program is subsetted by the permissively licensed `subsetter`
crate and shared only when style and source glyph sets match. Until 2026-12-25
only the CJK ones were, and a changed word in Noto Sans added the whole style,
431 KB before compression; the text the edited line has is what later edits of a
reopened file find in the subset, and anything else is set in a new one. CIDToGIDMap preserves remapped indices;
the original OS/2 table is restored so saved subsets retain embedding rights
and pass normal validation. Subsets retain the 1 MiB decoded-font bound.
`scripts/build_cjk_fonts.py` reproducibly builds pinned static instances with
FontTools, retaining all Unicode mappings and dropping unused shaping/vertical
alternates. This avoids ttf-parser's loca-count overflow for 65,535 glyphs.
`scripts/text_cjk_check.py` checks worker preview/save pixels and independently
compares saved Unicode, outlines, widths, rights and sfnt checksums with the
bundled fonts. Layout tests cover adding new characters after reopening a subset.
No complex-script shaping or automatic table-row growth is used. Installed fonts are
used in one case only, described next; until 2026-09-30 this sentence said none were.

**An installed copy of the document's own font comes between the subset and Noto**
(decided 2026-09-30). When the document's subset lacks a character of the replacement,
automatic mode tries, in order: the subset itself; an installed copy of the same font,
matched by exact PostScript name; the bundled Noto. A structure-only scan of one reader's
own PDFs that day (macOS) is why the second step exists: 34 of 58 readable PDFs embed
subset fonts, in 18 every subset font was installed on that Mac, and 77 of 154 subset-font
occurrences were. For 43 installed WinAnsi TrueType subsets, the PDF `/Widths` agreed with
the installed advances on every glyph within 1/1000 em for 38, on at least 95% for 5, and
disagreed wholesale for none. The consequence was accepted with the decision: **the same
edit can come out differently on a computer without that font**, where Noto is used.

The worker has no filesystem, so the pieces are split at the process boundary. The worker
names the font it wants (`textedit::Preview::wants`: the descriptor's `FontName`, or a
Type0 font's descendant's, without its six-letter subset tag); the app process asks the
operating system for that exact name (`sysfont.rs`: a CoreText descriptor match on macOS,
which names the file but not the face; DirectWrite's system collection on Windows, which
names both) and reads the file, at most 32 MiB (`installed::MAX_BYTES`); the next request
carries the bytes as base64 in `Layout::installed`, set by the app process only.
`fonts/installed.rs::accept` then decides, trusting none of it:

- the face must carry the requested PostScript name in every name record that decodes
  (Macintosh Roman read as ASCII: Apple's collections carry nothing else), and in a
  collection the named face, or the one face carrying the name when none is named;
- TrueType or CFF outlines. A variable or colour font is refused with its own reason, and
  so is CFF2 (*has CFF2 outlines, which cannot be embedded*), which `subsetter` does not
  subset;
- OS/2 `fsType` must be 0 or 0x8 (`installed::permits`): the document-font rule refuses
  restricted (0x2) and preview-and-print (0x4) already, and an installed font additionally
  refuses no-subsetting (0x100) and bitmap-only (0x200), since it is subsetted here. A
  document font whose own rights forbid editing is never replaced by an installed copy;
- every glyph the document's subset declares with a known character and a nonzero width
  must exist in the copy and agree with its advance scaled to 1/1000 em within
  `installed::TOLERANCE`, one unit. Producers write widths as integers, rounded or
  truncated, and the unit is the one the document's Unicode path already allows between a
  program and its PDF widths. On any disagreement Noto is used;
- every character of the replacement must be in the copy, and for a CFF copy drawn by a
  glyph of its own: U+00A0 and the space often share one, and a CID-keyed program has one
  code, and one ToUnicode entry, per glyph (*draws two of the characters with one glyph*).

What is embedded is a subset built by `subsetter` from the replacement's and the document
subset's glyphs, with the source's OS/2 and a format 12 `(3,10)` character map put back
(`fallback_subset::with_tables`), written as a Type0/Identity-H CIDFontType2 exactly like
a Noto fallback, under `XXXXXX+<PostScript name>`. The preview names it with the font's
full name and *(installed)*; a refused copy is named beside the Noto used, as in *Noto
Sans (the installed X differs from the document's copy)*. After an Apply the journal keeps
that subset, not the file, and every later request (tiles, outlines, the save) puts it
through the same checks.

**A CFF copy (added 2026-09-30) is embedded as a Type0/Identity-H font whose CIDFontType0
descendant carries the bare CID-keyed CFF as FontFile3 `/CIDFontType0C`**, with no
CIDToGIDMap: the carrier xdvipdfmx, LuaTeX and Typst write for an OpenType CFF font. `subsetter` makes any CFF font, name- or
CID-keyed, CID-keyed with each glyph its own CID, so the codes written are the subset's glyph
ids (`fallback::Font::measure`, `identity`). `/FontFile3 /OpenType` was the alternative and
is not used: it needs PDF 1.6 and is not permitted by PDF/A-1, while `/CIDFontType0C` is PDF
1.3 and is the form the editor's own CID-keyed CFF reader (`fonts/cff/cid.rs`) already reads,
so a reopened document is re-edited through existing code. The OS/2 `fsType` a bare CFF
would lose is carried into the program's Top DICT as Distiller carries it, a `PostScript`
string `/FSType N def /OrigFontType /OpenType def` (`fonts/cff/rights.rs`, which moves every
absolute offset by what the string adds), and read back by `profile::permissions`. Before
anything is written, the program is parsed by `cff::cid::parse` and every glyph's charstring
width compared with the width `/W` will declare; a copy whose `hmtx` and charstrings disagree,
or whose FontMatrix is not 1/1000 (a CFF font drawn at 2048 units per em, Tamil Sangam MN
among macOS's), is refused as unreadable, because a reopened document could not be edited.
The journal keeps the OpenType subset, OS/2 and character map put back, as for TrueType. A
CFF subset of that subset is not the same bytes (`subsetter` writes the Font DICT matrix it
read back at another length), but the second is a fixed point with the same glyphs.
Reopened, the written font is read as the document's own CID-keyed CFF, and a character in
neither subset goes back to the installed copy by name. A document whose own font is a simple
Type1C subset of the font compares its `/Widths` with the copy exactly as a TrueType subset's.

CLI replacements that omit `font` carry no layout and use the original font.
An explicit `font` opens the layout and allows the selected font policy. Encoding alone is also no
longer taken as coverage: a simple font's Latin-1 slots encode whether or not the subset
has the glyph, and until this change such a missing letter refused the automatic preview
rather than reaching Noto. `fonts/installed/tests.rs` and `sysfont/tests.rs` use generated
fonts (`testdata/make_installed_fonts.py`); `scripts/text_installed_check.py` and
`text_edit_pdfkit.swift --installed` read a saved result back independently.
A moved underline must fit its own clip at both positions. Stroke width contributes to
its bounds, including projecting square caps. Mitered joins use the active miter limit and the tangents of the joining segments.
Disconnected painted subpaths count as separate obstacles to moving text. A moveto without
a segment paints nothing. A run whose validated ink lies outside its rectangular clip
keeps its text address but has no interactive edit target.

New text must fit the page, active clips and the selected box without colliding
with other source text. Draft previews use the worker's save path and a bounded
PNG crop; cancelling a preview creates no journal entry. Independent synthetic
generation/readback commands are in `scripts/text_layout_check.py`, and
`textedit/layout_tests.rs` covers orthogonal matrices, continued shows, clipping,
deletion and overflow. Layout changes participate in the normal undo journal.

Consecutive `Tj`/`TJ` text shows keep a separate text cursor and line matrix.
The following byte-patching rules describe changes without an explicit layout.
When an edit precedes another show without a position reset, the writer adds a
trailing `TJ` adjustment to preserve the original advance. It refuses an edit
whose PDF number precision would move following text by more than 0.000001 page
points. `Tm`, `Td`, `TD` and `T*` reset the cursor; a new `BT` still requires explicit
positioning. Only edited `Tj` operators may become `TJ`; all untouched stream
bytes remain unchanged. `textedit/continuation_tests.rs` covers deletion,
spacing/font changes, orthogonal axes and line resets. Generate fixtures and
check independent saved geometry with `scripts/text_continuation_check.py`;
`text-edit-probe` and `text_edit_pdfkit.swift` accept `--continued` for them.
`TD` also sets leading to minus its vertical operand, with the same coordinate
bounds as `Td`. Leading persists across text blocks and follows `q`/`Q` saves.
The generator's `--leading` fixture uses ordinary worker/native/PDFKit checks
without `--continued`; `textedit/leading_tests.rs` covers signed spacing,
transformed axes, line resets and preserved positioning bytes.

Inline `/Span` sequences carrying only `ActualText` tab or U+0007 separators
are preserved, with one optional `Tm`/`Td` and one space-only `Tj`/`TJ` of one to
as many spaces as separators (InDesign shows a single space for a run of tabs). The
same span with nothing inside it, between text objects, is kept as it is: InDesign
writes a tab stop that way. They
remain subject to normal font, coordinate and clipping validation; their shows
are excluded from editable runs. Nested sequences, state changes, visible text,
extra semantic properties and more than 32 separators are refused. The byte
patcher preserves the entire sequence, and preceding edits retain its origin. An
undecodable spacer glyph or a glyph mapped to space with a painted outline keeps
its measured bounds as a fixed obstacle. A validated empty space leaves room for the edit.
`textedit/spacers.rs` owns these checks; generate independent fixtures with
`scripts/text_continuation_check.py --generate <path> --inline tab|bell|tabs`.
Use `text-edit-probe --continued` and `text_edit_pdfkit.swift --inline` for readback.

Other bounded inline or outer `/Span` ActualText sequences are validated without
blocking unrelated runs. A single visible fragment whose logical text agrees can
be edited; the writer patches both its show and ActualText, including deletion and
single-line layout previews. Empty cursor-restoration shows stay read-only.
If an empty show precedes the word inside the same span, a nonempty edit keeps
the word at its own position. Deletion is refused because, when all shows are
empty, reopening gives the first show ownership of the next edit.
Different logical text or multiple visible fragments remain read-only with embedded
glyph bounds used for collision checks. Nested spans, extra semantic properties,
malformed encodings and multiline ActualText layout edits remain refused.
`textedit/actual.rs` owns this path. `uv run --with pypdf scripts/text_partial_check.py
<text-edit-probe> <new-ignored-directory>` generates synthetic inputs and verifies
contained preview/save pixels plus independent text, resource and structure readback.

Placed artwork is a separate case. InDesign and Illustrator wrap artwork placed
from another file in `/PlacedPDF` or `/PlacedGraphic` marked content, sometimes
with one `/Metadata` sequence directly inside, each naming a property list in the
page's `/Properties`. The list is accepted when it holds `/Metadata`, a stream,
and at most `/Type /Metadata` and `/Subtype /XML`; the packet is never decoded.
The sequence must open outside a text object, nothing else may open inside it,
and text shown inside stays read-only, as in a layer. The artwork's paths, clips
and images still pass the ordinary checks. `placed_content` in `textedit.rs`
owns this; before it, these tags reached `actual.rs` and were refused as an
unsupported ActualText sequence.

MCID-bearing `BDC`/`EMC` markers also work inside text objects, using the same
bounded structure, role and ownership validation as markers outside `BT`/`ET`.
Text objects and marked-content sequences balance independently; tag boundaries
never reset text position or continuation tracking. Extra semantic properties,
nested MCIDs and untagged MCIDs remain refused. The symbolic generator's
`--inline-tags` option runs through ordinary worker/native textedit checks and
independent parser/PDFKit readback. `tagging/inline_tests.rs` also checks shorter
edits and deletion across adjacent tags, malformed sequences and tab spacers.

Single rectangular clips accept nonzero signed width and height, normalizing
transformed corners before intersection. The saved `re W/W* n` bytes remain
unchanged. Partly clipped text retains its clip and exposes only its visible hit
area. Bounded compound rectangular clips preserve winding and holes; their text
ink must remain fully contained. Unsupported clip shapes remain refused, except one
turned convex quadrilateral, whose text is kept read-only (*PowerPoint for Microsoft
365* below).
Generate equivalent clip fixtures with `make_textedit_composite.py <path> --clip-direction
positive|x|y|both --clip-rule W|W*`; the background makes a missing clip visible.

Opaque eight-bit grayscale/RGB JPEG image XObjects survive text edits unchanged,
including progressive and ICCBased images. `textedit/images/jpeg.rs` bounds
encoded bytes, marker framing, scan count and decoded dimensions before pixel
allocation; the shared page image budget still applies. Decoder success does not
certify every entropy sample: even strict mode recovers some malformed input.
The explicit framing check rejects empty scans, missing ends and trailing images,
but admits NUL padding after EOI (Acrobat writes a few bytes of it); the decoder
is then given the bytes up to EOI. `[/FlateDecode /DCTDecode]` (Acrobat's
recompressed scans) is inflated by `filters::inflate`, bounded like encoded
content, and the result checked as a JPEG. No image sample is rewritten.
Four-component JPEGs, colour-key masks and decode parameters selecting a
predictor remain refused.

Stencil masks (`/ImageMask true`, 1 bit) are `images/stencil.rs`: unfiltered,
Flate, or pure CCITT Group 4 (`K < 0`, `Columns` = `Width`, `Rows` absent, 0 or
`Height`, no byte-aligned rows or EOL codes). The G4 stream must provide
the first `Height` complete rows through `fax::decoder::Group4Decoder`, driven row by row
because `decode_g4` pads missing rows with white. Data after those rows is preserved. A stencil paints the fill
colour, so `Do` checks that colour at every use; a preserved form, whose colour
is not tracked, refuses one. Tests build their G4 data with the crate's encoder.
Generate synthetic JPEG cases with
`uv run --with pillow --with fonttools --with pypdf testdata/make_textedit_jpeg.py <directory>`;
use ordinary `text-edit-probe`/native textedit checks and PDFKit `--image` readback.

An image may also carry a `/SMask`, which is validated as its own DeviceGray
image and charged to the same page budget; alpha for alpha is refused rather
than followed. `/Decode` is admitted only as the colour space's own default —
`[0 255]` for an indexed image at eight bits, `[0 1]` per component otherwise —
so no image the editor keeps needs its samples remapped. `/DecodeParms` is
admitted only with `Predictor` absent or 1, which leaves the filter's output as
the sample data; `filters::decode_unpredicted` exists for that single caller and
every other one still refuses parameters outright. An image's `/Metadata` packet
is kept unchanged and must declare `/Type /Metadata`. Ordinary Word, LiveCycle
and Illustrator exports write all four around a logo with a transparent
background. Generate the fixtures with
`uv run --with fonttools --with pypdf testdata/make_textedit_alpha.py <directory>`
and check them with `scripts/text_image_check.py <text-edit-probe> <new-ignored-directory>`,
which damages one entry per fixture and requires a refusal, so a generator that
stopped writing an entry cannot pass by doing nothing.

Preserved Form XObjects use an eight-level, 32-call traversal with cycle detection,
and each top-level form's tree shares 8 MiB of decoded content and 524,288
operators (`forms::MAX_FORM_CONTENT`, `MAX_FORM_OPERATIONS`). A form is only read,
so it may exceed the 1 MiB a patched page stream gets: pdfTeX includes a plotted
figure as one form, and an arXiv figure of 4.7 MB and 288,594 operators took the
worker's peak from 41 MB to 181 MB on Windows. Their text stays read-only
and the transformed BBox reserves space against layout expansion. A form may name
the layer it belongs to (`/OC`, an OCG or OCMD dictionary), carry an application's
`/PieceInfo` and its `/LastModified` date; none of the three is painted, and the
editor never resolves the layer state. It treats a form as painted either way,
because reserving the box of a form that turns out to be hidden refuses a layout
that would have fitted, while the reverse would let new text land on visible
graphics. Text state (`Tc Tw Tz TL Tf Tr Ts`) is accepted outside a text object
as well as inside, which is where Acrobat's page-number stamps set it (ISO
32000-1 Table 51); positioning and showing still require the text object. Only a
show with nonempty text reserves the form box against nearby text edits.
External forms, soft-mask graphics states and pattern colours remain refused. Indexed eight-bit
images validate palette length and every sample, whether the image specifies its palette
directly or refers to it by resource name. Page images, preserved forms and
the images those forms draw share a 32 MiB byte budget (`MAX_IMAGES`, checked
before decoding; a screenshot with its soft mask is ~13 MB). Repeated draws
of one image name in a form share its validation and decoded-byte charge. An image inside a
form was charged to the form's content bound until 2026-09-18, which refused a
figure of 29 small rasters (12.3 MB decoded) that the page budget holds. Figure MCIDs may use P stream markers for preserved
graphics; direct figure text remains refused, and a Span inside a figure, PowerPoint's
text in a shape, is pinned. Artifacts and unmarked additions on
tagged pages keep their bytes and glyph collision bounds without becoming editable.
Embedded fonts accept zero-width holes only when unused, half-em descenders,
nonsymbolic Identity-H descriptors, indirect width arrays and verified empty
ideographic-space glyphs. `empty_glyph` also counts a simple glyph of one
contour with one point as empty, read from the glyf header (YuGothic subsets
carry their space that way). A Type0 font's `/BaseFont` need not repeat its
descendant's: merged documents give it another subset tag, and the name selects
nothing. The descendant and its descriptor must still agree. Runs with deeper descenders carry a minimum physical
box height, used by the default layout before rounding its font size and height.
ToUnicode dictionary capacities from 1 through 256 are
allocation hints; the remaining CMap grammar is unchanged. Synthetic regressions
live beside `forms`, `images`, `tagging` and `fonts`; private round-trip inputs and
outputs belong in ignored directories.
Invisible signature widgets with zero-area rectangles remain read-only and no
longer block form discovery or unrelated saves. Finite-coordinate, ordering and
field-ownership checks still apply; signature-save confirmation is unchanged.
For editing compatibility fixes, verify native Apply and Save as well as the
worker round trip: desktop Save also scans form widgets, which a text-only probe
does not exercise. Check the default layout, signature confirmation and saved
copy through an independent reader; always use disposable private copies.
Run the document round trip on freshly rebuilt final code before release gates,
then repeat Apply and Save with the packaged application. A pass taken before
a later parser restriction does not establish compatibility of the release.

Tagged editing accepts direct or referenced `/RoleMap`, layout `/A` dictionaries
and parent-tree `/Nums` arrays. `Tags` also keeps each MCID's owning block element
(a paragraph, heading, item or cell, above its Span leaves; a link inside a
paragraph is the paragraph's), which is how a wrap finds its paragraph's lines on
a tagged page (`textedit/layout/wrap.rs`, `docs/PLAN.md` §7). Structure-element `/Type` may be absent; supplied
values must be `/StructElem`. Reference resolution retains the existing bound,
and every resolved value still passes the same grammar and ownership checks.
`make_textedit_symbolic.py --tagged-indirect` generates the combined fixture for
ordinary worker/native textedit checks and independent structure-graph readback.
Block layout attributes admit bounded numeric StartIndent/EndIndent and
SpaceBefore/SpaceAfter. These authored allocation constraints are retained. Bounded numeric TextIndent
also works on paragraph-like blocks, preserving the first-line origin through
shorter edits. TextAlign Start is accepted; End and Justify pin the block
read-only (see below), a centred line is edited about its centre (*Centred
lines* below), and ink bounds remain refused. The unchanged LibreOffice
exports of `textedit-producer-hanging-indent.rtf` and
`textedit-producer-first-indent.rtf` exercise both signs. PDFKit readback uses
`--hanging-indent` / `--first-indent` and checks the authored 12pt line offsets;
the ordinary parser readback also preserves the complete tag graph. The unchanged LibreOffice
export of `textedit-producer-spacing.rtf` exercises the combined attributes;
`scripts/text_edit_producers.py` records its export and readback commands.
Below the structure root, an iterative walk admits Document, Part/Art/Sect/Div and
neutral NonStruct containers, then P/H/H1-H6 blocks with the existing optional
NonStruct or literal Span content leaves. Span leaves retain optional language
tags. A nested Span stays pinned. The PowerPoint rules below specify when a Span with ActualText can be edited.
`textedit-producer-language.rtf` exports an unchanged LibreOffice language-span
fixture for ordinary worker/native checks and independent structure readback.
The tree allows at most eight container levels and 1,024
containers, with 4,096 parent-tree slots per page and 16,384 per document. The independent
4,096-node bound includes empty blocks/cells and nameless empty placeholders.
Document elements may have root siblings; all parent ownership remains checked.
Grouping containers own child elements. They cannot own marked content or
carry layout attributes, and descendants do not inherit their Pg.
The Word 2016 example uses a leaf with `/S /Textbox` mapped to `/Sect` (issue #19).
When its nonempty K consists entirely of integer MCIDs, the editor checks it
as one text block, including its own page, parent tree, layout and metadata.
The saved file retains the original role and mapping. For wrapping, several
direct MCIDs give no paragraph boundaries. A gap between paragraphs can
therefore be taken for line spacing. In a table cell the narrower PowerPoint
rule below still requires child elements (`TD > Textbox > P`).
A box holding paragraph
elements follows the usual container rules. The same RoleMap can map
`/Artifact` to `/Sect` without changing the meaning of an artifact in the
content stream.
Used role aliases may target Document and supported grouping/heading types, and
Figure (PowerPoint's Diagram and Chart); a figure alias's group carries the mapped
role, so its attributes are a figure's and text under it is refused as figure text.
Unused mappings to other standard roles are preserved; unsupported used roles still refuse editing.
standard PDF 1.7 names cannot be remapped, including types the editor does not
support. The RoleMap guard covers all 49 standard types; valid custom names
remain case-sensitive. `tagging/role_tests.rs` covers unused definitions and
disguised content, with atomic write refusal and preserved custom aliases.
The survey self-test independently generates complete tagged pages to check
both accepted aliases and refused standard-name remaps through the worker.
`--tagged-containers` on the
symbolic generator covers aliases and metadata references. The browser generator's
`--headings` exports an unchanged Document/Art/NonStruct tree with H1/P blocks;
ordinary native textedit checks and PDFKit `--browser` read it back.
Lists admit literal L/LI with Lbl, LBody or neutral NonStruct content leaves.
An LBody child that is itself a block is the body's one paragraph, as LibreOffice
writes it (*Lists in paragraph styles of their own* below; refused until
2026-10-06); any other block in a body remains refused. Nested L containers
may occur directly inside LI; each item must retain its own content. The same
iterative queue, depth/count bounds and explicit page ownership apply at every
level. The browser generator uses `--nested-list`; native `textedit` edits the
parent and `textedit-list-child` edits the child. Independent readers use
`--nested-list` / `--nested-list-child` respectively.
List containers share the grouping bounds and may carry one List attribute
object with a standard ListNumbering name, directly or in a singleton array;
references are resolved without changing the saved graph. A label or body may
carry layout attributes, checked like a paragraph's (PowerPoint writes them on
every item); an item itself may not. List-role aliases and semantic overrides
remain refused. The browser generator's
`--list` fixture runs through the ordinary native textedit phase; independent
parser/PDFKit readback both use `--list` (parser also `--float32`).

Tables admit literal Table/TR/TD/TH with the existing single NonStruct/Span
content-leaf level. Table and row containers share the grouping limits; a table
may own painted borders, but text must belong to a cell. Cell Table attributes
admit integer RowSpan/ColSpan from 1 through 128, Headers and header-only Row/Column/Both Scope, in at
most four dictionaries. IDs are bounded byte strings; the IDTree must enumerate
exactly the visited identified headers. Data-cell links must be unique and point
to headers in the same table. Header-to-header links, nested tables and table-role aliases remain refused.
The Writer rules below describe the accepted cell Width and Height attributes. Cells may contain paragraph
or heading blocks with the same optional Span/NonStruct leaf level; each content
owner retains its explicit page and parent-tree mapping. Span attributes describe
the existing structure; editing does not merge cells or change table geometry.
`tagging/tables.rs` checks name-tree ordering, exact Limits and ownership, with
independent limits of eight child levels, 128 nodes and 128 identifiers. Nothing in
that graph is rewritten. The browser generator's `--table` and `--table-header`
export unchanged tables with rules; ordinary worker/native textedit checks,
parser `--float32` and PDFKit `--table` verify the complete graph, following-cell
position and pixels outside the edit.

Ordinary Word, Acrobat PDFMaker and LiveCycle output needs the following shapes;
each was found by surveying unchanged public documents, and BUILD.md *Prototype
producer sample* has the table, the reasons each is safe and the round trips.
Parent trees split into `/Kids` are flattened after checking Limits, order,
depth and node count. `Link`/`Form` elements own annotations through `OBJR`; the
page's `/Annots`, subtype and `/StructParent` entry must all agree, each entry
is claimed once, and their text stays read-only so link areas stay accurate.
Pages without StructParents, `null` slots and slots naming unreachable elements
are accepted; unowned and orphaned content is read-only under any content tag
(`/Artifact`, `/Span`, LiveCycle's `/Content`), and a reachable element that
skips its slot, or an MCID past the page's slots, is still refused. The owning element, not the
content tag, supplies semantics, except that `/Artifact` on an owned MCID is
refused; artifact property lists (Table 330 keys) work inside and outside BT,
owned sequences may carry a validated `/Lang` beside the MCID (InDesign's paragraphs),
an owned sequence with no operator at all is kept (InDesign's empty paragraph) while
one holding only operators that paint nothing is refused,
and `/Artifact BMC` is valid for LibreOffice's TOC dot leaders. Word's footer
may contain an immediately closed `/Artifact BMC EMC` pair. Its EMC closes
only the empty sequence, keeping the rest of the footer read-only. This
also applies inside BT and within a read-only sequence on a null parent-tree
slot. An owned sequence still refuses a nested artifact.
An artifact without an MCID needs no structure tree, so an untagged page may
carry one (Acrobat's page
stamps on scans); its text is read-only there too (`Tags::read_only` answers
`Some(None)` with true on every page, not only tagged ones).
Wrapping keeps artifact text, additions inside Fill & Sign, placed artwork, optional layers, and labels inside a bounded Figure at their original positions. The collision check uses the full ink of every fragment in a clipped, grouped run.

THead/TBody/TFoot, lists directly in lists or cells, figures in cells, missing
`/K`, figure Width/Height, and the PDF 1.7/2.0 standard namespaces (types common
to both) are accepted. `tagging/producer_tests.rs`,
`annotation_tests.rs` and `tree_tests.rs` hold the synthetic fixtures.

An element *pins* its content (read-only, through `Tags::bounded`) when it keeps
metadata describing that content as it stands: `/Alt` or `/ActualText` on any
element (each covers every descendant; InDesign sets ActualText on the Span of a
forced line break; a Span whose ActualText is its own words is rewritten instead,
*PowerPoint for Microsoft 365* below), a non-empty `/T` on an element owning text, being a child of a
Figure, or a
`TextAlign` of End or Justify. A table's `/BBox` pinned its cells until 2026-10-05 and
holds their text inside it since (*Tables that state their bounds* below). `element()` returns the pin with the
page; the walk ORs it into `bounded` and `Group::pinned` carries it through
`groups` and deferred sublists. Pinned text still needs bounded glyphs
(`read-only text requires validated glyph outlines`): outlines, a descriptor's
FontBBox, or for a Latin standard font the Adobe FontBBox in `fonts/standard.rs`. `/ClassMap` classes named by `/C` (name or array of at most 8,
each optionally followed by a non-negative revision) are validated by the same
`attributes()` as `/A`; at most 256 classes; TD/TH may not use `/C`. Layout
attributes may omit `Placement` and carry `LineHeight` (number >= 0, Normal,
Auto); inline Span/NonStruct leaves accept only `O` + `LineHeight`. `TOC`/`TOCI`
group blocks (TOC holds TOCI or TOC; TOCI sits in a TOC). `Form` may carry
`O /PrintField` with standard Role/checked/Desc. `tagging/pinned_tests.rs` covers
these. In PDF 2.0 the last applicable alignment in an attribute array or class list wins. Direct attributes override classes. Conflicting values within either source in an older PDF keep the paragraph read-only. Flatness (`i`, ExtGState `/FL`, 0-100) and smoothness (`/SM`, 0-1) are
preserved rendering tolerances (`graphics::tolerance`).

Text render modes 0-3 are accepted (fill, stroke, both, invisible; OCR text
layers are mode 3). Mode and line width are graphics state, saved by `q` and
restored by `Q`; `w` and an ExtGState `/LW` set the width. A stroked run (1, 2)
needs a solid stroke colour. Only modes 0 and 2 also require a solid fill for editing.
The hit and ink bounds include half the scaled stroke width for round and bevel joins.
For miter joins the allowance is multiplied by the active miter limit. Clips, compound clips
and the layout editor (`layout::Context.stroke`) use the same bounds. Modes 4-7 add to the clipping path and are
refused.

Layout attributes are also accepted on Figure, Link, Form and Table, where
`/BBox` is optional and `/Placement` may be any of the five standard names.
ISO 32000-1 Table 344 makes `/BBox` the element's own ink rather than an
authored allocation, so keeping one is only sound while it still encloses the
content it describes: a figure, link and field are read-only already, and a
table's cells are edited only inside the bounds it states (*Tables that state
their bounds* below; until 2026-10-05 they were read-only). Text beside such a
table is edited as it is anywhere. A table that
declares only a placement changes nothing. A list may be nested inside an
`LBody` as well as beside it, which is what Word and Acrobat export; the
sublist goes back to the walk that owns the depth and container bounds rather
than recursing in `groups`. `Note` joins the grouping containers, so a footnote
or endnote holds ordinary blocks and a producer role mapped onto it is accepted;
one that owns marked content directly is still refused.

WinAnsi TrueType fonts with ToUnicode may map WinAnsi punctuation at its own
code (0x82-0x9F except 0x80, plus Latin-1 except 0xA0/0xAD); glyphs come from
the (3,1) cmap by Unicode value, and a Macintosh cmap need only agree for ASCII.
The same (1,0) agreement rule admits a Mac cmap beside (3,1) without ToUnicode.
Since 2026-11-03 a WinAnsi TrueType font **without** ToUnicode reads the same
repertoire (`fonts::winansi_codes`): WinAnsi alone names each code's character
(ISO 32000-1 9.6.6.4, Annex D.2), so glyphs come from (3,1) by that Unicode value
just as they do when a ToUnicode restates it. Word's own export writes exactly
these subsets, and until then one curly quote in one ordinary line refused the
page. 0xA0 and 0xAD still read as Latin-1, as they did before, and are never
offered.
Metric slots reuse the WinAnsi codes, so the minus keeps 0x80 and the euro sign
stays unsupported. Two-byte fonts keep their Latin-1 and en dash repertoire.
A continued run's TJ compensation is an exact integer plus an f32 remainder,
because lopdf stores reals as f32 and Word shows whole lines at `Tf 1`.
`fonts/winansi_tests.rs` builds its cmaps in the test.
A WinAnsi **CFF** simple font (`fonts/cff/encoding.rs`) names fewer of them: besides
ASCII, the two single quotes, en dash and pound sign, and since 2026-10-01 the
curly double quotes, bullet and em dash (codes 147, 148, 149, 151), which the IRS
forms set in CFF subsets with no ToUnicode map. A code is offered only when the
program has a glyph of that exact Annex D.2 name whose width agrees, and a
ToUnicode map, where there is one, may name the same characters and no others
(`mapping::parse_cff`). The rest of 0x80-0x9F is still an unmapped code there.

Positive word spacing accepts values up to one million text-space units, with
the combined advance bounded separately. Negative spacing retains its quarter-
font-size limit. Single-byte PDF code 32 receives `Tw`; mapped spaces at other
codes and two-byte codes do not. Replacement ink, advance and continuation checks
still apply. `make_textedit_symbolic.py --unit-font --word-code space --word-spacing
12.112` generates the `Tf=1`, scaled-matrix case; PDFKit `--wide-spacing` checks
the gap's absolute position as well as unchanged pixels outside the edit.
The native `textedit-wide-spacing` phase checks the geometric column order that
this untagged gap produces, including selection refresh and undo. Discovery also
requires deletion compensation to fit PDF number precision for every continued
run; replacement-specific compensation is checked again by the writer.

Composite font discovery resolves an indirect `/DescendantFonts` array through
`encoding::resolve`, retaining the original array and font resources on save.
The composite-font regression covers matching direct/indirect geometry, saved
text and cyclic or non-array references.
Identity-H TrueType fonts also admit the exact `ff`, `fi`, `fl` and `ffi`
ToUnicode sequences already supported by CFF. Source measurements retain original
CID boundaries. Replacement encoding prefers the longest available ligature that
leaves a spelling for the rest of the text.
That slot path (`mapping::parse_cid`) still refuses any other sequence. The
Unicode path (`mapping::unicode_codes`, composite and Type3 fonts) admits any
unique run of two or three letters (Calibri's `ft`, `st`, `Th`) and applies the
same preference. Sequence ranges and sequences containing a digit, space or
control remain refused. Several codes may share a text (a
small capital and its capital, a delimiter's sizes): each reads as that text, and
a replacement writes it only with the one glyph its own run already shows for it
(`unicode::Metrics::prefer`, fed by `textedit::shown`); otherwise the edit is
refused with "several glyphs for this character". A CFF font's
`Differences` may also name ligatures by Adobe's original `fi`/`fl`/`ffi`
(`fixtures/legacy-ligatures.cff`, from `testdata/make_cff_legacy_ligatures.py`).
The Unicode path also admits individual compatibility
characters when their embedded glyphs validate. Expanded text retains the normal character bound.
Generate with `testdata/make_textedit_composite.py <path> --ligatures`;
`text-edit-probe`, `make_textedit_embedded.py --check` and
`text_edit_pdfkit.swift` accept `--cid-ligatures`. The native check reuses
`tabs_check.py --phase textedit-cff-ligatures` because its text workflow is shared.

`textedit/refusal.rs` explains unsupported operation contexts using fixed PDF
keywords; it never echoes operand values or unknown document tokens.
`scripts/textedit_survey.py` reports `refusal_totals`, counting only the first
refusal per page. Its contained `--self-test` covers specific inline-tag errors,
continued discovery after refusals, report completeness and aggregation.
Tagged-structure refusals distinguish unsupported metadata, role mappings,
parent-tree ownership and marked-content context. Only fixed PDF keywords may
be named; unknown keys, role names and all values stay out of errors. The survey
self-test checks this through the worker. These reports identify first blockers;
removing one refusal does not imply that a page becomes editable. Re-survey
unchanged source bytes after widening the supported profile.

Type3 fonts admit bounded, uncoloured `d1` glyph programs composed only of
filled straight/Bezier outlines, with diagonal FontMatrix, consistent Widths
and an unambiguous one-byte ToUnicode map. Glyph control-point hulls bound ink;
FontBBox alone is not trusted. Original glyph programs remain unchanged.
Original-font replacements use validated glyphs already in that subset;
automatic layout can use the bundled CJK fallback for new characters.
External glyph resources, coloured/stroked glyphs,
recursive programs and other operators remain refused. Each font shares a
1 MiB/16,384-operation budget, with a 64 KiB per-glyph bound. The `d1` header
is validated and normalized only in a scratch buffer because lopdf's strict
reader splits that operator into `d` and `1`. `fonts/type3/tests.rs` covers
the grammar; `scripts/text_type3_check.py` independently generates and reads
positive/negative font matrices, word spacing, replacements, deletion and layout
through the contained worker, including unchanged font programs and pixels.

Font refusals distinguish the Type1 resource subtype from its program carrier:
FontFile declares PostScript Type 1; FontFile3/Type1C declares CFF. Parent-tree
dictionary entries index annotations; an entry no Link or Form element claims is
reported separately from a missing page entry.

Embedded Adobe Type 1 programs (`FontFile`, what pdfTeX, dvipdfm and older
Distiller write) are read by `fonts/type1/program.rs` without executing
PostScript: the cleartext for `FontMatrix` (must be 0.001), `FontType` 1,
`PaintType` 0, `FSType` and a `StandardEncoding` or literal `dup n /name put`
built-in encoding; the eexec part (binary only, `lenIV` -1 to 4) for `Subrs` and
`CharStrings`, RD/ND/NP spelled either way. Each charstring runs in a bounded
interpreter (24-deep stack, 10-deep subroutines, 65,536 operations, flex and hint
replacement through OtherSubrs 0-3) for its `hsbw`/`sbw` advance and control-point
hull; `seac`, other OtherSubrs and anything unknown leave that glyph unoffered.
`fonts/type1.rs` maps codes to names through `Differences` over the built-in,
WinAnsi or Standard base and to slots by AGL name (ASCII, WinAnsi 0x82-0xFF,
minus, `fi`/`f_i`-style ligatures including `ffl`). A code is offered only where
its glyph exists, its width is non-zero and agrees, and a present ToUnicode agrees
with the name (`mapping::parse_names` accepts pdfTeX's own CMap and collection
names and narrows rather than refuses). Any other validated glyph (math symbols,
letters outside Latin-1, a TeX math-italic width that includes its italic
correction) is *opaque*: it measures source text at its PDF width, marks it
with U+FFFD, and its run stays read-only with its ink reserved, up to 4 em from
the origin (`OPAQUE_REACH`; TeX's largest delimiters hang 2.4 em down). `type1/tests.rs` builds
its fonts in the test, charstrings and eexec encryption included.
For aliased Type 1 codes, source spacing uses the original byte and replacement spacing
uses the emitted byte. Only byte 32 receives word spacing. An alias with a different PDF
width remains measurable at that width but read-only. Flex bounds include the pre-flex
current point and the six curve points. The first flex coordinate is an auxiliary reference.

In a font that cannot write a space, a `TJ` displacement of at least 0.18 em
between two strings reads as a space and a replacement writes each space as a
displacement of the run's mean gap (`Metrics::items`/`gapped_layout`, shared with
the layout editor; spaces with no word on one side are refused). One leading `TJ`
number is where the run starts: it moves the origin and is written back unchanged.
`docs/TRAPS.md` has why for both. Constant alpha (`ca`/`CA` in 0-1) is accepted in
ExtGStates, since an edit keeps the state; blend modes and soft masks stay refused.
Preserved forms accept pdfTeX's `PTEX.FileName`/`PageNumber`/`InfoDict`.

A replacement in a `TJ` run keeps the source's own items for its unchanged start
and end (`kerning.rs`): glyph bytes, kerns and word gaps are copied, only the
changed middle is encoded, and a kern between a kept and a changed glyph is
dropped. The candidate is read back through `array_text` and used only if it
reads as the replacement and fits; otherwise the run is rewritten whole. On the
arXiv sample this takes transposition edits from 24 to 69 of 80 lines.
A wrap uses advances to place neighbouring words and the glyph ink bounds of each
moved piece to check the page edge, clipping and collisions. Two consecutive
spaces keep the show together, including an indent at the start of the show.

Both writers get their items from `textedit::own_items`, and the editor's layout
(which every edit in the application sends) uses them for a one-line replacement
at the run's own font and size, placed at its own origin and held to the box and
the source's own ink (`layout::source_items`); ink within the source's is not
held to a clip the source already had. A requested size within 0.001 pt of the
source's is the source's (`layout::own_size`), since `defaultTextLayout` rounds
it up. Anything else is laid out from glyph widths as before.

A non-embedded simple TrueType or Type 1 font (Word leaves Arial and Times New
Roman out) is read by `fonts::unembedded`: nonsymbolic WinAnsi only, measured by
its PDF `Widths` over printable Latin-1, with the descriptor's `FontBBox` as the
ink of every glyph so its text can be kept read-only. Readers substitute the
shapes and position by those widths, as they do for standard Helvetica.

A font whose embedding rights forbid editing with it -- anything beyond the
editable (0x8) and no-subsetting (0x100) bits of an OS/2 `fsType`, a Type 1
`FSType` or a CFF `/FSType` string, tested by `fonts::restricts` -- is read and
measured like any other, and `Metrics::restricted` marks it. Its runs are
offered, but no new text is encoded in it: `Metrics::encode` refuses anything
but an empty show, so an edit without a layout is refused with *embedded font
does not permit this editable use*, automatic layout sets the replacement in the
bundled Noto Sans style matching the font's name, the preview names it as
*Noto Sans (the document's font does not permit editing)*, and a layout that
asks for the original font is refused with a message naming the two choices.
Deleting the text writes nothing in the font and goes ahead; text left in it is
kept byte for byte. A CID-keyed CFF program with such rights is still refused,
and its text stays read-only.

A simple font the editor cannot write with -- a program it does not validate or
a character map it cannot read -- no longer refuses the page when `fonts::read_only` can measure it: Type 1, MMType1 or
TrueType with `FirstChar`/`LastChar`/`Widths` and a descriptor whose `FontBBox`
(`fonts::font_box`, shared with `unembedded`) is ordered and within 4000 units.
Every code is then opaque, advanced by its `Widths` entry or `MissingWidth` and
inked to the box, so its text is read-only with that ink reserved and the other
text on the page edits. The program is never read. A page left with nothing to
edit is refused with the first such font's own reason, not *page contains only
read-only text*. Type 3 fonts keep their own refusals. An Identity-H composite font
(`composite::read_only`, since 2026-11-03) is measured the same way when its descendant is
`CIDFontType0` or `CIDFontType2` and has a valid `/W`/`/DW` and a descriptor `FontBBox`:
every two-byte code is opaque (`Codes::Opaque`). Word sets list bullets in an Identity-H
SymbolMT subset with no ToUnicode, and that one font used to refuse a whole supplier form.
Identity-V, or a CMap stream as the encoding, still refuses.
Symbol and ZapfDingbats named with no program and no key but `Type`, `Subtype`,
`BaseFont` and `Name`, as ReportLab sets bullets, are measured the same way by
`fonts::symbolic` from `standard::SYMBOLIC`: each code of the built-in encoding with
Adobe's width, and a code the encoding leaves empty refuses as unmapped.
`scripts/standard_font_widths.py` generates that table only when ReportLab's width
and encoding tables and matplotlib's AFM files name the same glyph with the same
width for every encoded code.

Every one of the twelve Latin standard fonts (Helvetica, Times, Courier, each in
four styles) is edited the way Helvetica always was: no descriptor, WinAnsi or
the built-in StandardEncoding, measured by Adobe's metrics from
`fonts/standard.rs`. That table is generated by `scripts/standard_font_widths.py`
from ReportLab's and pdfminer.six's transcriptions, which must agree on all
12 x 191 widths; its Helvetica row is also checked against `textbox.rs`, which
`annot-probe` checks against PDFium. Every arXiv paper's side stamp is set in
unembedded Times-Roman. Symbol and ZapfDingbats can be measured, but their original text cannot be edited. The same table
holds each font's FontBBox, the union of pdfminer.six's and the AFM files
matplotlib ships (they differ for oblique Helvetica and every Courier). It is used
only for read-only text, which reserves the box, widened by its larger side at
both ends of the advance. Editable text uses per-glyph horizontal overhangs from the
AFM tables. WinAnsi without a Unicode mapping cannot preserve a newly inserted
nonbreaking space on extraction. Automatic layout uses a font that can encode it.

Shapes from the second producer sample (Chrome, PowerPoint, XeLaTeX, ConTeXt,
Typst, ReportLab, afp2pdf, Microsoft Print to PDF; `BUILD.md` *Producer sample,
second batch*):
- `/A` may be an array of up to 8 attribute objects, each checked alone; revision
  numbers stay refused. `WritingMode` is accepted only as the default `LrTb`.
  A list label may be `Placement /Inline`, and a `BBox` on one pins both its text and its position during paragraph wrapping
  (`tagging::bounding_box`). Figures, links, fields and tables accept the block
  indents and spacing.
- A figure may hold figures (`goes_back_to_the_walk`), like a list body a list.
- `/OC /name BDC ... EMC` in page content (a layer; PowerPoint puts each slide's
  background in one) is accepted when the name resolves to an OCG or OCMD in
  the page's `/Properties`. Text inside is read-only, since the layer may be
  off, and no marked content may open inside it.
- `Tf` and `TL` are text state (ISO 32000-1 Table 51) and are accepted before
  `BT`, as Typst writes them; `q`/`Q` save both.
- The Unicode ToUnicode path accepts a CMap's own name and `CIDSystemInfo`
  labels, as the Type 1 path does for pdfTeX; ConTeXt writes `/Registry (TeX)`.
- A `TJ` whose string ends before an earlier one did, or whose trailing number
  pulls the cursor back behind the last string (by more than rounding, `SETTLED_EM`),
  backtracks: that run is kept
  read-only instead of refusing the page (ConTeXt sets footers this way). The
  cursor may pass behind the origin within the same 1,000,000-unit bound.
- A composite font's `CIDSystemInfo` strings may be indirect (Microsoft Print to
  PDF).

CID-keyed CFF (`CIDFontType0` with `FontFile3 /CIDFontType0C`, what xdvipdfmx,
LuaTeX and Typst embed) is read by `fonts/cff/cid.rs` under Identity-H and
Adobe-Identity-0 only. The PDF code is the CID; the program's charset maps it to
a glyph (xdvipdfmx and LuaTeX subsets keep the original CIDs, so CID is not the
glyph index), and a CIDToGIDMap is refused. ttf-parser reads the charset and
outlines of such a font but returns no widths, so `cid::width` reads the operand
before a charstring's first stack-clearing operator against FDSelect's Private
dict (`nominalWidthX`, `defaultWidthX`); a subroutine call before it leaves the
glyph unoffered. Top, font and Private dicts are closed key lists; the top
FontMatrix must be absent or 0.001 and a font dict's absent or identity. ForceBold
is accepted here, a hint for the whole glyph set. xdvipdfmx maps CID 0 to U+FFFF
and fontspec's manual shows it: `.notdef` is measured for read-only text only.
The Unicode reader for Identity-H TrueType and CID-keyed CFF keeps a glyph whose
program width disagrees with its PDF width read-only at the PDF width, with its ink
reserved up to `type1::OPAQUE_REACH`. LuaTeX writes TeX's italic correction into math widths.
If the widths agree but the glyph's ink exceeds the editable bounds, the glyph
is omitted. Showing it prevents the page from being edited. A glyph with a PDF
width of zero (Typst's combining macron under `DW 0`) is also read-only. Only
a read-only mark may have a zero layout step.
A composite font's ToUnicode entry may name one control character (InDesign maps
its Wingdings list bullet to U+009F): that glyph has no text, so it is read-only
in the same way, reads as `fonts::OPAQUE`, and no replacement can write it. The
text shown after it in another operator stays editable. A simple font's map and
Type3 (`mapping::unicode_single`) still refuse a control target, and a control
inside a sequence is refused everywhere.
Since 2026-12-24 a `bfrange` may also list a target for each of its codes,
`<0101> <0102> [<011F> <0130>]`, exactly as many as it has (ISO 32000-1 9.10.3);
each is read like a `bfchar` target. Word writes one where neighbouring glyphs
of a subset have characters that do not follow each other, and its whole font
used to be read-only for it.
The ToUnicode label grammar
(`mapping::labels`) takes `CMapName`, `CMapType` 0-2, `CMapVersion`, `WMode 0`
and `CIDSystemInfo` in any order, each once, the last also as Typst's
`3 dict dup begin ... end def`; lopdf refuses a comment at the very end of a
stream, so `blocks_with_header` appends a newline (Typst ends with `%%EOF`).
xdvipdfmx's simple Type1C fonts that are symbolic or have no PDF `/Encoding` (TeX
math) go through the Type 1 rules (`type1::compact`, `cff::named`), reading the
program's built-in encoding in format 0 or 1 (`cff/encoding.rs::builtin`;
Expert and supplements refused); a nonsymbolic one with an `/Encoding` keeps
the WinAnsi CFF path. That path writes only the Latin names it lists, and a
`/Differences` entry naming any other glyph (`cff::UNNAMED`; the Highmark
brochure names its Russian edition's Cyrillic as `uni0410` and so on in every
font) sends the font to the Type 1 rules too, where that letter measures
read-only text and the rest stays editable. Only a font the WinAnsi path refused
takes that route, so no verdict it gave changes; any other refusal from it stands
(`textedit_cff_letter_outside_latin_keeps_its_text_read_only_and_the_page_editable`). Typst's TrueType subsets carry no OS/2 table; `fonts::face`
accepts a program without one as unrestricted, like a Type 1 or CFF program with no
`FSType`, and a present table's restrictions mark the font restricted (`docs/THREAT-MODEL.md`
residual risk 23).

A `cm` inside a text block is accepted before the block's first show. ISO
32000-1 Figure 9 does not list it there, but arXiv's newer stamp is
`BT 0 1 -1 0 0 0 cm ... Tm ... TJ ET`, which every reader applies; geometry is
taken from the CTM at each show, so nothing measured moves. After a show it is
refused. Such a stamp is read-only (its CTM is not diagonal).

A replacement's right ink edge may exceed the source's by 1e-6, the same
allowance as the advance: the scan and the layout sum a run's widths in
different orders, so an equal-width edit landed at 337.74 against
337.73999999999995 and was refused. The left edge and the kept-kerning path
sum nothing differently and get no allowance.

Untagged pages may retain a bounded integer StructParents index with no
StructTreeRoot. Preserve that unused index; actual MCIDs without a tree remain
refused. Axial shading patterns with bounded type-2 interpolation functions, or a
type-0 sampled function checked and never evaluated, can paint preserved paths; tiling patterns remain refused. Pattern-filled text,
skewed or mirrored text matrices and text under a non-diagonal page CTM stay
read-only, with validated embedded-font
bounds retained for layout collision checks. Its text, positioning and resource
bytes remain unchanged when ordinary text elsewhere on the page is edited.
Painted paths and rectangles are accepted under any affine CTM (only their
points' range is checked, TikZ rotates drawings with `cm`), and a moveto may
start a subpath that draws nothing (TikZ's `m m ... h m S`) as long as the path
draws a segment. Clips under a non-diagonal CTM remain refused. See `textedit/patterns.rs` and
`textedit/preserved_tests.rs`; private-document checks stay in ignored directories.

## Where the page scan lives

The page scan is `inspect_pinning` in `textedit.rs`, which owns the operator dispatch. The state
it carries and each operator's work are in `textedit/inspect.rs`: `Graphics` (what `q` saves and
`Q` restores), `TextObject` (what `BT` resets), `Marked` (marked-content sequences), `Checked`
(the page's validated resources) and `Found` (the result being built). A new construct usually
adds one arm to the dispatch and one method there.

On an untagged page the paragraph detector measures a column through the last
glyph of a run. A trailing cursor move in a `TJ` array can position the next
show across a gutter. That space belongs to neither column.

## LibreOffice 26.2 tables

Measured 2026-10-05 on a three-page Writer export (LibreOffice 26.2.4.2) with one table,
three links and a signature image, every page of which had been refused as *unsupported or
inconsistent tagged text structure*. Six shapes are read since then, each held as tightly as
its neighbours (`tagging.rs`, `tagging/tables.rs`):

- A `TR` whose only attribute is `/O /Layout /Placement /Block`. Any other attribute on a row
  is refused with the containers'.
- A cell's own `/Layout` object beside its `/Table` one: `Placement` (Inline or Block), `Width`
  and `Height` (a number >= 0 or Auto), given once. They are the cell's allocation and not the
  ink of its text.
- A paragraph in a cell under a name the RoleMap makes a text block (`Standard`, a paragraph
  style's name). A standard name keeps its own meaning whatever the RoleMap says of it.
- `TextDecorationType` on a link, a figure, a field or a table (None, Underline, Overline,
  LineThrough). The text it describes is read-only.
- A `Span` in a `Span`. The inner one is a leaf of its own and pinned; any other element in a
  Span is refused.
- A `Figure` in a paragraph goes back to the walk, read-only, like a figure in a figure.

LibreOffice writes a `BBox` on every table. Until 2026-10-05 that made the cells read-only,
so on that document the text beside the table was editable and the table's was not; the next
section is what replaced it.

## Tables that state their bounds

Decided 2026-10-05. A cell's text in a table whose layout attributes carry `/BBox` is offered
for editing, and an edit is accepted only when the stated bounds still enclose the table's
content afterwards. The structure tree, bounds included, is written back as it was; the bounds
are never rewritten or grown. Only a Table is treated this way: a figure's, link's and field's
text is read-only as before, and a list label's `BBox` still pins it.

For a borderless row, the absence of neighboring ink does not establish free space.
When the table box and the declared widths locate the columns of a single row, a
replacement stays in its column. The source ink identifies whether the logical column
is drawn from the left or right edge. If both placements fit, only their intersection is
available. Where the columns cannot be located, each run in a
multi-cell row keeps its original horizontal extent. A cell spanning from an earlier row
also occupies a column here, even when the current row declares only one new cell. The
outer table still bounds vertical movement when a preceding paragraph wraps.

**The rule.** With `B` the stated rectangle (default user space, either corner order) and `I`
the run's own ink in the source, the run is held to `B` widened on each side to `I` where `I`
already reaches past it (`layout::Context::table`, built in `inspect::Found::record`). So:

- a replacement's ink must stay inside that rectangle on all four sides
  (`clipping::contains` in `layout::prepare`, beside the clip's own check);
- along the line the bounds end the room as a clip does (`layout::Axis::ahead`,
  `Room::Table`), so a box the editor opened stops growing there;
- a run an edit pushes along its line is held to its own table's bounds (`layout::reach`),
  whether the edit is in the table or beside it, and so is a line a wrap moves
  (`layout::wrap_room`);
- ink the source already had outside the bounds refuses nothing: the text may not reach past
  them further than it did. A replacement that keeps the source's own positions and stays
  within its ink is not asked at all, exactly as it is not held to a clip the source had.

Ink is measured as the layout measures a replacement's: the font's own vertical extent where it
has outlines, otherwise a quarter em below the baseline to an em above, across the run's
horizontal ink, widened by the join-aware stroke allowance for stroked text. No tolerance of its own was
added. The comparison is exact, and the only allowance in play is the existing 1e-6 on the
source's own advance and right ink edge, which decides whether a replacement at the source's
positions counts as within the source's ink. A line a wrap moves is compared by its hit
rectangle, as for a clip, which is at least as large as its ink, so such a line is refused a
little before its ink would leave the bounds and never after.

A table that states bounds more than once, in an attribute array or through `/C` classes,
keeps its text inside every one of them (`tagging::table_bounds`). A table cannot hold a table,
so the nearest one above the content is the only one.

A change without a layout (the command line's, without `font`) must fit the source's own
advance and ink already, so it never meets the bounds. Refusals: *There is no room for more
text on this line: the table states its bounds, and the text would leave them.* for growth
along the line, and *The table states its bounds, and this text would leave them.* for a
further line, another size, or a line a wrap would move.

A change without a layout to a run that an earlier edit on the same line pushes is refused
with *cannot be moved*: written without a layout, it would stay at its old place under the
pushed text.

Nothing grows a row: a wrapped line needs room inside the bounds below it, and a table whose
last row sits on the bottom of its bounds has none. `tagging/table_tests.rs` holds the
synthetic fixtures (`textedit_bounded_*`); `python3 scripts/mutate_rust.py --only 'bounded
table:'` is the mutation set.

Measured on the Writer export of the section above (its one table states 466.3 x 150.4 pt and
holds ten runs on seven lines, all with outlines): no run's ink crosses the bounds; the nearest ink is
0.100 pt inside on the left, 0.041 pt at the bottom, 5.70 pt at the top and 111.7 pt on the
right, and every run has at least that 111.7 pt to grow into. The page went from 41 offered
runs to 51.

## Lists in paragraph styles of their own

Measured 2026-10-06 on a one-page LibreOffice 26.2 Writer document with a numbered list in a
paragraph style of its own, which had afterwards been through Acrobat's Fill & Sign, and on
the LibreOffice 26.8.0.3 export of `testdata/textedit-producer-list-styles.fodt`, committed
as `src-tauri/src/textedit/tagging/fixtures/libreoffice-list.pdf`. Both were refused as
*unsupported or inconsistent tagged text structure*. Four things stood between such a page
and its text, met in this order; each is held as tightly as its neighbours.

**What LibreOffice writes.** A paragraph in a list is a block of its own inside the body,
under the paragraph style's name, which the RoleMap makes a `P`:

```
L (ListNumbering)
  LI
    Lbl                      one marked-content sequence: the number or the bullet
    LBody
      <style name> -> P      A: Layout, Placement Block, StartIndent, TextIndent, SpaceBefore
        Span (Lang)          where the text's language is not the document's
          MCID ...           one sequence a line, and one more where the font changes
          Span (ActualText)  a hyphen LibreOffice added at a line end, U+00AD
      L                      a sublist, beside the paragraph
```

Bold first words are not a Span: the font changes inside the paragraph's own sequences.

**The paragraph in a body** (`tagging::groups`, `body_holds_one_thing`).

- A child of an `LBody` that is a text block is admitted: `P`, `H`, `H1`-`H6`, or a name that
  is not a standard one and that the RoleMap makes one of those. A standard name keeps its
  own meaning whatever the RoleMap says, as in a cell.
- A body holds **one** paragraph, and then nothing else of its own: no marked content, no
  `Span` or `NonStruct` leaf, no `Link` or `Form`. Sublists may sit beside the paragraph,
  any number of them; each goes back to the walk, as a sublist beside a body's own words
  does. A body with no paragraph is the list every other producer writes and is read as
  before.
- The paragraph is read as a cell's paragraph is. Its attributes are a paragraph's
  (`Placement` Block, the indents and spacing, `TextIndent`, `TextAlign`, `LineHeight`,
  `WritingMode` LrTb; a `BBox` is refused). It holds marked content, `Span` and `NonStruct`
  leaves, a `Span` in a `Span` (pinned: the hyphen above), `Link` and `Form` leaves
  (read-only), and a `Figure`, which goes back to the walk. It holds no block: the
  recursion is `LI` -> `LBody` -> paragraph and ends there.
- What pins a paragraph pins it here: `/Alt`, `/ActualText`, a non-empty `/T`, `TextAlign`
  End or Justify. The same on the body reaches the paragraph inside it. The label is
  neither's and stays as it was.
- **One block.** Every sequence of the item, the label's and the paragraph's and its
  leaves', has the `LI` as its block (`Tags::blocks`), exactly as when the body owns the
  words. A wrap therefore sees the item as it always has: the label on the first line, the
  continuation lines at the hanging position, and a cascade that moves the item whole,
  label with paragraph. This is why a body holds one paragraph: two would be lines of one
  block, and words beside a paragraph would be lines of it. Each item of a sublist is a
  block of its own, below its parent's paragraph.
- Nothing holds an edit inside the item beyond what holds any edit. A list states no bounds.
  A change without a layout fits the source's own advance and ink, so it cannot reach the
  label, the next item or the sublist; one with a layout meets them as the other text they
  are, and is refused where it would land on them or moved with them where a wrap may.

Still refused: two paragraphs in one body; a paragraph beside words of the body's own; a
block inside the paragraph; a paragraph in a label; a body child under a name the RoleMap
maps to anything but a text block, or does not map; aliases for the list roles themselves.

**What Acrobat's Fill & Sign adds** (`inspect::FILL_SIGN`, `forms.rs`). A signature picture
put on a page with Fill & Sign is appended to the content as
`/ADBE_FillSign BMC Q q ... /Fm0 Do Q EMC`: a form holding a form holding a form that draws
the picture, each with an `/ADBE_FillSign` dictionary of `/Type /FillSignData`, the
innermost with the box `[0 1 1 0]`.

- `/ADBE_FillSign BMC ... EMC` is accepted outside a text object, on a tagged page and an
  untagged one. It names no structure element and has no properties. Nothing may open
  inside it. Text shown inside is read-only, as text appended to a tagged page without marks
  is, and its paths, images and forms pass the ordinary checks. A sequence left open is
  refused. No other tag is admitted this way: any other `BMC` without an MCID is still
  *marked content without MCID must be an Artifact*.
- A preserved form may carry `/ADBE_FillSign`, a dictionary whose `/Type` is
  `/FillSignData`. It is private data like `/PieceInfo` and is carried unchanged.
- A form's `/BBox` may name either pair of opposite corners (ISO 32000-1 7.9.5), as an
  element's may. It is normalised before its matrix is applied; a box with no area is still
  refused.

**A character the body font cannot write** (`mapping::parse_keeping`, `fonts::embedded`,
`fonts::kept_ink`). LibreOffice embeds each font as a symbolic TrueType subset with a map of
its own, and the simple TrueType path writes ASCII and the en dash and nothing else. Until
2026-10-06 one code outside that repertoire refused the whole map, and the font's text was
then read-only through `fonts::read_only`: a footer whose separators are bullets, set in
the body font, cost a page every word in that font (the measured document offered 18 runs
where it now offers 83). Such a code is now *kept*:

- the map may name, for a code, one character that is not a control and is outside the
  repertoire. The code gets no slot, so it is never offered and never written. A sequence,
  a surrogate and a control character are refused as before, and so is a code named twice,
  kept or not. Two codes may show the same kept character;
- the kept code's glyph is measured as an offered one is: the program's glyph for the code,
  its advance within one unit of the PDF width, its ink within an offered glyph's limits
  (a quarter em past the advance either side, half an em below the baseline, one em above)
  or proved blank. Its ink joins the font's vertical extent;
- a run that shows a kept code reads `fonts::OPAQUE` there and is read-only, its bytes
  written back as they were; the other runs in the font are edited;
- a kept code that cannot be measured that way refuses the font, which then falls back to
  `fonts::read_only` exactly as before. Keeping a code never makes a page worse than it was.

Only this path keeps codes. The CFF and WinAnsi maps prove their repertoire by glyph name
and still refuse a character outside it.

**What stays read-only on such a page.** The bullets of a bulleted list (a kept code, or a
symbol font whose map names a private-use character); the hyphens LibreOffice adds at line
ends, so a shorter word before one leaves a gap before the hyphen; a justified paragraph;
the header and the footer, which are artifacts or elements nothing reaches; what Fill & Sign
added. A centred line is edited about its centre and needs a layout (*Centred lines*).
Read-only is not the same as fixed in place: the first three move down with a wrap above
them, as the next part says.

**What moves with a wrap on such a page** (`layout::wrap::carried`, `Inspection::held`,
`layout::PAGE_CLIP`; measured 2026-10-06). Until then no full line of such a page took one
more word. Two things refused it, the second found only once the first was gone:

- *The line never reached the page.* The page's content is drawn under a clip of the
  sheet's size less a rounding (`0 0.028 594.964 841.975 re W* n` on a sheet 594.992 wide),
  so every line ended 0.028 pt before the page's edge, at a clip, and a line a clip ends
  does not wrap. A clip that close to the edge is now the edge (*Along the line* above).
- *What is below could not move.* A wrap moved only text the writer may rewrite, and on
  this page the text below a list item is partly not that. It now moves with its line or
  its block, **position only**: the show's own operator is drawn from a `Tm` at the new
  place, and the line matrix and the cursor are put back for what follows
  (`wrap::drawn`, the writer a moved editable line has always used). That holds whatever
  positioned the show: `Td`, `TD`, `T*`, `Tm`, or the cursor of the show before it, since
  the scan records where each show is drawn and each is moved on its own. A kerned `TJ`
  keeps its array; a leading number, which says where the run starts, is dropped because
  the `Tm` already says it.

What moves so:

- text the tags keep read-only and that a block owns: a paragraph or a Span pinned by
  `/Alt`, `/ActualText`, `/T` or its alignment (the hyphen LibreOffice adds at a line end,
  a justified paragraph), and the words of a `Link` leaf, whose rectangle moves with them
  when it lies around them (*Links over lines a wrap moves*) and refuses the wrap when it
  lies only partly over the lines that move;
- a run with a glyph the editor cannot write (a bullet as a kept code, or in a font that
  is read-only as a whole), on a tagged page and on one whose blocks are read off its
  lines;
- a show inside an inline ActualText span, moved **inside its span**: the position is
  written between the span's `BDC` and `EMC`, and the ActualText still describes what is
  shown. Until 2026-10-06 such a block refused every wrap above it.

What does not move, and refuses a wrap that would land on it or leave it behind, in the
words it always had (*its lines would move onto what is below it*; *part of it below cannot
be moved*): an artifact (a header, a footer) and anything no element owns; read-only text
that is where it is for a reason the scan does not read, which is text in a layer, turned
or reflected, under a turned clip, drawing back over itself, painted with a pattern (a
pattern is anchored to the page, so the same glyphs lower down would show another part of
it), placed artwork and what Fill & Sign added; a show under a compound clip; a spacer in
an ActualText span, whose grammar admits one position and one show; a table row that would
leave the bounds its table states (*The table states its bounds, and this text would leave
them*). Everything that moves is held to the page, to the clip in force over it and to its
table's bounds exactly as an editable line is, and text that stays in the middle of a
read-only line that moves refuses the wrap by name.

A read-only block is offered to the wrap like any block, and a wrap that is refused with
every block that can move offered is tried once more with only the blocks the writer may
rewrite: on the public sample 46 wraps had been accepted with a read-only block left where
it was, and moving it was refused for text beside it (`layout::prepare`, `plain`).

Read-only text moves **down with a line, never along one**. A run after the edit on the
edited line flows onto the edit's new lines only where the writer may rewrite it, so a line
that ends at an added hyphen takes no more words (*other text follows it*, or *the text
after it cannot be moved* once the line's own text has been pushed up to the hyphen): the
hyphen would have to stay at a line end, and the flow does not know one.

An item of one line has no second line to read the hanging position from, and its left edge
is its label's. Its new lines start under its words, the first text after the label
(`Inspection::labels`, the shows of an `Lbl`).

A block of one line has shown no measure of its own, so it wraps at the one the page shows
(`wrap::borrowed`): the furthest any line reaches in the page's other tagged blocks of
several lines, set in the run's direction. Only a block its producer broke counts, since a
line an earlier edit grew into the margin is no measure. The room the line has still holds
the answer, so this narrows a wrap and never widens one. A line that already reaches past
that measure keeps the room it had, and so does a page with no paragraph of several lines:
there the first line reaches the edge of the sheet as before
(`textedit_a_one_line_item_wraps_at_the_measure_of_the_paragraphs_beside_it`).
Its pitch is borrowed the same way (`wrap::borrowed_pitch`): the least distance between
two lines of the nearest other tagged block that has two, among text of the run's own
size, inside `PITCH_EM`. The editor's own 1.25 em stays for a page that shows none.

A line need not be full to the page to wrap. Words that take it past its paragraph's
measure and not as far as the sheet's edge wrap at the measure as well (`grown` in
`layout::prepare`), where before they were set on, through the right margin. Four limits,
each with a test: nothing after the run on its line, which a push moves along the line; the
page is what ends the line's room, since beside a column a line may take its share of the
gutter (`GUTTER_SHARE`); a tagged page, since blocks read off the lines do not state a
measure; and a box the editor opened, not one the reader asked to wrap within. Words that
stay within the measure keep the run's own items and are not laid out afresh. Where the
wrap cannot be planned or made, the words stay on their line as they did: only a line the
page has filled is refused for what a wrap cannot do
(`textedit_a_line_grown_past_its_measure_wraps_there_or_stays`).

A line that may break is broken where its ink fits, not only its advance
(`layout::line_breaks` is given the larger of the two when the shape wraps). The lines
were already held to their ink afterwards, so a last glyph reaching a tenth of a point
past its advance refused a wrap that one word fewer on the line would have made
(`textedit_a_wrapped_line_breaks_before_a_glyph_whose_ink_leaves_the_box`). One line has
nowhere to break and is measured by its advance as before. Ordinary wrap opportunities exclude no-break spaces (U+00A0), figure spaces (U+2007) and narrow no-break spaces (U+202F). A word too wide for a whole line still uses the character fallback.

A horizontal push leaves a partly clipped neighbour in place because moving it can expose previously hidden letters. A drawing overlapping the word being pushed, including a short underline, limits its travel.

A wrap that moves a clipped neighbour uses its full ink bounds before applying the destination clip. The pending hit target therefore includes ink newly visible at the destination. To recognize a column, layout counts baselines perpendicular to the text direction in display space, including vertical text.

**Not done.** A kept code whose glyph is a composite of an empty glyph is not proved blank,
and still costs the font: Liberation Sans draws its no-break space that way. A list item of
two paragraphs is refused, and with it every page of its document, since the structure
tree is read whole. Neither was in the measured document. A line that ends at an added
hyphen does not wrap.

On the measured document the page went from refused to 108 of its 125 shown strings offered
(83 runs), and the other 17 are read-only for the reasons above. That document also shows
each of its 24 no-break spaces as one glyph inside an inline `/Span` whose ActualText is
U+00A0; those pass the ActualText rules there already were. `tagging/list_body_tests.rs`
holds the synthetic shapes, `tagging/libreoffice_tests.rs` the committed export,
`forms/tests.rs` and `fonts/tests.rs` the Fill & Sign and kept-code cases,
`textedit/carried_tests.rs` what a wrap carries;
`python3 scripts/mutate_rust.py --only 'list paragraph:' --only 'fill and sign:' --only
'kept code:' --only 'carried:' --only 'page clip:' --only 'item:'` is the mutation set, and
`scripts/text_list_check.py` edits the export and reads it back with pypdf, PDFium and
PDFKit, and its three wraps with pdfplumber as well (`docs/VERIFICATION.md`, *A LibreOffice
list in paragraph styles of its own* and *A wrap on a LibreOffice page*).

## PowerPoint for Microsoft 365

Measured on the unchanged EC consumer factsheet (`testdata/textedit-public-corpus.json`),
2026-09-30; `BUILD.md` *PowerPoint factsheet* has the round trips. Every shape below was
found by walking the refusals of that one document with scratch-only bypasses, and each
has a synthetic test and a `pptx:` mutation. `testdata/make_textedit_pptx.py` draws all of
them on one original page.

- **A cell's text box.** PowerPoint wraps each table cell's paragraphs in `Textbox`, which
  its RoleMap maps to `Sect`: `TD > Textbox > P`. A child of a TD or TH whose role is a
  grouping element is lifted into the cell, one level only, when it is a bare wrapper: no
  `/A`, at least one child, and only elements as children, never marked content of its
  own. Its own pins (alternate text) reach what it holds. The cell stays the block a wrap
  cannot move out of (`tagging::groups`).
- **A link's words.** PowerPoint tags them as a `Span` inside the `Link`, and may name the
  annotation through an `OBJR` that is itself an indirect object. Only a Link may hold
  such a Span; it must hold marked content and nothing else, its parent-tree slot names
  the Span, and its text is pinned like any link text. The indirect OBJR is resolved and
  held to the ordinary ownership rules.
- **Element bounds.** A layout `/BBox` may name either pair of opposite corners (ISO 32000-1
  7.9.5; InDesign writes its top first, the Logitech guide). It must still be four numbers,
  and it still pins what it describes, or for a table holds its cells' text inside it.
- **The page clip.** `m l l l W* n`, with no closing segment: clipping closes the subpath
  (ISO 32000-1 8.5.3.3), and such an implicit close is accepted only when `W`/`W*`
  follows at once. PowerPoint's corners are off the axis by float noise, up to 0.0002 pt.
  Corners, and an explicit closing `l`, within `clipping::NEAR` (0.001 unscaled user
  units) of the axis are taken as the rectangle each edge's innermost point bounds,
  which the true path contains, and only when that rectangle is the one subpath, since a
  hole's inner rectangle would understate it.
- **A turned picture's clip.** `m l l l [l] [h] W|W* n` around one strictly convex
  quadrilateral that is not a rectangle (`clipping::quadrilateral`), under a diagonal CTM,
  every corner in range. The axis-aligned clip model cannot hold it, so text drawn under
  it keeps its bytes and is read-only for the rest of its graphics-state scope; the clip is
  kept. The factsheet's one such scope, on page 3, holds an image and no text, so this
  costs nothing there; containment against the polygon would be the next step if one did.
- **Gradients.** Every PowerPoint gradient is an axial shading whose `/Function` is a type 0
  sampled stream (ISO 32000-1 7.10.2): 512 eight-bit RGB samples, Flate. It is checked and
  never evaluated: exactly the keys of Table 38/39 and the stream's own, one input over
  `[0 1]`, 1 to 4,096 samples, a standard sample width, `Order` 1 or 3, `Range` and `Decode`
  with two numbers per colour component (Range ordered), a two-number `Encode`, no decode
  parameters, and exactly `ceil(size x components x bits / 8)` decoded bytes.
- **Matted soft masks.** `/Matte` (ISO 32000-1 11.6.5.3) is accepted on a soft mask only,
  with one number in `[0, 1]` per colour component of the image it belongs to, and not
  when that image is indexed. It is kept, never applied.
- **A Span's ActualText.** PowerPoint sets ActualText on every Span of a paragraph, equal to
  the words it paints or to them with the word's space at one end. Such a Span is no
  longer pinned by it when nothing else pins it (no `/Alt`, no non-empty `/T`, nothing
  inherited) and it holds exactly one marked-content sequence. The scan then keeps it
  editable only where every show of the Span is plain text in exactly one run, the run
  holds nothing else, no inline ActualText span sits inside it, and the rule below holds.
  A trailing `TJ` that only restores the cursor after a layout edit draws no glyphs, so
  the scanner excludes it from ownership, along with the empty text shows left by a
  grouped edit. The first empty show stays editable after deletion.
  Anywhere else the page is scanned again with that Span pinned (`textedit::inspect`,
  `Tags::pin`), which is exactly the old behaviour.

  **The rule** (`actual::Edges`): with `A` the ActualText decoded as a PDF text string and
  `R` the run's text, strip leading and trailing U+0020 (and nothing else) from both; the
  two cores must be equal. Both empty is a match: that is what a deletion leaves. For a
  replacement `R'`, the new ActualText is `R'` with each end's run of spaces changed by the
  difference the source had at that end (`A`'s count minus `R`'s), floored at zero. Text consisting
  entirely of spaces has one trailing separator run. Retyping a deleted word preserves that
  separator once. The updated text is written in the same save, UTF-16BE with a
  BOM, into the Span's own dictionary (`commit_batch`, beside moved link rectangles), so
  undo, redo and reopening need nothing of their own: the journal holds replacements and
  the save rebuilds from the source. A replacement that wraps is refused, as for an inline
  span. `verify` and redaction are untouched: redaction refuses pending text edits.

  The growth and blocks probes restore a rewritten Span after each trial, as they restore
  the links a wrap moves; without it the next trial met the new ActualText and found the
  Span pinned.


## Centred lines

A run whose nearest declared `TextAlign` is `Center` is editable when it is the
whole of its line. `TextAlign` is inherited, so the element that claims the
marked content is asked first and then each parent; an element's own attributes
are read before its classes (`tagging::centred`). A centred run with other
non-blank text on its line, editable or read-only, stays read-only
(`textedit/centred.rs`), because moving one run of a shared line moves the others.

The writer lays the replacement out as it would any other, then again with its
start moved back by half the change in width (`layout::prepare`, the `back`
argument of `lay_out`). Both widths are measured as drawn (`layout::as_drawn`):
the line's own advance, kerns and tracking included, less trailing spaces and
cursor movement after the final glyph, or its ink where that reaches further. The source is measured
from its own advance, not laid out afresh, so a kerned or tracked line set
again unchanged does not move. The moved
line is held to the page, the clip and the other text like any other line.
Refused: an edit with no layout, which would be written at the run's origin; a
wrapped or multi-line replacement; a replacement with no room to stay centred.
`End` and `Justify` still pin. `tagging/centred_tests.rs` covers the rule;
`python3 scripts/mutate_rust.py --only 'centred:'` is its mutation set.

## Letters beyond a simple font's slots

Added 2026-12-24. A simple TrueType font's characters are kept in 256 metric slots numbered by
Latin-1 and WinAnsi's punctuation, so a MacRoman font was read for its ASCII codes only and refused
the page for any other, and a symbolic subset's ğ was a glyph to keep away from. macOS (Quartz: *Save
as PDF*, Pages, TextEdit) writes one face as exactly those two subsets: MacRoman for what that
encoding has, and a symbolic one with a ToUnicode map for the rest.

A font that shows such a letter is now read by Unicode value (`fonts::lettered`, the metrics a Type 3
font has), with its codes, widths and ink limits as they were. That is:

- a MacRoman font with a glyph of non-zero width beyond ASCII. The code names its character by
  `encoding::MACROMAN_HIGH`, and the glyph is the Macintosh cmap's; where the program has a Unicode
  cmap too, that one has to agree. The sixteen codes that mean something else, or nothing, in PDF's
  own MacRomanEncoding (Table 115, and 0xDB) are measured and stay read-only;
- a symbolic subset whose ToUnicode map names a letter that has no slot. A bullet or an arrow there
  stays a glyph that makes its run read-only.

A font with neither is read exactly as before. A `TJ` that ends up to half a thousandth of an em
behind its last string (`SETTLED_EM`) no longer counts as drawing back over itself: Quartz ends many
of its arrays with 0.2. `fonts/quartz_tests.rs` builds both subsets from the bundled font.

## Lines in pieces

Added 2026-12-24. Word writes a justified line as up to forty text objects of one to four letters,
each with its own marked content, clip, size and horizontal scale, and sets the letters its WinAnsi
subset does not hold (ğ, ş, ı, İ) in a second, Identity-H subset of the same face. Quartz changes
subset the same way inside one text object. Every show was a run, so a reader could type over three
letters at a time, in three letters' room.

`textedit/joined.rs` runs after `grouping` and offers such a line as one `Run` at its first show,
with the other shows as that show's group. Its text is the pieces' with the spaces their gaps read
as; its size and font are those most of its characters are set in; its horizontal scale is the one
that makes the line as wide as the pieces were together. Nothing is rewritten until the line is
edited. Then the first show draws all of it and the others are emptied where they stand, so every
marked-content sequence, clip and later cursor position is what it was.

Two neighbouring pieces are one line when all of this holds:

- their baselines agree to 0.06 em, and the gap between them is at most 0.6 em (`GAP_EM`), or 1 em
  where the page shows spaces in it (`BLANK_EM`). A gap over 0.18 em reads as a space;
- their fonts are one face: the same `BaseFont` once the subset tag and `-Identity-H` are off it, so
  a bold word is a run of its own;
- the piece's size is within 18% of the mean of the line's characters (`SIZE_RATIO`). A superscript
  is further off, in size and in baseline;
- they are painted alike: rendering mode, fill, stroke, width and alpha, a gray equal to its RGB;
- they have the same clip to half a point, and the same block of the structure tree;
- nothing but paths is drawn between them, no rule separates them as a cell's edge does, and no path
  covers the letters. A rule under the line is no obstacle.

A piece of one or two letters in another style is taken into the word it is in when none of its
letters is in WinAnsi (`ODD`): Word sets a bold word's `ı` in the regular face when the bold subset
lacks it. A space shown after such a letter that the next piece is set back over (`STRAY`) is left
out of the text.

On a page the strict reader takes, or an untagged one, a run per word was editable before, so there a
line is joined only when its words are broken: once where the font changes to another subset, or in
three places in one font (`BROKEN`).

Word sets the letters of a line closer than their widths and clips the line where it ended, so the
line's own words set afresh can be wider than their clip, and a changed letter was refused for its
room. Where every other writer has refused, a joined line in a box nobody sized is set with its
letters closer, by what the room asks for and at most 0.025 em (`CLOSER`, `Edit::tightened`; added
2026-12-25).

An edit without a layout is given the line's own box and font, and has to fit it. Text with
ActualText, a compound clip or centred alignment is never joined. `joined_tests.rs` builds its pages
in the test.

## Find and replace

Added 2026-12-25. `findreplace.rs` turns the hits of the search into ordinary replacements, for the
find bar (`text_replace_found`) and for `tpdf edit` (`find_replace`).

- **The search determines which hits to replace.** The window sends the ones it
  shows, by page and character, so *Replace* changes the match shown and a search confined to a
  selection replaces within it.
- **A hit belongs to the run whose box its letters' centres are in.** PDFium's text and a run's text
  can differ in their spaces, so the place in the run is counted, not measured: the third hit on the
  page that lies in a run is the third the same query has in the run's text. A run with another
  number of hits than the page shows in it is left alone.
- **A line is changed once, with all its hits**, since a run's operator and revision hold for one
  change. A line with a pending change keeps that change's box and font; any other gets the box its
  editor opens with, in automatic mode.
- **Only whole letters are replaced.** The search folds case, so `i` matches the first half of `İ`,
  which folds to an i and a dot. Such a hit is counted and left (`Prepared::is_all_of`). `ı` and `i`
  are different letters to the search, and `I` is an `i`.
- **Each change is checked alone, then all of a page together**, as the worker would for a preview.
  A page that refuses them together is halved until what fits is found, so a line with no room costs
  only itself. The journal takes them as one step (`replace_texts`).
- A regular expression is refused: what `$1` should mean is a feature of its own.

The window cancels a pending Replace all if another search supersedes it. Equally close
overlapping runs and visible letters outside every run make a hit ambiguous and leave it
unchanged. Count the resulting Unicode scalars before constructing a draft. Checking only
after assembly would allocate the replacement once per hit before rejecting an oversized line.

`tabs_check.py --phase find-replace` runs both in the window: the whole document, and only the
selected second match, which is read back from a saved copy and undone in the original. An undo
releases a search confined to a selection, because the old range no longer fits the text; the
words have to be searched again.

## Unusual spacing

A run whose spacing cannot be edited stays in place. The scan measures it without the spacing,
accounts for each character and word step in the cursor and widens the protected bounds.
Other lines remain editable. A page left with no editable text keeps its spacing refusal.
