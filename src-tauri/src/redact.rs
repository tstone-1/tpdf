//! Removing content from a page, rather than drawing over it.
//!
//! `docs/PLAN.md` §6's first rule: a redaction removes content, and an
//! implementation that leaves the bytes recoverable is a defect. This module is
//! the primitive that makes that literally true for text --- the instruction
//! that drew the glyphs is deleted from the content stream, so there is nothing
//! left to uncover.
//!
//! ## Route B, and why the destructive one is the shipped one
//!
//! §6 names two routes. **A** splits a text-showing operator at glyph
//! boundaries and re-emits the survivors with their original codes; **B**
//! removes the whole operation containing any redacted glyph. B eats
//! neighbouring words on the same line, which is visibly destructive and is
//! exactly why it is safe: there is no re-encoding step to get wrong. Spike 0.3
//! proved A is feasible and §6 keeps B as the shipped behaviour until a hostile
//! corpus proves A's fidelity. This is B.
//!
//! ## The correspondence this rests on, and the guard that makes it honest
//!
//! PDFium enumerates a page's *objects* and gives each a bounding box; `lopdf`
//! decodes the same page's *content stream* into operators. Nothing connects
//! them but order: the nth text object is assumed to be the nth show operator.
//! Spike 0.3 measured that holding 4:4 on all four of its fixtures and said
//! plainly it is not guaranteed --- a `TJ` split across objects, or a Form
//! XObject contributing objects from another stream, breaks it. So does a show
//! operator that draws nothing, which PDFium makes no object of:
//! [`makes_text_object`] is which operators are counted.
//!
//! So [`remove_shows`] takes the count the caller saw from PDFium and **refuses**
//! when it disagrees with the operators found. Addressing the wrong operator
//! deletes the wrong words while reporting success, which is the plausible wrong
//! answer this whole subsystem exists to prevent. A refusal is a redaction that
//! did not happen; a mis-addressed removal is one that says it happened.
//!
//! ## What it takes, and what it reports instead of taking
//!
//! Text is taken whole or cut ([`remove_shows`], `glyph_cut`); a picture
//! ([`remove_images`]) and a vector path ([`remove_paths`], [`take_paths`],
//! which cuts a path at a region's edge) go too, on the page and inside its
//! Form XObjects. What stays is **reported as unhandled**: a shading, an object
//! PDFium calls unsupported, a path whose clip or position cannot be placed,
//! and a picture or form the document draws more than once, which taking here
//! would leave everywhere else ([`leave_shared`]). §6's deny-by-default rule
//! says an object this does not take is a verification failure, not a shrug. A
//! caller that applied [`Plan::shows`] and ignored [`Plan::unhandled`] would
//! produce a file with the words gone and the picture of the words still in it.
//! [`Plan::is_complete`] is the one question worth asking before acting.
//!
//! ## The words are also beside the glyphs
//!
//! Deleting the show operator takes the *drawing* away. It does not take the
//! words away, because a tagged document writes them a second time into the
//! marked-content span around them --- `/ActualText` is what a screen reader
//! speaks, and spike 0.3 measured it surviving a surgical removal on
//! `text-marked.pdf` while every pixel-based check passed. `docs/PLAN.md` §6
//! calls that a *carrier* and lists a table of them.
//!
//! [`clear_shadow_text`] clears the ones in the content stream this module is
//! already rewriting: the property list of every span a removal fell inside.
//! [`clear_struct_shadow_text`] clears the same keys where they hang off a
//! **structure element** in `/StructTreeRoot`, reached by `/MCID` through the
//! parent tree. The carriers outside the page's content are decided here and
//! taken by the writer: an annotation over a region ([`covered_annots`],
//! [`take_inline_annots`]), a form field whose answer was under one
//! ([`covered_fields`]), an outline entry naming what went
//! ([`covered_outline`]); `save::apply_redactions` also takes `/Info`, the XMP
//! packet and the page's thumbnail. What none of it reaches is reported by
//! `verify::scan` rather than passed.

use std::collections::HashSet;

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId};

// Every module this one reaches, named here rather than in the body, so the
// top of the file is the whole of its coupling (`save_outside.rs`'s header).
use crate::{
    annots, docmodel, edits, fields, forms, ocr_gate, pagetree, pathcut, sweep, text, verify,
};

/// The page-object vocabulary, re-exported from where the objects are read.
///
/// [`crate::objects`] enumerates a page through PDFium and builds these;
/// everything below decides what a region covers, with no library loaded and
/// no document open. The types sit beside the code that produces them so that
/// module does not have to import from this one --- but they are re-exported
/// here because a redaction *is* what they are for, and `redact-probe` and
/// `redact-apply-probe` name `redact::Rect` and `redact::PageObject`.
pub use crate::objects::{contains, overlaps, FormObject, FormOther, FormText, PageObject, Rect};

/// Ceiling on a decoded content stream: [`crate::encoding::MAX_DECODE`], by name.
///
/// `AGENTS.md` requires every `lopdf` decode to be bounded, and a content stream
/// is attacker-chosen like everything else in the file. The name stays because
/// the content writers import it from here; the value is the one bound every
/// scan uses, so a second literal cannot drift from it.
pub const MAX_CONTENT_BYTES: usize = crate::encoding::MAX_DECODE;

/// What removing a region from one page would take, and what it would miss.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// Ordinals among the page's **text objects**, ascending.
    ///
    /// The same ordinals [`remove_shows`] addresses show operators by. Ascending
    /// because that is how a reader checks them; removal walks them backwards,
    /// which is that function's business rather than this type's.
    pub shows: Vec<usize>,
    /// Objects overlapping the region that this cannot remove.
    ///
    /// Non-empty means the region is **not** redactable by this module, and a
    /// caller that acts anyway ships a page whose words are gone and whose
    /// picture of those words is not.
    pub unhandled: Vec<Unhandled>,
    /// Ordinals among the page's **image objects**, ascending.
    ///
    /// The same ordinals [`remove_images`] addresses `Do` operations by, counted
    /// the way [`shows`](Self::shows) counts show operators.
    ///
    /// **Whole images, and that is a decision rather than a limitation.** An
    /// image cannot be partly removed without decoding and re-encoding it, so
    /// the choice is all of it or none of it --- and none of it means a region
    /// dragged over a face leaves the face. It is route B's posture one level up:
    /// removing part of a line means removing the operation that drew it, and
    /// removing part of a picture means removing the picture.
    ///
    /// The cost is a page whose background image goes because a reader redacted
    /// one line over it. Measured on 41 real documents: 35 of 930 placed images
    /// cover more than half their sheet, so that is 3.8% of images, and the panel
    /// says how many pictures a region takes before anything is written.
    pub images: Vec<usize>,
    /// Text inside a Form XObject that the region covers.
    ///
    /// `(form position in the page's object list, ordinal inside that form)`,
    /// ascending by form and then by ordinal. Separate from [`shows`](Self::shows)
    /// because they address different content streams: a page ordinal names a
    /// show operator in the page's own content, and one of these names a show
    /// operator in the form's. Merging them into one list would give
    /// `remove_shows` a number it could not tell apart from its own.
    pub form_shows: Vec<(usize, usize)>,
    /// Ordinals among the page's **path objects**, ascending.
    ///
    /// The same ordinals [`remove_paths`] addresses painted paths by.
    ///
    /// **Only a path the region holds all of.** A picture is taken whole when a
    /// region touches it; a path is not, and the difference is a measurement:
    /// 49,521 of 154,095 realistic regions touch a path, almost always a rule
    /// or a border that runs on past the region, and taking those would strip
    /// the lines from every table a reader redacts one cell of. A path that
    /// reaches beyond the region stays in [`unhandled`](Self::unhandled), as
    /// every path did before 2026-10-03.
    pub paths: Vec<usize>,
    /// Ordinals among the page's path objects, ascending: the straight
    /// drawings that cross the region's edge and are cut there.
    ///
    /// Filled by [`cut_crossing`], never by [`covered`]: whether a path can be
    /// split exactly is a fact about its operators, which PDFium's bounds do
    /// not say. A path listed here is not in [`unhandled`](Self::unhandled).
    pub cuts: Vec<usize>,
    /// Pictures inside a Form XObject that the region touches.
    ///
    /// `(form position in the page's object list, ordinal among that form's
    /// pictures)`, as [`form_shows`](Self::form_shows) addresses a form's text.
    /// Taken whole, for the reason [`images`](Self::images) gives.
    pub form_images: Vec<(usize, usize)>,
    /// Drawings inside a Form XObject that the removal deletes whole: `(form
    /// position, ordinal among that form's painted paths)`.
    ///
    /// [`paths`](Self::paths) one level down. Filled by
    /// [`settle_form_paths`], never by [`covered`], which cannot see whether a
    /// path also sets the clip.
    pub form_paths: Vec<(usize, usize)>,
    /// Drawings inside a Form XObject cut at the region's edge, addressed as
    /// [`form_paths`](Self::form_paths) are. [`cuts`](Self::cuts) one level
    /// down.
    pub form_cuts: Vec<(usize, usize)>,
    /// Shows a region takes part of, and which part. Empty until
    /// [`cut_within`] has looked at [`shows`](Self::shows): [`covered`] knows
    /// an object's box and not its glyphs.
    pub show_cuts: Vec<ShowCut>,
    /// Drawings inside a Form XObject the region touches, not yet looked at:
    /// `(form position, ordinal, whether the region holds all of it)`.
    ///
    /// [`covered`] puts each here **and** in [`unhandled`](Self::unhandled),
    /// so a plan nobody settles reports every one. [`settle_form_paths`]
    /// empties this and takes out of `unhandled` the ones it could place.
    pub form_crossing: Vec<(usize, usize, bool)>,
    /// Pictures the removal takes **off this page** and cannot take out of
    /// the file, because the document draws them elsewhere too.
    ///
    /// Each is also in [`images`](Self::images) or
    /// [`form_images`](Self::form_images): its draw here goes. What stays is
    /// the picture's object, which the other draws still need, and the other
    /// draws themselves, which nobody marked. `at` and `drawn` are
    /// [`Unhandled`]'s, and the type is reused for what it already carries;
    /// the difference is the list it is in. A region with one of these is
    /// still complete: nothing it covers on this page is left on this page.
    ///
    /// Until 2026-10-03 such a picture was in [`unhandled`](Self::unhandled)
    /// and stayed where it was, so a logo or a background a document draws on
    /// every page could not be redacted on any of them: 538 of 4,616
    /// word-sized regions on 64 real documents.
    pub shared: Vec<Unhandled>,
}

/// One object a region covers that this cannot remove.
///
/// **The kind and the position rather than a sentence**, which is what this
/// held until 2026-08-26. A refusal wants a sentence and a panel wants the word
/// *image*, and building the sentence first makes the second reader parse the
/// first reader's prose --- the shape that drifts the moment somebody rewords
/// it. One decision, made in [`covered`], rendered by whoever is showing it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Unhandled {
    /// Its position in PDFium's enumeration of the page's objects.
    ///
    /// Carried because a page with three pictures on it otherwise reports the
    /// same thing three times and a reader cannot tell whether that is three
    /// findings or one printed thrice.
    pub at: usize,
    /// What PDFium calls it (`image`, `path`, `shading`, `form`,
    /// `unsupported`), or one of the kinds this module gives a reason of its
    /// own: [`CLIP_PATH`], [`UNPLACED_PATH`], [`UNMEASURED_TEXT`].
    ///
    /// A string for [`PageObject::kind`]'s reason, and for the first five it
    /// is the same string: this is that field, carried through. The review
    /// panel has words for each (`UNHANDLED_KINDS` in `redactlist.ts`), and a
    /// test there holds its list to the kinds defined here and in
    /// `objects.rs`.
    pub kind: String,
    /// How many times the document draws it, when that is why it stays.
    ///
    /// `None` for every object [`covered`] reports on its own, which is the
    /// ordinary case: a path or a shading is unhandled because nothing here
    /// knows how to take it, and there is no number that would explain it
    /// further. `Some(n)` comes from [`leave_shared`] and means the opposite ---
    /// this *is* a kind that can be removed, and it stays because removing the
    /// one drawing the reader marked would leave the other `n - 1` and every
    /// byte of the object behind them.
    ///
    /// A count rather than a sentence, for the type's own reason above: the
    /// refusal and the panel want different prose out of one decision.
    #[serde(default)]
    pub drawn: Option<usize>,
}

impl Unhandled {
    /// What a reader is told about a picture taken off this page that the
    /// document also draws elsewhere. See [`Plan::shared`].
    #[must_use]
    pub fn taken_here(&self) -> String {
        said!(
            "object {at} is a picture this document draws {times} time(s). Placements outside the marked regions remain",
            at = self.at,
            times = self.drawn.unwrap_or(2)
        )
    }

    /// The sentence a refusal says.
    ///
    /// Here rather than at the call site so that every refusal about an object
    /// this cannot remove reads the same way, and so that the panel's shorter
    /// phrasing is a second *rendering* rather than a second decision.
    ///
    /// Two sentences, because there are two reasons an object stays and only
    /// one of them is about tpdf. See [`Unhandled::drawn`].
    #[must_use]
    pub fn sentence(&self) -> String {
        let Unhandled { at, kind, drawn } = self;
        // The drawing kinds first: each stays for a reason of its own, and "only
        // text is removed" is true of neither.
        match (kind.as_str(), drawn) {
            ("path", None) => {
                return said!(
                    "object {at} is a drawing that reaches beyond the region and is not a \
                     straight line or a rectangle that can be cut at its edge, so it was left"
                )
            }
            (CLIP_PATH, None) => {
                return said!(
                    "object {at} is a drawing that also clips what is drawn after it, so it \
                     was left"
                )
            }
            (UNPLACED_PATH, None) => {
                return said!(
                    "object {at} is a drawing inside the region that could not be found in the \
                     page's content by position, so it was left"
                )
            }
            (UNMEASURED_TEXT, None) => {
                return said!(
                    "object {at} is text whose width could not be measured, and the text after \
                     it on its line starts where it ends. Removing it would move that text, so \
                     it was left"
                )
            }
            _ => {}
        }
        let what = said(kind);
        match drawn {
            Some(times) => said!(
                "object {at} is {what} drawn {times} time(s) in this document; \
                 removing it here would leave every other copy, and the object itself, in the \
                 file \u{2014} so it was left"
            ),
            None => {
                said!("object {at} is {what} that overlaps the region and was left in place")
            }
        }
    }
}

/// What a reader is told an object of `kind` is.
///
/// The sentence printed the kind itself until 2026-10-10: "of kind form", "of
/// kind shading", which are this program's words. These are the review
/// panel's, `UNHANDLED_KINDS` in `redactlist.ts`, and `redactlist.test.ts`
/// holds each arm with a kind written out here equal to that table's row. A
/// kind neither names is said as the one thing known of it.
fn said(kind: &str) -> String {
    match kind {
        "image" => said!("a picture"),
        "path" => said!("a drawing"),
        "shading" => said!("a colour gradient"),
        "form" => said!("a reusable block of content"),
        // A drawing whichever of the two reasons it stays for; each has a
        // sentence of its own when it is not a repeated one.
        CLIP_PATH | UNPLACED_PATH => said!("a drawing"),
        _ => said!("something of a kind tpdf cannot read"),
    }
}

/// The kind a path is reported under when it is inside the region and also
/// sets the clip, so taking its operators out would change what is drawn after.
///
/// The review panel does not print this word; it has a phrase for each kind.
pub const CLIP_PATH: &str = "clip-path";

/// The kind a path is reported under when it is inside the region and the
/// page's content could not be matched to PDFium's objects by position.
pub const UNPLACED_PATH: &str = "unplaced-path";

/// The kind a text object is reported under when it would go whole, the text
/// after it starts where its pen stops, and how far its pen moves could not
/// be measured. Taking it would move that text; see [`cut_within`].
pub const UNMEASURED_TEXT: &str = "unmeasured-text";

/// The drawings one region takes from inside the page's Form XObjects.
///
/// One field of [`RegionPlan`] rather than three, because the three travel
/// together and a literal that names none of them should say so in one line.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FormPaths {
    /// Deleted whole: `(form position, ordinal among that form's paths)`.
    /// [`Plan::form_paths`], carried through.
    #[serde(default)]
    pub whole: Vec<(usize, usize)>,
    /// Cut at this region's edge, addressed the same way.
    /// [`Plan::form_cuts`], carried through.
    #[serde(default)]
    pub cuts: Vec<(usize, usize)>,
    /// How many paths PDFium found in each form on the page: `(form position,
    /// count)`, for every form. [`RegionPlan::form_image_objects`] for paths.
    #[serde(default)]
    pub objects: Vec<(usize, usize)>,
}

/// [`FormPaths`] merged over a page's regions, as the writer is handed it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FormPathsPlanned {
    /// Deleted whole, ascending, each once.
    #[serde(default)]
    pub whole: Vec<(usize, usize)>,
    /// A path and one region that crosses it, in the page's own space. A path
    /// two regions cross is listed twice, as `PlannedRedaction::cuts` lists
    /// a page's.
    #[serde(default)]
    pub cuts: Vec<(usize, usize, [f32; 4])>,
    /// [`FormPaths::objects`], from the page's last plan.
    #[serde(default)]
    pub objects: Vec<(usize, usize)>,
}

impl FormPathsPlanned {
    /// How many distinct paths are cut.
    #[must_use]
    pub fn cut_count(&self) -> usize {
        let mut paths: Vec<(usize, usize)> = self
            .cuts
            .iter()
            .map(|(at, ordinal, _)| (*at, *ordinal))
            .collect();
        paths.sort_unstable();
        paths.dedup();
        paths.len()
    }

    /// Whether nothing is asked for.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.whole.is_empty() && self.cuts.is_empty()
    }
}

// `PartialEq` without `Eq`, because `area` is floats. Nothing compares two of
// these for equality outside a test, and an `Eq` on a type holding an `f32` is
// the wrong promise rather than a missing convenience.
/// What removing one region would take, as somebody outside this process reads it.
///
/// [`Plan`] with the ordinals replaced by what they *draw*. A caller across the
/// IPC boundary cannot do anything with an ordinal --- it addresses a show
/// operator in a content stream this process parsed --- and what a reader
/// reviewing a redaction needs is the words and the refusals.
///
/// **`taking` is not the words the region covers**, and the difference is the
/// whole reason this crosses the boundary at all. Route B removes a whole
/// text-showing operation when any of its glyphs is inside the region, so this
/// is at least what the reader selected and commonly the rest of the line. The
/// frontend computes the covered words itself, from geometry it already holds;
/// what it cannot compute is this.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RegionPlan {
    /// Which of the page's text-showing operations the removal would delete.
    ///
    /// [`Plan::shows`], carried through. Meaningless to the frontend, which
    /// reads only how many there are --- and meaningful to the **coordinator**,
    /// which parses the same file with `lopdf` and is what hands them to
    /// [`remove_shows`]. That is the whole reason they cross the boundary
    /// rather than being counted here.
    pub shows: Vec<usize>,
    /// Text-showing operations the removal would take **part** of.
    /// [`Plan::show_cuts`], carried through for [`cut_shows`].
    #[serde(default)]
    pub show_cuts: Vec<ShowCut>,
    /// How many text objects PDFium found on the page this region is on.
    ///
    /// Not about the region at all, and carried anyway: [`remove_shows`] refuses
    /// when this disagrees with the operators `lopdf` finds, and the caller that
    /// applies a plan has no other way to learn it.
    pub text_objects: usize,
    /// Which of the page's images the removal would delete.
    ///
    /// [`Plan::images`], carried through. The frontend reads how many there are
    /// --- taking a whole picture is a consequence a reader has to see before
    /// committing --- and the coordinator hands them to [`remove_images`].
    #[serde(default)]
    pub images: Vec<usize>,
    /// How many image objects PDFium found on the page this region is on.
    ///
    /// [`text_objects`](Self::text_objects) for pictures, carried for the same
    /// reason: [`remove_images`] refuses when it disagrees with the `Do`
    /// operations `lopdf` finds.
    #[serde(default)]
    pub image_objects: usize,
    /// Text inside a Form XObject the region covers, as `(form, ordinal)`.
    ///
    /// [`Plan::form_shows`], carried through, and separate from
    /// [`shows`](Self::shows) for that field's reason: the two name operators in
    /// different content streams.
    #[serde(default)]
    pub form_shows: Vec<(usize, usize)>,
    /// How many text objects each Form XObject on this page holds, by its
    /// position in PDFium's object list.
    ///
    /// [`text_objects`](Self::text_objects) one level down, and carried for the
    /// same reason: `remove_form_shows` refuses when it disagrees with the show
    /// operators `lopdf` finds in that form's stream, and the coordinator has no
    /// other way to learn it. Every form on the page is listed, not only the ones
    /// this region touches --- a plan merges the regions on a page, and a count
    /// that appeared only when some region happened to cover a form would be
    /// missing exactly when another region needed it.
    #[serde(default)]
    pub form_text_objects: Vec<(usize, usize)>,
    /// Pictures inside a form the removal would delete. [`Plan::form_images`],
    /// carried through.
    #[serde(default)]
    pub form_images: Vec<(usize, usize)>,
    /// How many pictures each Form XObject on the page holds, as
    /// [`form_text_objects`](Self::form_text_objects) counts its text and
    /// present for every form for that field's reason.
    #[serde(default)]
    pub form_image_objects: Vec<(usize, usize)>,
    /// The drawings inside the page's Form XObjects this region takes.
    #[serde(default)]
    pub form_paths: FormPaths,
    /// Pictures taken off this page that the document draws elsewhere too.
    /// [`Plan::shared`], carried through, for the panel and the report to say.
    #[serde(default)]
    pub shared: Vec<Unhandled>,
    /// Which of the page's paths the removal would delete.
    ///
    /// [`Plan::paths`], carried through. The frontend reads how many there are
    /// and the coordinator hands them to [`remove_paths`].
    #[serde(default)]
    pub paths: Vec<usize>,
    /// How many path objects PDFium found on the page this region is on.
    ///
    /// [`text_objects`](Self::text_objects) for paths, carried for the same
    /// reason: [`remove_paths`] refuses when it disagrees with the paths
    /// `lopdf` finds painted.
    #[serde(default)]
    pub path_objects: usize,
    /// Which of the page's paths the removal would cut at this region's edge.
    ///
    /// [`Plan::cuts`], carried through. The frontend reads how many there are
    /// and the coordinator hands them, with [`area`](Self::area), to
    /// [`take_paths`].
    #[serde(default)]
    pub cuts: Vec<usize>,
    /// The region itself, in the page's own absolute space.
    ///
    /// **Carried because the writer cannot work it out**, and a second attempt
    /// at it would be a second geometry to disagree with this one. The reader
    /// drew a rectangle on a displayed page; turning that into page coordinates
    /// needs the page's `/Rotate` and its crop box, which is `render`'s
    /// `crop_from_display` and is where the one mapping lives.
    ///
    /// Measured on `links-cropped.pdf` rather than assumed, because the two
    /// spellings look alike: `FPDFPageObj_GetBounds` answers in the page's
    /// **absolute** space, media-box origin --- the same space an annotation's
    /// `/Rect` is in --- while `FPDF_GetPageWidthF` answers the **crop** box's
    /// size. A page object drawn at y 722 under `/CropBox [50 50 545 742]` comes
    /// back at 716.98..739.47, not at 672. See `docs/TRAPS.md`.
    pub area: Rect,
    /// What those operations draw, in the page's own object order.
    ///
    /// One string rather than one per operation: a row shows a line and a
    /// caller wanting them apart would be reconstructing the ordinals this type
    /// exists to keep out of the reply.
    pub taking: String,
    /// Every show the removal takes any part of, in full, in the same order.
    ///
    /// The same string as [`taking`](Self::taking) until a show is cut, and
    /// wider from then on: it also holds the words of a cut line that stay.
    /// It is what a carrier of the line is compared with. A bookmark titled
    /// with a heading, or a form answer that repeats a line, restates the
    /// whole line, so asking only about the glyphs that went would keep a
    /// bookmark that still spells them out among the words beside them.
    #[serde(default)]
    pub lines: String,
    /// UTF-8 byte ranges in the touched text that remain on the page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_spans: Vec<(usize, usize)>,
    /// What the region covers that this cannot remove, one sentence each.
    ///
    /// Non-empty means the region is **not** redactable, and the sentences are
    /// what lets a caller say so rather than reporting a number. Deny by
    /// default: `docs/PLAN.md` §6 calls an object the sanitiser does not
    /// understand a verification failure, not a shrug.
    pub unhandled: Vec<Unhandled>,
}

impl RegionPlan {
    /// Whether acting on this removes everything in the region.
    ///
    /// [`Plan::is_complete`] on the far side of the boundary, and deliberately
    /// the same question rather than a field: a caller that reads `unhandled`
    /// itself has to decide what empty means, and the two decisions would drift.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.unhandled.is_empty()
    }
}

impl Plan {
    /// Whether acting on this plan removes everything in the region.
    ///
    /// The question to ask before applying, and the reason [`Plan::unhandled`]
    /// is a list of sentences rather than a count: a caller refusing has to be
    /// able to say *what* it could not remove.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.unhandled.is_empty()
    }
}

/// What a redaction did, and whether it can be proved.
///
/// **Never a bare success**, which is `docs/PLAN.md` §6 step 4 stated as a type:
/// a redaction that cannot be shown clean is a confident lie, and the reasons
/// are what tell a reader whether the next step is OCR, a different tool, or
/// giving up on the file. So `verified` false always arrives with `why`
/// non-empty, and a caller cannot report the first without the second.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// How many regions were removed from.
    pub regions: usize,
    /// How many distinct text-showing operations and image draws went.
    ///
    /// Not the same as `regions`, in either direction: one region can cover
    /// several operations, and two regions on one line cover the same one.
    pub shows: usize,
    /// The source changed on disk since the reader opened it.
    ///
    /// [`crate::save::Copied`]'s field, carried for its reason: a copy written
    /// from a document that is no longer the one on screen is a fact the reader
    /// has to be told rather than a failure.
    pub changed: bool,
    /// Whether the written file could be shown clean.
    pub verified: bool,
    /// Why not, one reason each. Empty exactly when `verified`.
    pub why: Vec<String>,
    /// What a `verified` covers less of than usual, one sentence each.
    ///
    /// Empty unless `verified`: a verdict that is not clean has its reasons in
    /// `why` and nothing here would add to them. Today's one source is
    /// [`ocr_gate::sizing_notes`].
    #[serde(default)]
    pub notes: Vec<String>,
    /// What each reason in `why` asks of the reader, one per reason and in
    /// the same order. The window groups the reasons by it
    /// (`src/lib/redactreview.ts`); the command-line tool does not use it.
    #[serde(default)]
    pub kinds: Vec<ReasonKind>,
}

/// What a reason for *not verified* asks of the reader.
///
/// **Decided where the reason is produced, never read off its sentence**: each
/// reader of a written redaction knows which of the three it is reporting, and a
/// sentence is translated and reworded, so a pattern over it would drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasonKind {
    /// A copy of what was removed was found: the scan's words, a word on a
    /// marked page, a code that still carries it, a word on a page the
    /// image-only copy keeps as a picture.
    Found,
    /// Something drawn as a picture or a drawing was not read or not taken: a
    /// picture nobody read, an object under a region the removal could not
    /// take, the OCR gate's findings. The image-only copy is the step that
    /// handles these.
    Pictures,
    /// Part of the file the check cannot read, or a question it cannot settle:
    /// nothing in the document for the reader to fix.
    Unchecked,
}

/// Which of a page's objects a region covers.
///
/// `objects` is every object PDFium enumerated on the page, in its order.
/// Overlap is the test, not containment: a word half inside the region is a word
/// the reader meant to remove, and route B removes the whole operation anyway.
///
/// **Touching is not overlapping.** Two rectangles sharing only an edge do not
/// intersect, so a region drawn flush against a line of text does not silently
/// eat it. That is the boundary this is most likely to be wrong at, and it has
/// its own check.
#[must_use]
pub fn covered(objects: &[PageObject], forms: &[FormObject], region: Rect) -> Plan {
    let mut plan = Plan::default();
    let mut text_ordinal = 0usize;
    let mut images = 0usize;
    let mut paths = 0usize;
    for (at, object) in objects.iter().enumerate() {
        let is_text = object.kind == "text";
        let ordinal = text_ordinal;
        if is_text {
            text_ordinal += 1;
        }
        // Counted for every image on the page whether or not the region covers
        // it, because the ordinal is a position among the page's images and a
        // counter that only advanced on a hit would name the wrong one.
        let image_ordinal = images;
        if object.kind == "image" {
            images += 1;
        }
        // And for every path, for the same reason.
        let path_ordinal = paths;
        if object.kind == "path" {
            paths += 1;
        }
        // A form whose text this *can* reach is not unhandled, so the decision
        // about it is made below rather than here. Asking `forms` rather than
        // trusting the kind string: a form nothing could be read out of is still
        // a refusal, and the two are told apart by whether it is in that list.
        let inside = (object.kind == "form")
            .then(|| forms.iter().find(|form| form.at == at))
            .flatten();
        if !overlaps(object.bounds, region) {
            continue;
        }
        if is_text {
            plan.shows.push(ordinal);
        } else if object.kind == "image" {
            plan.images.push(image_ordinal);
        } else if object.kind == "path" && contains(region, object.bounds) {
            // All of it is inside, so taking it takes nothing a reader did not
            // mark. One that reaches beyond the region falls through to the
            // last arm and is reported, as before. See [`Plan::paths`].
            plan.paths.push(path_ordinal);
        } else if let Some(form) = inside {
            for (ordinal, text) in form.text.iter().enumerate() {
                if overlaps(text.bounds, region) {
                    plan.form_shows.push((at, ordinal));
                }
            }
            for (ordinal, bounds) in form.images.iter().enumerate() {
                if overlaps(*bounds, region) {
                    plan.form_images.push((at, ordinal));
                }
            }
            // Reported, and listed for `settle_form_paths` to look at. Both,
            // so that a caller that never settles reports every one.
            for (ordinal, bounds) in form.paths.iter().enumerate() {
                if overlaps(*bounds, region) {
                    plan.unhandled.push(Unhandled {
                        at,
                        kind: "path".to_string(),
                        drawn: None,
                    });
                    plan.form_crossing
                        .push((at, ordinal, contains(region, *bounds)));
                }
            }
            // Whatever the descent could not read **and the region covers** is
            // reported, whether or not any of the form's text was covered. Those
            // are two different questions and this asked neither: a region over
            // a form holding a nested form and nothing else takes nothing and
            // must say so, which is why the test is on the child rather than on
            // whether text was also found. The overlap test itself is the one
            // the page level applies, and its absence here refused a region for
            // a picture on the other side of the sheet --- see
            // [`FormObject::unreachable`].
            //
            // `at` is the form's, because that is the object a reader can be
            // told about: a child has no index of its own in the page's list.
            for other in &form.unreachable {
                if overlaps(other.bounds, region) {
                    plan.unhandled.push(Unhandled {
                        at,
                        kind: other.kind.clone(),
                        drawn: None,
                    });
                }
            }
        } else {
            plan.unhandled.push(Unhandled {
                at,
                kind: object.kind.clone(),
                drawn: None,
            });
        }
    }
    plan
}

/// How many times the document draws each of a page's XObjects.
///
/// One entry per image and one per Form XObject, in the order [`covered`]
/// counts them --- so `images[k]` is about the k-th picture on the page and
/// `forms[k]` about the k-th form. `Some(n)` means *drawn n times, which is
/// more than once*.
///
/// **`None` is "drawn once" and "could not be answered" together, and that is
/// the safe direction rather than a shortcut.** An entry goes unanswered when
/// the page's content cannot be read or its counts disagree with PDFium's, and
/// the removal meets the same page with the document in hand: [`remove_images`]
/// refuses on that disagreement, and [`remove_form_shows`],
/// [`remove_form_images`] and [`take_form_paths`] refuse on it and ask
/// [`drawn_more_than_once`] about the form again besides. So an entry this
/// could not fill leaves a refusal standing. Failing the other way ---
/// reporting *shared* whenever nothing could be read --- would leave the object
/// in the file and tell the reader it was a repeat, which is a claim about a
/// document nobody parsed.
///
/// What nothing asks a second time is whether a **picture** is drawn elsewhere.
/// [`remove_images`] takes the marked draw either way and keeps the picture's
/// name while anything else draws through it, so an unanswered entry there
/// costs the reader the finding that the picture stays, and no more.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedDraws {
    /// For each form, in the order `forms` lists them, how many times the
    /// document draws each picture inside it. Empty when nobody asked, which
    /// reads as *drawn once*. [`remove_form_images`] then takes the marked draw
    /// and leaves the picture's bytes to whatever else still names them, as it
    /// would have with the answer; what is lost is the finding.
    pub form_images: Vec<Vec<Option<usize>>>,
    /// Per image on the page, in [`Plan::images`]'s ordinals.
    pub images: Vec<Option<usize>>,
    /// Per Form XObject on the page, in the order `FormObject`s are listed.
    pub forms: Vec<Option<usize>>,
}

impl SharedDraws {
    /// The answer for a page nothing could be read from.
    ///
    /// Named rather than written out at each of the three places that reach it,
    /// so *could not answer* is one decision with the reasoning on the type
    /// above it, and not three lines that agree today.
    #[must_use]
    pub fn unknown(images: usize, forms: usize) -> Self {
        Self {
            images: vec![None; images],
            forms: vec![None; forms],
            form_images: Vec::new(),
        }
    }
}

/// Counts how many times the document draws each XObject one page draws.
///
/// `images` and `forms` are how many of each PDFium enumerated on the page,
/// and are the same correspondence guard the two removal functions apply: a
/// count that disagrees with what `lopdf` finds makes every entry `None`,
/// because an answer addressed by position is worthless once the positions are
/// in doubt.
///
/// **The rule itself is [`drawn_more_than_once`] and is not restated here.**
/// Which drawings are shared is one question the module answers in one place;
/// what changes between the callers is only *when* it is asked --- this one asks
/// while the reader is still reviewing, and the removal functions ask again
/// with the write about to happen.
#[must_use]
pub fn shared_draws(doc: &Document, page: ObjectId, images: usize, forms: usize) -> SharedDraws {
    let unknown = SharedDraws::unknown(images, forms);
    let Ok(data) = doc.get_page_content_with_limit(page, MAX_CONTENT_BYTES) else {
        return unknown;
    };
    let Ok(content) = Content::decode(&data) else {
        return unknown;
    };
    let drawn: Vec<String> = xobject_draws(doc, page, &content, b"Image")
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    // One count of every page's draws for both questions, filled the first
    // time a shared list needs it.
    let mut draws = PageDraws::default();
    SharedDraws {
        form_images: Vec::new(),
        images: times_drawn(doc, page, &drawn, images, &mut draws),
        forms: times_drawn(
            doc,
            page,
            &form_draws(doc, page, &content).unwrap_or_default(),
            forms,
            &mut draws,
        ),
    }
}

impl SharedDraws {
    /// Fills [`form_images`](Self::form_images): for each form the page draws,
    /// how many times the document draws each of its pictures.
    ///
    /// `counts` is how many pictures PDFium reported in each form, in the
    /// page's form order. A form whose content does not agree with that count,
    /// or that cannot be read, gets `None` throughout, which is the direction
    /// the type's note explains.
    #[must_use]
    pub fn with_form_images(mut self, doc: &Document, page: ObjectId, counts: &[usize]) -> Self {
        let names = doc
            .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
            .ok()
            .and_then(|data| Content::decode(&data).ok())
            .and_then(|content| form_draws(doc, page, &content).ok())
            .unwrap_or_default();
        self.form_images = counts
            .iter()
            .enumerate()
            .map(|(which, expected)| {
                let unknown = vec![None; *expected];
                if names.len() != counts.len() {
                    return unknown;
                }
                let Ok(form) = form_id(doc, page, &names[which]) else {
                    return unknown;
                };
                let Ok(inside) = form_content(doc, form) else {
                    return unknown;
                };
                let drawn = picture_draws(doc, page, form, &inside);
                if drawn.len() != *expected {
                    return unknown;
                }
                drawn
                    .iter()
                    .map(|(_, _, id)| picture_times(doc, form, &drawn, *id))
                    .collect()
            })
            .collect();
        self
    }
}

/// How many times the document draws a picture a form draws, when that is
/// more than once: in the form itself, or by a reference from anywhere else.
///
/// **And at least twice when the list that names it is not this form's
/// alone.** A resources object two forms point at, or the page's list when the
/// form has no resources of its own, names the picture once for everything
/// that reads it, so one reference there is not one draw. Nothing counts the
/// draws in that case; the picture stays, which is the direction that takes
/// nothing a reader did not mark.
fn picture_times(
    doc: &Document,
    form: ObjectId,
    drawn: &[(usize, String, ObjectId)],
    id: ObjectId,
) -> Option<usize> {
    let in_form = drawn.iter().filter(|(_, _, other)| *other == id).count();
    let elsewhere = references_to(doc, id);
    let shared_list = usize::from(form_list_is_shared(doc, form)) * 2;
    let most = in_form.max(elsewhere).max(shared_list);
    (most > 1).then_some(most)
}

/// Whether the list a form reads `id`'s name from can be read by anything else.
fn form_list_is_shared(doc: &Document, form: ObjectId) -> bool {
    let Some(resources) = doc
        .get_object(form)
        .and_then(|object| object.as_stream())
        .ok()
        .and_then(|stream| stream.dict.get(b"Resources").ok())
    else {
        // No resources of its own, which a form written before PDF 1.2 may
        // lack: the name is the page's, and the page's own content and every
        // other such form read the same list. Nothing here counts those.
        return true;
    };
    let object = resources.as_reference().ok();
    let list = doc
        .dereference(resources)
        .ok()
        .and_then(|(_, value)| value.as_dict().ok())
        .and_then(|dict| dict.get(b"XObject").ok())
        .and_then(|value| value.as_reference().ok());
    object.is_some_and(|object| references_to(doc, object) > 1)
        || list.is_some_and(|list| references_to(doc, list) > 1)
}

/// A form's content, decoded.
///
/// Whole or not at all, by [`decode_whole`]: two of the four callers write
/// this back, and the two that only look answer *could not be read* for a
/// stream this refuses, which is what they answer for any other they cannot
/// read.
fn form_content(doc: &Document, form: ObjectId) -> Result<Content, String> {
    let stream = doc
        .get_object(form)
        .and_then(|object| object.as_stream())
        .map_err(|why| said!("the form's content stream could not be read: {why}"))?;
    let body = stream
        .decompressed_content_with_limit(MAX_CONTENT_BYTES)
        .map_err(|why| said!("the form's content stream will not decode: {why}"))?;
    decode_whole(&body, &said!("the form's content stream"))
}

/// Every operation of a content stream that is about to be written back, or a
/// refusal.
///
/// **`Content::decode` is not this, and the difference removes content nobody
/// marked.** `lopdf` reads operations until one will not parse and answers with
/// the ones before it, as a success. For a function that only looks, a short
/// answer is a count that disagrees and a refusal that follows. For one that
/// re-encodes what it was given and stores that as the stream, the rest of the
/// page is gone from the written file: the redaction took a line and the
/// output lost the table under it, with the removal reported as one show.
///
/// So every reader here whose result is encoded again goes through this, which
/// refuses a stream with anything left over. `what` names the stream in the
/// sentence a reader gets. The readers that only count --- [`shared_draws`],
/// [`path_clips`], the form lookups in the three form removals --- stay
/// lenient on purpose: a short count there already ends in a refusal or in
/// *could not answer*, and refusing earlier would only change which sentence
/// says so.
///
/// `textedit::inspect_pinning` reads a page the same way, for the same reason.
fn decode_whole(data: &[u8], what: &str) -> Result<Content, String> {
    Content::decode_strict(data).map_err(|_| {
        said!(
            "{what} does not parse to its end, and writing back the part that could be read \
             would drop the rest of it. Nothing was removed."
        )
    })
}

/// The XObject a form's content means by `name`: from the form's own
/// resources, or from the page's when the form has none of its own, which is
/// what a form written before PDF 1.2 relies on.
fn form_xobject(doc: &Document, page: ObjectId, form: ObjectId, name: &str) -> Option<ObjectId> {
    let own = doc
        .get_object(form)
        .and_then(|object| object.as_stream())
        .ok()
        .and_then(|stream| stream.dict.get(b"Resources").ok())
        .and_then(|value| doc.dereference(value).ok())
        .and_then(|(_, value)| value.as_dict().ok());
    match own {
        Some(resources) => resources
            .get(b"XObject")
            .ok()
            .and_then(|value| doc.dereference(value).ok())
            .and_then(|(_, value)| value.as_dict().ok())
            .and_then(|xobjects| xobjects.get(name.as_bytes()).ok())
            .and_then(|value| value.as_reference().ok()),
        None => form_id(doc, page, name).ok(),
    }
}

/// The pictures a form's content draws: where in its operations, under what
/// name, and which object. In content order, which is PDFium's.
fn picture_draws(
    doc: &Document,
    page: ObjectId,
    form: ObjectId,
    inside: &Content,
) -> Vec<(usize, String, ObjectId)> {
    let mut out = Vec::new();
    for (at, operation) in inside.operations.iter().enumerate() {
        if operation.operator != "Do" {
            continue;
        }
        let Some(Object::Name(raw)) = operation.operands.first() else {
            continue;
        };
        let name = String::from_utf8_lossy(raw).into_owned();
        let Some(id) = form_xobject(doc, page, form, &name) else {
            continue;
        };
        let is_picture = doc
            .get_object(id)
            .and_then(|object| object.as_stream())
            .ok()
            .and_then(|stream| stream.dict.get(b"Subtype").ok())
            .and_then(|value| value.as_name().ok())
            .is_some_and(|found| found == b"Image");
        if is_picture {
            out.push((at, name, id));
        }
    }
    out
}

/// How many times each of `names` is drawn, when that is more than once.
///
/// `expected` is how many PDFium reported; a disagreement answers `None`
/// throughout for [`SharedDraws`]'s reason. `draws` is shared by every name,
/// so the pages are decoded once for the whole list rather than once per name.
fn times_drawn(
    doc: &Document,
    page: ObjectId,
    names: &[String],
    expected: usize,
    draws: &mut PageDraws,
) -> Vec<Option<usize>> {
    if names.len() != expected {
        return vec![None; expected];
    }
    names
        .iter()
        .map(|name| {
            form_id(doc, page, name)
                .ok()
                .and_then(|id| drawn_more_than_once_in(doc, page, id, names, name, draws))
        })
        .collect()
}

/// Takes the objects this document draws more than once out of a plan.
///
/// A picture drawn on every page --- a letterhead, a logo, a watermark --- cannot
/// be removed from the one page a reader marked: deleting that `Do` hides it
/// there and leaves every other copy drawing it, with every byte of the image
/// still reachable from every other page. The same holds for a Form XObject,
/// whose stream belongs to the form rather than to the page, so rewriting it
/// would edit places nobody marked.
///
/// **So it is left, reported, and does not stop the removal.** That is
/// `redact_copy`'s settled rule for every object a removal cannot take: §6's
/// deny-by-default makes it a failure to *verify*, not a refusal to write.
/// Refusing instead is what this did until 2026-09-07, and the failure was the
/// one that rule was written against --- a reader who dragged a region over a
/// document's header was told nothing had been removed, including the words,
/// because a logo repeated on all 22 pages was inside it.
///
/// Reported through [`Plan::unhandled`] with [`Unhandled::drawn`] set, so the
/// count that explains it reaches the review panel *before* anything is written
/// and the verdict afterwards. Everything else in the region still goes.
///
/// **A picture the page itself draws is not among them since 2026-10-03, and a
/// Form XObject still is.** The picture keeps its place in the plan and its
/// draw on this page goes; what is recorded, in [`Plan::shared`], is that the
/// picture's bytes stay for the pages that still draw it. See that field.
pub fn leave_shared(
    plan: &mut Plan,
    shared: &SharedDraws,
    objects: &[PageObject],
    forms: &[FormObject],
) {
    // Where each of the page's images sits in PDFium's object list, so a
    // finding can name the object a reader sees rather than an ordinal among
    // pictures. The same translation `covered` does in reverse.
    let image_at: Vec<usize> = objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.kind == "image")
        .map(|(at, _)| at)
        .collect();

    let mut left: Vec<Unhandled> = Vec::new();
    // A picture drawn more than once keeps its place in `images`: its draw on
    // this page goes. What is recorded is that the picture itself stays.
    let mut here: Vec<Unhandled> = Vec::new();
    for ordinal in &plan.images {
        if let Some(times) = shared.images.get(*ordinal).copied().flatten() {
            here.push(Unhandled {
                at: image_at.get(*ordinal).copied().unwrap_or(*ordinal),
                kind: "image".to_string(),
                drawn: Some(times),
            });
        }
    }

    // A form is named by its position in the page's object list, so the entries
    // to drop are every one carrying that `at` --- one finding for the form, not
    // one per line of text inside it.
    plan.form_shows.retain(|(at, _)| {
        let shared_times = forms
            .iter()
            .position(|form| form.at == *at)
            .and_then(|which| shared.forms.get(which).copied().flatten());
        let Some(times) = shared_times else {
            return true;
        };
        if !left
            .iter()
            .any(|other| other.at == *at && other.kind == "form")
        {
            left.push(Unhandled {
                at: *at,
                kind: "form".to_string(),
                drawn: Some(times),
            });
        }
        false
    });

    // A picture inside a form stays for either of two reasons: the form is
    // drawn more than once, so changing it changes places nobody marked, or
    // the picture is, so its bytes would stay in the file behind the others.
    plan.form_images.retain(|(at, ordinal)| {
        let which = forms.iter().position(|form| form.at == *at);
        let form_times = which.and_then(|which| shared.forms.get(which).copied().flatten());
        if let Some(times) = form_times {
            if !left
                .iter()
                .any(|other| other.at == *at && other.kind == "form")
            {
                left.push(Unhandled {
                    at: *at,
                    kind: "form".to_string(),
                    drawn: Some(times),
                });
            }
            return false;
        }
        let picture_times = which
            .and_then(|which| shared.form_images.get(which))
            .and_then(|pictures| pictures.get(*ordinal).copied().flatten());
        // The picture is drawn elsewhere too and the form is this page's
        // alone: the draw inside the form goes, and that is said.
        if let Some(times) = picture_times {
            here.push(Unhandled {
                at: *at,
                kind: "image".to_string(),
                drawn: Some(times),
            });
        }
        true
    });
    plan.shared.extend(here);

    // A form drawn more than once keeps its drawings too. They are already
    // reported, one finding each, by `covered`; what must not happen is that
    // `settle_form_paths` takes them, whichever of the two runs first.
    let drawn_again = |at: usize| {
        forms
            .iter()
            .position(|form| form.at == at)
            .and_then(|which| shared.forms.get(which).copied().flatten())
            .is_some()
    };
    plan.form_crossing.retain(|(at, _, _)| !drawn_again(*at));
    for (at, _) in plan
        .form_paths
        .iter()
        .chain(&plan.form_cuts)
        .filter(|(at, _)| drawn_again(*at))
    {
        left.push(Unhandled {
            at: *at,
            kind: "path".to_string(),
            drawn: None,
        });
    }
    plan.form_paths.retain(|(at, _)| !drawn_again(*at));
    plan.form_cuts.retain(|(at, _)| !drawn_again(*at));

    plan.unhandled.extend(left);
    // Ascending by position, which is the order `covered` produces on its own
    // and the order a reader checks a page in. Stable, so the findings a form
    // already reported for its unreachable children keep their order beside the
    // form's own.
    plan.unhandled.sort_by_key(|object| object.at);
}

/// Whether each path a page paints also sets the clip, in [`Plan::paths`]'s
/// ordinals; `None` when the paths cannot be addressed by position.
///
/// `expected` is how many path objects PDFium enumerated on the page, and it is
/// [`remove_paths`]'s correspondence guard asked early: a count that disagrees
/// with what `lopdf` finds painted, or a content stream that will not decode,
/// answers `None`, and [`leave_unplaced`] then leaves every path where it is.
#[must_use]
pub fn path_clips(doc: &Document, page: ObjectId, expected: usize) -> Option<Vec<bool>> {
    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .ok()?;
    let content = Content::decode(&data).ok()?;
    let painted = painted_paths(&content);
    (painted.len() == expected).then(|| painted.iter().map(|path| path.clips).collect())
}

/// Takes the paths a removal could not take cleanly out of a plan.
///
/// [`leave_shared`] for paths, and for its reason: a fact the planner can find
/// belongs in the plan, where the reader sees it before anything is written,
/// and not in a writer's refusal that cancels the rest of the page.
///
/// Two kinds stay. A path that also sets the clip (`W`): its operators shape
/// everything drawn after it, so deleting them would change the page outside
/// the region, and keeping them keeps its outline in the file. And every path,
/// when `clips` is `None`: an ordinal means nothing once the positions are in
/// doubt. Both are reported through [`Plan::unhandled`] under a kind of their
/// own, so the review panel and the verdict say which.
pub fn leave_unplaced(plan: &mut Plan, clips: Option<&[bool]>, objects: &[PageObject]) {
    let path_at: Vec<usize> = objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.kind == "path")
        .map(|(at, _)| at)
        .collect();
    let mut left: Vec<Unhandled> = Vec::new();
    plan.paths.retain(|ordinal| {
        let kind = match clips.map(|clips| clips.get(*ordinal).copied()) {
            Some(Some(false)) => return true,
            Some(Some(true)) => CLIP_PATH,
            Some(None) | None => UNPLACED_PATH,
        };
        left.push(Unhandled {
            at: path_at.get(*ordinal).copied().unwrap_or(*ordinal),
            kind: kind.to_string(),
            drawn: None,
        });
        false
    });
    if left.is_empty() {
        return;
    }
    plan.unhandled.extend(left);
    plan.unhandled.sort_by_key(|left| left.at);
}

/// What each path a page paints is, for cutting at a region's edge, in
/// [`Plan::paths`]'s ordinals; `None` when the paths cannot be addressed by
/// position.
///
/// [`path_clips`]' guard and its answer for a page whose counts disagree. An
/// entry is `None` for a path [`pathcut`] cannot split exactly.
#[must_use]
pub fn path_drawings(
    doc: &Document,
    page: ObjectId,
    expected: usize,
) -> Option<Vec<Option<pathcut::Drawing>>> {
    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .ok()?;
    let content = Content::decode(&data).ok()?;
    let painted = painted_paths(&content);
    if painted.len() != expected {
        return None;
    }
    let paths: Vec<&[usize]> = painted
        .iter()
        .map(|path| path.operations.as_slice())
        .collect();
    Some(pathcut::drawings(doc, page, &content, &paths))
}

/// Settles the drawings that reach beyond a region: cut at its edge when they
/// can be, left and reported when they cannot.
///
/// [`covered`] reports every path that overlaps the region without lying
/// inside it. This asks [`pathcut`] about each one, from the operators that
/// draw it:
///
/// - a rule or a rectangle the region crosses moves to [`Plan::cuts`];
/// - one whose ink is all inside the region, though its bounds are not, moves
///   to [`Plan::paths`] and is removed;
/// - one whose bounds overlap and whose ink does not is dropped from the
///   report, because nothing of it is in the region;
/// - everything else stays in [`Plan::unhandled`], as before.
///
/// `drawings` is `None` when the page's paths cannot be addressed by position,
/// and then nothing moves. Run after [`leave_unplaced`]; the order does not
/// change the answer, because this reads only entries of kind `path`.
pub fn cut_crossing(
    plan: &mut Plan,
    drawings: Option<&[Option<pathcut::Drawing>]>,
    region: Rect,
    objects: &[PageObject],
) {
    let Some(drawings) = drawings else {
        return;
    };
    let mut cuts: Vec<usize> = Vec::new();
    let mut gone: Vec<usize> = Vec::new();
    plan.unhandled.retain(|left| {
        // A drawing inside a reusable block is reported under the block's
        // position with the kind `path`. It is not one of the page's paths.
        let on_page = left.kind == "path"
            && left.drawn.is_none()
            && objects
                .get(left.at)
                .is_some_and(|object| object.kind == "path");
        if !on_page {
            return true;
        }
        let ordinal = objects[..left.at]
            .iter()
            .filter(|object| object.kind == "path")
            .count();
        let Some(Some(drawing)) = drawings.get(ordinal) else {
            return true;
        };
        match drawing.cut(&[region]) {
            pathcut::Verdict::Cut(_) => cuts.push(ordinal),
            pathcut::Verdict::Gone => gone.push(ordinal),
            pathcut::Verdict::Outside => {}
            pathcut::Verdict::Unsupported => return true,
        }
        false
    });
    plan.cuts.extend(cuts);
    plan.cuts.sort_unstable();
    plan.cuts.dedup();
    plan.paths.extend(gone);
    plan.paths.sort_unstable();
    plan.paths.dedup();
}

/// What one path a Form XObject paints is, for a removal.
#[derive(Debug, Clone, PartialEq)]
pub struct FormPath {
    /// Whether it also sets the clip, as [`path_clips`] answers for a page's.
    pub clips: bool,
    /// What [`pathcut`] makes of it; `None` for one it cannot split exactly.
    pub drawing: Option<pathcut::Drawing>,
}

/// What each Form XObject on a page paints, in the page's form order.
///
/// `counts` is how many path objects PDFium reported in each form. An entry is
/// `None`, and [`settle_form_paths`] then leaves that form's drawings where
/// they are, when the page's forms or the form's paths disagree in number
/// with what `lopdf` finds, or when the form's content cannot be read:
/// [`path_clips`]' guard one level down. A form with no paths is asked
/// nothing and answers an empty list.
#[must_use]
pub fn form_paths(doc: &Document, page: ObjectId, counts: &[usize]) -> Vec<Option<Vec<FormPath>>> {
    let unknown = || vec![None; counts.len()];
    let Some(content) = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .ok()
        .and_then(|data| Content::decode(&data).ok())
    else {
        return unknown();
    };
    let draws = xobject_draws(doc, page, &content, b"Form");
    if draws.len() != counts.len() {
        return unknown();
    }
    draws
        .iter()
        .zip(counts)
        .map(|((drawn_at, name), expected)| {
            if *expected == 0 {
                return Some(Vec::new());
            }
            let form = form_id(doc, page, name).ok()?;
            let inside = form_content(doc, form).ok()?;
            let painted = painted_paths(&inside);
            if painted.len() != *expected {
                return None;
            }
            let paths: Vec<&[usize]> = painted
                .iter()
                .map(|path| path.operations.as_slice())
                .collect();
            let drawings =
                pathcut::drawings_in_form(doc, page, &content, *drawn_at, form, &inside, &paths);
            Some(
                painted
                    .iter()
                    .zip(drawings)
                    .map(|(path, drawing)| FormPath {
                        clips: path.clips,
                        drawing,
                    })
                    .collect(),
            )
        })
        .collect()
}

/// Settles the drawings inside Form XObjects that a region touches.
///
/// [`covered`] reports every one and lists it in [`Plan::form_crossing`].
/// This looks at each, with what [`form_paths`] found, and takes out of the
/// report the ones a removal can place:
///
/// - one the region holds all of moves to [`Plan::form_paths`];
/// - a rule or a rectangle the region crosses moves to [`Plan::form_cuts`];
/// - one whose ink is all inside the region moves to [`Plan::form_paths`];
/// - one whose bounds overlap and whose ink does not is dropped;
/// - one that also clips stays, under [`CLIP_PATH`]; one the region holds all
///   of in a form whose paths cannot be addressed stays under
///   [`UNPLACED_PATH`]; everything else stays as it was reported.
///
/// `facts` is in the order of `forms`. Run after [`leave_shared`], which takes
/// a form the document draws more than once out of the list.
pub fn settle_form_paths(
    plan: &mut Plan,
    forms: &[FormObject],
    facts: &[Option<Vec<FormPath>>],
    region: Rect,
) {
    let listed = std::mem::take(&mut plan.form_crossing);
    for (at, ordinal, inside) in listed {
        // One report per listed drawing, all alike, so any one of them is it.
        let Some(reported) = plan
            .unhandled
            .iter()
            .position(|left| left.at == at && left.kind == "path" && left.drawn.is_none())
        else {
            continue;
        };
        let known = forms
            .iter()
            .position(|form| form.at == at)
            .and_then(|which| facts.get(which))
            .and_then(Option::as_ref)
            .and_then(|paths| paths.get(ordinal));
        let Some(path) = known else {
            if inside {
                plan.unhandled[reported].kind = UNPLACED_PATH.to_string();
            }
            continue;
        };
        if path.clips {
            plan.unhandled[reported].kind = CLIP_PATH.to_string();
            continue;
        }
        if inside {
            plan.form_paths.push((at, ordinal));
            plan.unhandled.remove(reported);
            continue;
        }
        let verdict = path
            .drawing
            .as_ref()
            .map_or(pathcut::Verdict::Unsupported, |drawing| {
                drawing.cut(&[region])
            });
        match verdict {
            pathcut::Verdict::Cut(_) => plan.form_cuts.push((at, ordinal)),
            pathcut::Verdict::Gone => plan.form_paths.push((at, ordinal)),
            pathcut::Verdict::Outside => {}
            pathcut::Verdict::Unsupported => continue,
        }
        plan.unhandled.remove(reported);
    }
    plan.form_paths.sort_unstable();
    plan.form_paths.dedup();
    plan.form_cuts.sort_unstable();
    plan.form_cuts.dedup();
}

/// Which of a page's annotations a set of regions covers.
///
/// **A second carrier, and a different kind of one.** [`covered`] answers about
/// the page's own drawing instructions; this answers about the objects hanging
/// off `/Annots`, which is `docs/PLAN.md` §6's *Annotations* row --- a comment's
/// `/Contents`, its rich text, its author and subject, its appearance stream,
/// its popup and its replies. A sticky note anchored on the words a reader is
/// redacting routinely quotes them, and it goes on being displayed by every
/// reader afterwards.
///
/// `areas` are the regions in the page's own absolute space, as
/// [`RegionPlan::area`] carries them. An annotation is taken when its `/Rect`
/// overlaps any of them under the same strict rule [`covered`] uses, so an
/// annotation flush against a region is not eaten.
///
/// **An annotation whose `/Rect` cannot be read is taken as well**, and that is
/// the destructive direction on purpose. It is the one that cannot leave the
/// words behind, it matches route B's posture everywhere else in this module,
/// and an annotation with no readable rectangle is not being displayed by
/// anything anyway. The alternative --- keep what you cannot place --- decides a
/// safety question by giving up on it.
///
/// **Dependents go with it**, transitively: an annotation's `/Popup`, and any
/// annotation whose `/IRT` points at one being taken. A reply carries its own
/// `/Contents` and is a copy of the conversation about the words; leaving the
/// reply and taking the note it answers is the worst of both.
///
/// This does not decide anything about tpdf's own marks. A mark the reader added
/// in this session is an annotation on the page by the time this runs, and if it
/// is over the region it goes with the rest --- the file being written is a copy,
/// so the open document keeps it.
#[must_use]
pub fn covered_annots(doc: &Document, page: ObjectId, areas: &[Rect]) -> Vec<ObjectId> {
    let entries = annots_of(doc, page);
    let mut taken: Vec<ObjectId> = Vec::new();
    for id in &entries {
        let Ok(annot) = doc.get_dictionary(*id) else {
            // An entry naming no dictionary is not an annotation this can place
            // or read, so it is taken for the reason above.
            taken.push(*id);
            continue;
        };
        match rect_of(doc, annot) {
            Some(rect) if !areas.iter().any(|area| overlaps(rect, *area)) => {}
            _ => taken.push(*id),
        }
    }

    with_dependents(doc, &entries, &mut taken);
    taken
}

/// Adds to `taken` the popups and replies of what is in it, out of `entries`.
fn with_dependents(doc: &Document, entries: &[ObjectId], taken: &mut Vec<ObjectId>) {
    // The dependents, to a fixed point. A chain of replies is a chain of copies
    // of the same conversation, and cutting it half way leaves the half that
    // quotes what went.
    loop {
        let mut grew = false;
        for id in entries {
            if taken.contains(id) {
                // Its own popup, which is a separate object with its own
                // `/Contents` in most producers' output.
                let Ok(annot) = doc.get_dictionary(*id) else {
                    continue;
                };
                if let Ok(popup) = annot.get(b"Popup").and_then(Object::as_reference) {
                    if !taken.contains(&popup) {
                        taken.push(popup);
                        grew = true;
                    }
                }
                continue;
            }
            let Ok(annot) = doc.get_dictionary(*id) else {
                continue;
            };
            let replies_to_taken = annot
                .get(b"IRT")
                .and_then(Object::as_reference)
                .is_ok_and(|parent| taken.contains(&parent));
            if replies_to_taken {
                taken.push(*id);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
}

/// What a redaction takes from a page because it was only read by repairing the
/// file, whatever its `/Rect` says.
///
/// An annotation in `recovered` (see [`crate::oversized`]) had a number this
/// build reads as 0, so **where another reader draws it is not known**: a
/// `/Rect` of `[100 100 FLT_MAX FLT_MAX]` reads here as a rectangle below and
/// left of its corner, and may be drawn above and right of it, over the region.
/// Without the repair the object was not there at all and [`covered_annots`]
/// took its entry, so this takes it too, and a redaction removes what it
/// removed before. An annotation holding such an object (its appearance, its
/// `/Rect` or its words kept apart) goes for the same reason, and so does every
/// annotation of an `/Annots` array that only the repair produced. On a page
/// with no region nothing calls this and the annotation stays.
///
/// Inline entries are removed here; the ids of the others are returned, with
/// their popups and replies, for [`crate::pagetree::forget`].
#[must_use]
pub fn take_recovered(
    doc: &mut Document,
    page: ObjectId,
    recovered: &HashSet<ObjectId>,
) -> Vec<ObjectId> {
    if recovered.is_empty() {
        return Vec::new();
    }
    let holder = match doc
        .get_dictionary(page)
        .and_then(|page| page.get(b"Annots"))
    {
        Ok(Object::Reference(id)) => Some(*id),
        _ => None,
    };
    let lost_list = recovered.contains(&page) || holder.is_some_and(|id| recovered.contains(&id));
    let entries = annots_of(doc, page);
    let mut taken: Vec<ObjectId> = entries
        .iter()
        .copied()
        .filter(|id| lost_list || holds_recovered(doc, &Object::Reference(*id), recovered))
        .collect();
    // A popup need not be listed on the page to be held by an annotation on it.
    for id in &entries {
        let popup = doc
            .get_dictionary(*id)
            .and_then(|annot| annot.get(b"Popup"))
            .and_then(Object::as_reference);
        if let Ok(popup) = popup {
            if recovered.contains(&popup) && !taken.contains(&popup) {
                taken.push(popup);
            }
        }
    }

    // Before the inline entries, one of which may be a reply to one of these.
    with_dependents(doc, &entries, &mut taken);

    let array = match holder {
        Some(id) => doc.get_object(id).ok(),
        None => doc
            .get_dictionary(page)
            .and_then(|page| page.get(b"Annots"))
            .ok(),
    };
    if let Some(Ok(listed)) = array.map(Object::as_array) {
        let kept: Vec<Object> = listed
            .iter()
            .filter(|entry| {
                !matches!(entry, Object::Dictionary(_))
                    || !(lost_list
                        || holds_recovered(doc, entry, recovered)
                        || answers(entry, &taken))
            })
            .cloned()
            .collect();
        if kept.len() != listed.len() {
            let target = match holder {
                Some(id) => doc.get_object_mut(id).and_then(Object::as_array_mut).ok(),
                None => doc
                    .get_object_mut(page)
                    .and_then(Object::as_dict_mut)
                    .and_then(|page| page.get_mut(b"Annots"))
                    .and_then(Object::as_array_mut)
                    .ok(),
            };
            if let Some(target) = target {
                *target = kept;
            }
        }
    }

    taken
}

/// Whether an inline annotation is a reply or a popup of one in `taken`.
fn answers(entry: &Object, taken: &[ObjectId]) -> bool {
    let Ok(annot) = entry.as_dict() else {
        return false;
    };
    [&b"IRT"[..], b"Parent"].iter().any(|key| {
        annot
            .get(key)
            .and_then(Object::as_reference)
            .is_ok_and(|id| taken.contains(&id))
    })
}

/// Whether `from` is, or reaches, an object in `recovered`.
///
/// The keys that lead away from an annotation to the page, its form field or
/// another annotation are not followed, and neither is a page: what hangs there
/// is not this annotation's.
fn holds_recovered(doc: &Document, from: &Object, recovered: &HashSet<ObjectId>) -> bool {
    let mut seen: HashSet<ObjectId> = HashSet::new();
    let mut queue: Vec<&Object> = vec![from];
    while let Some(object) = queue.pop() {
        let dictionary = match object {
            Object::Reference(id) => {
                if recovered.contains(id) {
                    return true;
                }
                if seen.insert(*id) {
                    if let Ok(target) = doc.get_object(*id) {
                        let is_page = target
                            .as_dict()
                            .is_ok_and(|d| d.has_type(b"Page") || d.has_type(b"Pages"));
                        if !is_page {
                            queue.push(target);
                        }
                    }
                }
                continue;
            }
            Object::Array(items) => {
                queue.extend(items);
                continue;
            }
            Object::Dictionary(dictionary) => dictionary,
            Object::Stream(held) => &held.dict,
            _ => continue,
        };
        queue.extend(
            dictionary
                .iter()
                .filter(|(key, _)| !matches!(key.as_slice(), b"P" | b"Parent" | b"IRT" | b"Popup"))
                .map(|(_, value)| value),
        );
    }
    false
}

/// Removes from `page`'s `/Annots` every annotation written inline that is over
/// a region, and says how many went.
///
/// **The carrier [`covered_annots`] cannot name.** An annotation dictionary
/// written directly in the array has no object id, so nothing that works by id
/// can take it --- and PDFium draws it as it draws any other, with its
/// `/Contents` and its appearance. The rule is [`covered_annots`]' own: taken
/// when its `/Rect` overlaps a region or cannot be read. Whatever it names by
/// reference, an appearance stream above all, is left reachable from nothing
/// and goes with the sweep every redaction runs.
///
/// The array is edited where it lives: in the page dictionary, or in the
/// object an indirect `/Annots` names.
///
/// **Dependents both ways, as [`covered_annots`] takes them.** `taken` is what
/// that pass took, and is read before anything is forgotten: an inline reply
/// whose `/IRT` names a taken annotation, or an inline popup whose `/Parent`
/// does, goes with it wherever its own `/Rect` lies. And the `/Popup` an inline
/// annotation taken here names is added to `taken`, because the page's
/// `/Annots` lists that popup too and the sweep would keep it. Run before
/// `forget`, which removes the `/IRT` and `/Parent` keys this reads.
pub fn take_inline_annots(
    doc: &mut Document,
    page: ObjectId,
    areas: &[Rect],
    taken: &mut HashSet<ObjectId>,
) -> usize {
    let held = match doc
        .get_dictionary(page)
        .and_then(|page| page.get(b"Annots"))
    {
        Ok(Object::Reference(id)) => Some(*id),
        Ok(Object::Array(_)) => None,
        _ => return 0,
    };
    let entries = match held {
        Some(id) => doc.get_object(id).and_then(Object::as_array),
        None => doc
            .get_dictionary(page)
            .and_then(|page| page.get(b"Annots"))
            .and_then(Object::as_array),
    };
    let Ok(entries) = entries else {
        return 0;
    };
    let names_taken = |annot: &Dictionary, key: &[u8]| {
        annot
            .get(key)
            .and_then(Object::as_reference)
            .is_ok_and(|id| taken.contains(&id))
    };
    let mut popups: Vec<ObjectId> = Vec::new();
    let kept: Vec<Object> = entries
        .iter()
        .filter(|entry| match entry {
            Object::Dictionary(annot) => {
                let keep = matches!(rect_of(doc, annot), Some(rect) if !areas.iter().any(|area| overlaps(rect, *area)))
                    && !names_taken(annot, b"IRT")
                    && !names_taken(annot, b"Parent");
                if !keep {
                    popups.extend(annot.get(b"Popup").and_then(Object::as_reference).ok());
                }
                keep
            }
            _ => true,
        })
        .cloned()
        .collect();
    let gone = entries.len() - kept.len();
    taken.extend(popups);
    if gone == 0 {
        return 0;
    }
    match held {
        Some(id) => {
            if let Ok(Object::Array(array)) = doc.get_object_mut(id) {
                *array = kept;
            }
        }
        None => {
            if let Ok(dictionary) = doc.get_object_mut(page).and_then(Object::as_dict_mut) {
                dictionary.set("Annots", kept);
            }
        }
    }
    gone
}

/// The object ids on a page's `/Annots`, in whichever spelling it uses.
///
/// `/Annots 12 0 R` and `/Annots [5 0 R]` are both common and `save.rs` already
/// keeps them apart for the incremental writer's sake. Here the two are the same
/// question --- which annotations does this page have --- and an entry that is
/// not a reference is skipped: an inline annotation dictionary has no id to
/// name, and [`take_inline_annots`] is what takes one.
fn annots_of(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    let Ok(dictionary) = doc.get_dictionary(page) else {
        return Vec::new();
    };
    let Ok(entries) = dictionary
        .get(b"Annots")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_array)
    else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| entry.as_reference().ok())
        .collect()
}

/// An annotation's `/Rect`, or `None` when it is not four finite numbers.
///
/// **Deliberately not normalised here**, and that was measured rather than
/// decided. PDF 32000-1 §12.5.2 permits the corners either way round and says
/// the consumer normalises them, so the first version of this did --- and the
/// mutation written to prove that call mattered SURVIVED, because [`overlaps`]
/// normalises *both* of its arguments. The call changed nothing, which makes it
/// the shape `docs/TRAPS.md` records as a mutation that is a no-op: the edit
/// lands, the build passes, and the verdict is correct.
///
/// So the normalisation happens in exactly one place, which is where the
/// comparison is. `an_annotation_whose_corners_are_the_other_way_round_is_still_found`
/// still pins the property --- it is a statement about `covered_annots`, and what
/// answers it is `overlaps`.
fn rect_of(doc: &Document, annot: &Dictionary) -> Option<Rect> {
    let values = annot
        .get(b"Rect")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_array)
        .ok()?;
    if values.len() != 4 {
        return None;
    }
    let mut out = [0f32; 4];
    for (at, value) in values.iter().enumerate() {
        let (_, value) = doc.dereference(value).ok()?;
        let number = value.as_float().ok()?;
        if !number.is_finite() {
            return None;
        }
        out[at] = number;
    }
    Some(out)
}

/// What a removal did, so a caller can report it rather than assume it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// How many show operators the page had before.
    pub shows_before: usize,
    /// How many were removed.
    pub removed: usize,
    /// How many shadow-text keys went with them.
    ///
    /// An accounting observable, and it has readers rather than none: the tests
    /// pin the count for each shape of span, and `redact-probe` refuses a run
    /// reporting zero on a fixture built to carry one --- which is the failure a
    /// clearing that silently found nothing would otherwise produce.
    ///
    /// On its own it says nothing about whether the words went. Counting a key
    /// and removing it are two things, and the mutation that separates them is
    /// in the table; the probe asserts the stream afterwards for the same
    /// reason. See [`clear_shadow_text`].
    pub carriers: usize,
    /// How many went from the structure elements those spans belong to.
    ///
    /// Counted apart from [`Removed::carriers`] because they are two homes of
    /// one row of `docs/PLAN.md` §6's carrier table, reached by two different
    /// routes --- nesting in the content stream, and `/MCID` through the parent
    /// tree. A run that cleared one and not the other is the interesting case,
    /// and a single total could not say which. See [`clear_struct_shadow_text`].
    pub struct_carriers: usize,
}

/// The keys a marked-content property list can hold a copy of the text in.
///
/// `docs/PLAN.md` §6's carrier table calls these *shadow text*, and the reason
/// they are a carrier rather than a curiosity is that each one exists precisely
/// so that some reader gets the words when the glyphs will not do: `/ActualText`
/// is what a screen reader speaks and what a well-behaved extractor prefers over
/// the glyphs, `/Alt` is the description of a figure, `/E` the expansion of an
/// abbreviation. PDF 32000-1 §14.9.3 to §14.9.5 --- one clause each, and the
/// citation covered two of the three until it was read again.
///
/// **All three, not just the famous one.** `/ActualText` is the carrier spike
/// 0.3 measured and the one the fixture holds; clearing it alone would leave two
/// keys of the same kind, in the same dictionary, doing the same job.
const SHADOW_TEXT: [&[u8]; 3] = [b"ActualText", b"Alt", b"E"];

/// Strips shadow text from every marked-content span a removal emptied into.
///
/// `removed` is the ascending set of operation indices [`remove_shows`] is about
/// to delete. A span is *touched* when any of them lies between its `BDC`/`BMC`
/// and its `EMC`, and a touched span loses [`SHADOW_TEXT`] --- because those keys
/// are an alternate rendering of the very glyphs being taken away, written into
/// the content stream beside them.
///
/// **Touched, not emptied, and that is route B's own rule one level up.** §6's
/// route B removes the *whole* text-showing operation containing any redacted
/// glyph, on the grounds that a partial re-emission is the thing that gets
/// silently wrong; the same reasoning applies to a span whose `/ActualText`
/// restates a line of which one word was removed. Keeping it would leave a
/// verbatim copy of the removed words in the file, which is the one outcome this
/// module exists to prevent. Losing the alternate text for the words that
/// survive is the visible, honest cost, exactly as eating the rest of the line
/// is.
///
/// **An enclosing span counts too.** Spans nest, and an outer `/ActualText`
/// restates everything inside it, so every open span at the moment of a removal
/// is touched rather than only the innermost.
///
/// # Errors
///
/// A touched span whose property list is a **name** into the page's
/// `/Resources /Properties`, where the named dictionary carries one of these
/// keys. That dictionary may be shared with any number of other pages, and §6's
/// clone-on-write rule forbids editing a shared resource in place --- doing so
/// would silently alter every page that shares it. Cloning it is a page-resource
/// edit this does not do, so the honest answer is the same one the correspondence
/// guard gives: the redaction did not happen, and nothing was written.
///
/// The refusal is deliberately narrow. It fires only where the key was *seen*,
/// so the ordinary named property list --- `/OC /MC0 BDC`, optional content,
/// which carries no text at all --- passes straight through. A name that
/// resolves to nothing, and a property list this cannot reach because the
/// resource chain is malformed, are not refused either: there is no key in the
/// span to leave behind, and any copy sitting elsewhere in the file is what
/// [`crate::verify::scan`] is for.
fn clear_shadow_text(
    doc: &Document,
    page: ObjectId,
    operations: &mut [Operation],
    removed: &[usize],
) -> Result<Cleared, String> {
    clear_shadow_text_in(doc, Lists::Page(page), operations, removed)
}

/// [`clear_shadow_text`] for the operations of one Form XObject the page
/// draws.
///
/// **A form's spans are a second set of carriers, and the page's walk cannot
/// see them.** `/Span << /ActualText (...) >> BDC` is as common inside a form
/// as on a page --- a header or a stamp written once and drawn through `Do` ---
/// and taking the form's glyphs while its property list keeps the words leaves
/// the copy this module exists to remove. A name in one of its `BDC`s is
/// resolved through the form's own resources, which is where a reader looks it
/// up.
fn clear_form_shadow_text(
    doc: &Document,
    page: ObjectId,
    form: ObjectId,
    operations: &mut [Operation],
    removed: &[usize],
) -> Result<Cleared, String> {
    clear_shadow_text_in(doc, Lists::Form { page, form }, operations, removed)
}

/// Where the names in a content stream's `BDC` operators are looked up.
#[derive(Clone, Copy, Debug)]
enum Lists {
    /// A page's own content: the page's resources, then the ones it inherits.
    Page(ObjectId),
    /// A Form XObject's content: the form's own `/Resources`, or the page's
    /// when the form has none (PDF 1.1 allowed that, and readers still honour
    /// it).
    Form { page: ObjectId, form: ObjectId },
}

/// The walk behind [`clear_shadow_text`] and [`clear_form_shadow_text`].
fn clear_shadow_text_in(
    doc: &Document,
    lists: Lists,
    operations: &mut [Operation],
    removed: &[usize],
) -> Result<Cleared, String> {
    // (index of the BDC/BMC, whether a removal fell inside it).
    let mut open: Vec<(usize, bool)> = Vec::new();
    let mut touched: Vec<usize> = Vec::new();
    for (at, operation) in operations.iter().enumerate() {
        match operation.operator.as_str() {
            "BDC" | "BMC" => open.push((at, false)),
            // An `EMC` with nothing open is a malformed stream rather than an
            // error worth refusing over: it closes no span, so there is no
            // property list it could have carried.
            "EMC" => {
                if let Some((start, inside)) = open.pop() {
                    if inside {
                        touched.push(start);
                    }
                }
            }
            _ => {}
        }
        if removed.binary_search(&at).is_ok() {
            for frame in &mut open {
                frame.1 = true;
            }
        }
    }
    // A span the stream never closed still marks everything after it, so a
    // removal inside one is inside it. Dropping these would leave the carrier in
    // exactly the malformed file least likely to be looked at twice.
    for (start, inside) in open {
        if inside {
            touched.push(start);
        }
    }

    let mut cleared = Cleared::default();
    for at in touched {
        // The span's `/MCID` before anything is removed from its dictionary ---
        // it is not shadow text and stays, and it is the only thing tying this
        // span to the structure element that holds the *other* copy.
        if let Some(Object::Dictionary(properties)) = operations[at].operands.get(1) {
            if let Ok(mcid) = properties.get(b"MCID").and_then(Object::as_i64) {
                cleared.mcids.push(mcid);
            }
        }
        match operations[at].operands.get_mut(1) {
            // `BMC` takes a tag and nothing else, so there is no property list.
            None => {}
            Some(Object::Dictionary(properties)) => {
                for key in SHADOW_TEXT {
                    if properties.remove(key).is_some() {
                        cleared.keys += 1;
                    }
                }
            }
            Some(Object::Name(name)) => {
                let name = name.clone();
                let resolved = match lists {
                    Lists::Page(page) => property_list(doc, page, &name),
                    Lists::Form { page, form } => form_property_list(doc, page, form, &name),
                };
                if let Some(shared) = resolved {
                    // A named list ties its span to the structure tree as an
                    // inline one does, so its `/MCID` leads to the element
                    // holding the other copy.
                    if let Ok(mcid) = shared.get(b"MCID").and_then(Object::as_i64) {
                        cleared.mcids.push(mcid);
                    }
                    if let Some(key) = SHADOW_TEXT.into_iter().find(|key| shared.has(key)) {
                        return Err(said!(
                            "the region covers a marked-content span whose property list is the \
                             shared resource /{name}, and it carries /{key}. Editing it would change \
                             every other page that uses it, so nothing was removed.", name = String::from_utf8_lossy(&name), key = String::from_utf8_lossy(key)));
                    }
                }
            }
            // Neither a dictionary nor a name: not a property list this can read.
            // There is nothing here to clear, and a copy of the words anywhere
            // else in the file is what the verifier looks for.
            Some(_) => {}
        }
    }
    Ok(cleared)
}

/// What one page's content-stream pass found and took.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Cleared {
    /// Shadow-text keys removed from marked-content property lists.
    keys: usize,
    /// The `/MCID` of every span a removal fell inside, in the order met.
    ///
    /// Not a carrier and not removed --- an `/MCID` is a *name*, and the words
    /// it leads to live in the structure tree. [`clear_struct_shadow_text`] is
    /// what follows it.
    mcids: Vec<i64>,
}

/// Strips shadow text from the structure elements a removal's spans belong to.
///
/// **The other home of the same carrier.** `docs/PLAN.md` §6's shadow-text row
/// names `/ActualText`, `/Alt` and `/E`, and PDF 32000-1 §14.9.3 to §14.9.5 put
/// them in two places: on a marked-content property list in the content stream,
/// which [`clear_shadow_text`] takes, and on a **structure element**, which this
/// does. Nothing in the content stream leads to the second one --- the link runs
/// the other way, through the page's `/StructParents` into the structure tree's
/// `/ParentTree`, a number tree whose entry for that key is an array indexed by
/// `/MCID`.
///
/// So a document tagged by Word or InDesign keeps a verbatim copy of a redacted
/// line in an object the page does not mention, and the only route to it is the
/// number the span carried.
///
/// **Ancestors go too**, for the reason an enclosing span does: an element above
/// the one that owns the content restates everything beneath it, so its
/// `/ActualText` is a copy of what was removed. The cost is real and is not
/// hidden --- a `/Sect` covering ten paragraphs loses its alternate text because
/// one word inside it went. That is route B's posture one level up again, and
/// the fixture shows it rather than arguing it: `text-marked.pdf`'s ancestor
/// also covers a line nobody redacted.
///
/// Every walk here is bounded. The parent tree and the `/P` chain are both
/// attacker-shaped and both can be made to loop.
///
/// # Errors
///
/// Nothing: a document with no structure tree, no `/StructParents`, a parent
/// tree this cannot follow, or an `/MCID` naming no element all mean there is no
/// second copy to take, which is the ordinary case for an untagged file. A
/// failure to *find* one is not a failure to remove it, and anything the walk
/// could not reach is still a copy of the words that [`crate::verify::scan`]
/// will find and report.
///
/// `page` is whatever carries the `/StructParents` the `/MCID`s are numbered
/// under: the page for its own content, and a Form XObject for the spans
/// inside it, which PDF 32000-1 §14.7.4.4 numbers in the form's own parent
/// tree entry rather than the page's.
fn clear_struct_shadow_text(doc: &mut Document, page: ObjectId, mcids: &[i64]) -> usize {
    if mcids.is_empty() {
        return 0;
    }
    let Some(entries) = parent_tree_entry(doc, page) else {
        return 0;
    };
    // The elements first, then the edits: resolving needs `doc` immutably and
    // stripping needs it mutably, and an element reached twice --- two spans
    // under one element, or two elements under one ancestor --- must not be
    // counted twice.
    let mut doomed: Vec<ObjectId> = Vec::new();
    for mcid in mcids {
        let Ok(index) = usize::try_from(*mcid) else {
            continue;
        };
        let Some(element) = entries
            .get(index)
            .and_then(|entry| entry.as_reference().ok())
        else {
            continue;
        };
        let mut at = Some(element);
        // The `/P` chain, bounded for `pagetree::MAX_PARENTS`' reason: this runs
        // on a tree we did not write and a cycle in it is one dictionary away.
        //
        // **The count is the only thing stopping it, and that is deliberate.** A
        // visited-set filter on the step was written first and its mutation
        // SURVIVED --- correctly: an element already in `doomed` is not pushed
        // again, so a cycle changes nothing but how many idle turns the loop
        // takes before the bound ends it. Two mechanisms with the same limit
        // make one of them untestable, which `docs/TRAPS.md` records, and the
        // one to keep is the one that holds for *every* shape: a simple `A -> B
        // -> A` is caught by either, a chain a thousand deep only by the count.
        for _ in 0..MAX_ANCESTORS {
            let Some(id) = at else { break };
            if !doomed.contains(&id) {
                doomed.push(id);
            }
            at = doc
                .get_dictionary(id)
                .ok()
                .and_then(|element| element.get(b"P").ok())
                .and_then(|parent| parent.as_reference().ok());
        }
    }

    let mut cleared = 0usize;
    for id in doomed {
        let Ok(Object::Dictionary(element)) = doc.get_object_mut(id) else {
            continue;
        };
        for key in SHADOW_TEXT {
            if element.remove(key).is_some() {
                cleared += 1;
            }
        }
    }
    cleared
}

/// How far up a `/P` chain to walk before giving up.
///
/// A structure tree is a handful of levels deep in any real document. The bound
/// is here because the chain is the document's to shape and a cycle in it would
/// otherwise be an infinite loop inside a save --- the same reason `pagetree`
/// bounds its `/Parent` walk. It is the only thing that ends a cycle there:
/// an element already met is not counted twice, but the walk goes on until
/// this bound, which is why [`clear_struct_shadow_text`] keeps no visited set.
const MAX_ANCESTORS: usize = 64;

/// How deep a number tree may nest before this stops following it.
const MAX_TREE_DEPTH: usize = 32;

/// How many number-tree nodes one lookup visits before giving up.
///
/// The depth bound alone does not bound the work: a `/Kids` array naming the
/// same node twice doubles the walk at every level, so 32 levels of it are
/// 2^33 visits, which ends only at the worker's deadline and leaves a hostile
/// tagged document impossible to redact. A node is visited once, and the walk
/// stops after this many, as [`MAX_OUTLINE_ITEMS`] stops the outline's. A real
/// parent tree has one leaf per page or so.
const MAX_TREE_NODES: usize = 100_000;

/// The parent tree's entry for a page: its structure elements, indexed by `/MCID`.
///
/// `/StructParents` on the page is the key; `/StructTreeRoot /ParentTree` is a
/// number tree; the value for that key is an array whose *n*th entry is the
/// element owning marked content `n`. PDF 32000-1 §14.7.4.4.
///
/// `None` for anything missing or the wrong shape, which is every untagged
/// document.
///
/// `page` may also be a Form XObject, whose stream dictionary carries a
/// `/StructParents` of its own for the marked content inside it.
fn parent_tree_entry(doc: &Document, page: ObjectId) -> Option<Vec<Object>> {
    let owner = match doc.get_object(page).ok()? {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return None,
    };
    let key = owner.get(b"StructParents").and_then(Object::as_i64).ok()?;
    let tree = doc
        .catalog()
        .ok()?
        .get(b"StructTreeRoot")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_dict)
        .ok()?
        .get(b"ParentTree")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_dict)
        .ok()?
        .clone();
    let mut walk = TreeWalk::default();
    let found = number_tree_lookup(doc, &tree, key, 0, &mut walk)?;
    doc.dereference(&found)
        .ok()
        .and_then(|(_, object)| object.as_array().ok())
        .cloned()
}

/// One key's value in a number tree, following `/Kids` when the node has them.
///
/// Walked rather than assumed flat: a producer with many pages writes a tree of
/// `/Kids` with `/Limits`, and reading only `/Nums` would find nothing on every
/// document large enough to matter --- silently, since a miss and an untagged
/// page are the same answer.
///
/// `/Limits` is used to *skip* a subtree and never to conclude one holds the
/// key: a tree whose limits are wrong is malformed, and a search that trusts
/// them would answer nothing where a search that ignores them answers correctly.
///
/// `walk` is shared by the whole lookup: a node reached a second time is not
/// searched again, and the lookup ends after [`MAX_TREE_NODES`] visits.
fn number_tree_lookup(
    doc: &Document,
    node: &Dictionary,
    key: i64,
    depth: usize,
    walk: &mut TreeWalk,
) -> Option<Object> {
    walk.visits += 1;
    if depth > MAX_TREE_DEPTH || walk.visits > MAX_TREE_NODES {
        return None;
    }
    if let Ok(nums) = node
        .get(b"Nums")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_array)
    {
        for pair in nums.chunks_exact(2) {
            if doc
                .dereference(&pair[0])
                .ok()
                .and_then(|(_, object)| object.as_i64().ok())
                == Some(key)
            {
                return Some(pair[1].clone());
            }
        }
    }
    let kids = node
        .get(b"Kids")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_array)
        .ok()?
        .clone();
    for kid in kids {
        // The bound ends the whole lookup, not only the call that crossed it:
        // a `/Kids` of a million entries would otherwise go on being read one
        // refused call at a time.
        if walk.visits >= MAX_TREE_NODES {
            return None;
        }
        if let Object::Reference(id) = &kid {
            if !walk.seen.insert(*id) {
                continue;
            }
        }
        let Ok((_, Object::Dictionary(child))) = doc.dereference(&kid) else {
            continue;
        };
        if let Ok(limits) = child
            .get(b"Limits")
            .and_then(|object| doc.dereference(object).map(|(_, object)| object))
            .and_then(Object::as_array)
        {
            if let (Some(Ok(low)), Some(Ok(high))) = (
                limits.first().map(Object::as_i64),
                limits.get(1).map(Object::as_i64),
            ) {
                if key < low || key > high {
                    continue;
                }
            }
        }
        let child = child.clone();
        if let Some(found) = number_tree_lookup(doc, &child, key, depth + 1, walk) {
            return Some(found);
        }
    }
    None
}

/// What one walk of a document-shaped tree has visited so far: a
/// [`number_tree_lookup`] or a [`recount`].
#[derive(Default)]
struct TreeWalk {
    /// The nodes reached by reference, so a node named twice is walked once.
    seen: std::collections::HashSet<ObjectId>,
    /// How many nodes have been visited, against the walk's own bound.
    visits: usize,
}

/// The dictionary a marked-content operand's name refers to.
///
/// `/Resources /Properties /<name>`, following the page's own resources and then
/// the ones it inherits, in that order --- which is the order a reader resolves
/// them in, so a page that shadows an inherited name gets its own.
///
/// `None` when anything on that path is missing or is not a dictionary. See
/// [`clear_shadow_text`] for why that is not refused.
fn property_list<'a>(doc: &'a Document, page: ObjectId, name: &[u8]) -> Option<&'a Dictionary> {
    let (inline, inherited) = doc.get_page_resources(page).ok()?;
    let mut sources: Vec<&Dictionary> = Vec::new();
    if let Some(dictionary) = inline {
        sources.push(dictionary);
    }
    for id in inherited {
        if let Ok(dictionary) = doc.get_dictionary(id) {
            sources.push(dictionary);
        }
    }
    sources
        .into_iter()
        .find_map(|resources| named_in(doc, resources, name))
}

/// The dictionary a `BDC` name inside a Form XObject refers to.
///
/// The form's own `/Resources /Properties`, and the page's only when the form
/// has no `/Resources` at all: a form that has some does not also read the
/// page's, as with [`nearest_resources`].
fn form_property_list<'a>(
    doc: &'a Document,
    page: ObjectId,
    form: ObjectId,
    name: &[u8],
) -> Option<&'a Dictionary> {
    let dict = &doc.get_object(form).ok()?.as_stream().ok()?.dict;
    match dict.get(b"Resources") {
        Ok(resources) => {
            let (_, resources) = doc.dereference(resources).ok()?;
            named_in(doc, resources.as_dict().ok()?, name)
        }
        Err(_) => property_list(doc, page, name),
    }
}

/// `/Properties /<name>` in one resource dictionary, followed through
/// references.
fn named_in<'a>(
    doc: &'a Document,
    resources: &'a Dictionary,
    name: &[u8],
) -> Option<&'a Dictionary> {
    resources
        .get(b"Properties")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_dict)
        .ok()?
        .get(name)
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_dict)
        .ok()
}

/// Puts `encoded` in place of everything a page draws, and proves that it did.
///
/// **Not `Document::change_page_content`, which this replaced on 2026-10-05,
/// because that function answers `Ok` for two pages it did not rewrite as
/// asked.** Read out of `lopdf` 0.45.0's `processor.rs`:
///
/// * `/Contents` an array of two or more streams gets one new stream and the
///   page is pointed at it. The old streams stay in `doc.objects`, named by
///   nothing, and a writer that serialises every object it holds writes them
///   out --- every removed glyph included.
/// * `/Contents` a reference to an array object matches neither arm that does
///   anything. Nothing is replaced, and the caller goes on to report how many
///   operators it removed from a page that still draws all of them.
///
/// So the streams are found the way the content was read
/// (`Document::get_page_contents`, which follows a reference to an array), one
/// stream is rewritten where it stands, and any other number is replaced by one
/// new stream the page names directly.
///
/// **One stream is rewritten where it stands only when no other page names
/// it.** A page repeated by `qpdf` or `pdftk` shares its content stream with
/// its copy, and rewriting the object changed both: until 2026-10-09 a word
/// redacted on page 1 left page 2 as well, with no fill drawn there and no
/// line in the report. A page that shares its stream gets a new one, as a
/// page of several does, and the shared one stays as it is for the other page.
///
/// **The streams a page of several is taken off are left for the sweep, and
/// that is a dependency rather than an oversight.** Deleting them here would
/// need to know what else names them --- a letterhead stream is routinely one
/// entry in every page's array --- which is the question `sweep::collect`
/// answers by walking. `save::rewrite` therefore sweeps after every redaction;
/// a caller that does not must not use this.
///
/// **The read back is the guard, and it is of the page rather than of the
/// call.** Whatever shape `/Contents` had, the page now has to read as exactly
/// the bytes that were written; if it does not, the removal did not happen and
/// saying so is the only honest answer.
///
/// It has no input that reaches it today, and that is stated rather than left
/// to be found by whoever writes a mutation for it: the two arms above cover
/// every list `get_page_contents` can answer, so a page that failed to read
/// back would be a third shape nobody has seen. That is the shape the function
/// this replaced was wrong about twice, which is the reason to ask the page
/// rather than trust the arms. What can be shown is that it is what refuses
/// when an arm goes wrong: point the page at one of its old streams and the
/// refusal is this one.
///
/// # Errors
///
/// The page naming no content stream, or one that is not a stream; the page
/// not being a dictionary; or the page not reading back as `encoded`.
fn replace_page_content(
    doc: &mut Document,
    page: ObjectId,
    encoded: Vec<u8>,
) -> Result<(), String> {
    let streams = doc.get_page_contents(page);
    match streams.as_slice() {
        [] => {
            return Err(said!(
                "the page names no content stream, so there was nothing to replace"
            ));
        }
        [only] if !named_by_another_page(doc, page, *only) => {
            let stream = doc
                .get_object_mut(*only)
                .and_then(|object| object.as_stream_mut())
                .map_err(|why| said!("the page's content could not be replaced: {why}"))?;
            stream.set_plain_content(encoded.clone());
            // Stored as it is when it will not deflate, which is still the
            // content that was asked for.
            let _ = stream.compress();
        }
        _ => {
            let mut stream = lopdf::Stream::new(Dictionary::new(), encoded.clone());
            let _ = stream.compress();
            let fresh = doc.add_object(stream);
            doc.get_object_mut(page)
                .and_then(|object| object.as_dict_mut())
                .map_err(|why| said!("the page's content could not be replaced: {why}"))?
                .set("Contents", fresh);
        }
    }

    // `get_page_content` ends each stream it reads with a newline, so one
    // stream holding `encoded` reads as `encoded` and one byte.
    let now = doc.get_page_content(page);
    if doc.get_page_contents(page).len() != 1 || now.strip_suffix(b"\n") != Some(&encoded[..]) {
        return Err(said!(
            "the page does not read back as the content that was written for it, so nothing can \
             be said to have been removed"
        ));
    }
    Ok(())
}

/// Whether a page other than `page` names `stream` among its content
/// streams.
///
/// Asked of the page tree as it stands, once for each page a redaction
/// rewrites. A page listed twice in the tree is one object and is not another
/// page: what is written for it is what both of its places show.
fn named_by_another_page(doc: &Document, page: ObjectId, stream: ObjectId) -> bool {
    doc.get_pages()
        .into_values()
        .any(|other| other != page && doc.get_page_contents(other).contains(&stream))
}

/// What a show operator does besides drawing, as the operators that do it:
/// what replaces a show that goes whole.
///
/// `'` moves to the next line before it shows, and `"` sets the word and
/// character spacing first. Taking the operator out took those with it:
/// measured 2026-10-09 on `(SECRETG) ' (NEXTG) '`, the line after the one
/// that went was drawn one leading higher, where the removed line had been,
/// and after a `"` the text was also drawn with the spacing the `"` should
/// have set. `Tj` and `TJ` do nothing else, and nothing replaces them.
///
/// **Not what a show does to the pen.** The text after a removed show starts
/// where the show started when no operator places it. That distance is a
/// measurement of the page and not something an operator states, so it is
/// [`glyph_cut`]'s: a show whose pen carries on is taken as a cut of all its
/// glyphs, which leaves the gap.
fn without_drawing(operation: &Operation) -> Vec<Operation> {
    let next_line = || Operation::new("T*", Vec::new());
    match (operation.operator.as_str(), &operation.operands[..]) {
        ("\"", [word, character, _]) => vec![
            Operation::new("Tw", vec![word.clone()]),
            Operation::new("Tc", vec![character.clone()]),
            next_line(),
        ],
        ("'" | "\"", _) => vec![next_line()],
        _ => Vec::new(),
    }
}

/// Deletes the numbered show operators from a page's content stream.
///
/// A `'` or a `"` leaves what it did besides drawing ([`without_drawing`]).
///
/// `ordinals` are positions among the page's show operators, as [`covered`]
/// produces them. `text_objects` is how many text objects PDFium reported on
/// this page, and it is not decoration --- see the module docs.
///
/// The page's content is replaced with the re-encoded stream. Nothing else in
/// the document is touched, which is the point: a redaction that rewrote the
/// whole page would destroy tagged structure and optional-content membership as
/// a side effect, which spike 0.3 measured PDFium's own regeneration doing.
///
/// # Errors
///
/// The page has no content, or it does not parse to its end within
/// [`MAX_CONTENT_BYTES`]; the show-operator count disagrees with `text_objects`;
/// an ordinal names no operator; the rewritten stream will not encode; or the
/// page does not read back as what was written for it.
pub fn remove_shows(
    doc: &mut Document,
    page: ObjectId,
    ordinals: &[usize],
    text_objects: usize,
) -> Result<Removed, String> {
    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .map_err(|why| said!("the page's content stream could not be read: {why}"))?;
    let mut content = decode_whole(&data, &said!("the page's content stream"))?;

    let shows: Vec<usize> = content
        .operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| makes_text_object(operation))
        .map(|(at, _)| at)
        .collect();

    // The correspondence guard. Refusing here is a redaction that did not
    // happen; proceeding on a mismatch is one that removes the wrong words and
    // reports success.
    if shows.len() != text_objects {
        return Err(said!(
            "the page has {count} text-showing operator(s) and PDFium reported {text_objects} text \
             object(s). Removing by position needs those to agree, so nothing was removed.", count = shows.len()));
    }

    // Descending, so an earlier removal does not move a later index. Collected
    // first because `ordinals` is the caller's order and this must not depend on
    // it -- an ascending list would silently delete the wrong operators.
    let mut positions: Vec<usize> = Vec::with_capacity(ordinals.len());
    for &ordinal in ordinals {
        let at = *shows.get(ordinal).ok_or_else(|| {
            said!(
                "there is no show operator {ordinal} on this page, which has {count}",
                count = shows.len()
            )
        })?;
        positions.push(at);
    }
    positions.sort_unstable();
    positions.dedup();
    let removed = positions.len();

    // **Before the removal, and that is not a preference.** A span is addressed
    // by where its `BDC` sits among the operations, and deleting an operation
    // renumbers every one after it -- so a carrier cleared afterwards would be
    // found by walking indices that no longer mean what they meant. The same
    // renumbering `positions` is walked backwards to avoid, one level up.
    if positions.is_empty() && doc.get_dictionary(page).is_ok_and(|p| !p.has(b"Contents")) {
        return Ok(Removed {
            shows_before: shows.len(),
            removed,
            carriers: 0,
            struct_carriers: 0,
        });
    }
    let carriers = clear_shadow_text(doc, page, &mut content.operations, &positions)?;

    for at in positions.into_iter().rev() {
        let stays = without_drawing(&content.operations[at]);
        content.operations.splice(at..=at, stays);
    }

    // **After the content stream, and it could not be before it.** The link from
    // a span to its structure element is the `/MCID` the span carries, so the
    // numbers have to be read out of the operations first. Nothing about the
    // order matters to the tree itself --- it is addressed by number rather than
    // by position, which is exactly what the content-stream pass is not.
    let struct_carriers = clear_struct_shadow_text(doc, page, &carriers.mcids);

    let encoded = content
        .encode()
        .map_err(|why| said!("the rewritten content stream will not encode: {why}"))?;
    replace_page_content(doc, page, encoded)?;

    Ok(Removed {
        shows_before: shows.len(),
        removed,
        carriers: carriers.keys,
        struct_carriers,
    })
}

/// Deletes the numbered show operators from one Form XObject's content stream.
///
/// [`remove_shows`] one level down, and the reason it is a second function
/// rather than a parameter is that it addresses a **different stream**: a page
/// ordinal names a show operator in the page's own content, and one of these
/// names a show operator in the form's. Sharing the entry point would give the
/// page's correspondence guard a count it could not tell apart from the form's.
///
/// `forms` is `(position in PDFium's object list, text objects inside)` for every
/// Form XObject on the page, in that order --- [`RegionPlan::form_text_objects`],
/// carried through --- and `at` names which of them to remove from.
///
/// ## How a PDFium object becomes an `lopdf` stream
///
/// Nothing connects them but **order**, which is the same bargain
/// [`remove_shows`] already makes for text objects and it fails the same way if
/// it is wrong. The page's content is walked for `Do` operations naming an
/// XObject whose `/Subtype` is `/Form`; the k-th of those is the k-th form
/// PDFium enumerated. A disagreement in the counts is a refusal, because
/// proceeding removes text from the wrong form and reports success.
///
/// ## A shared form is refused, not rewritten
///
/// A form's stream belongs to the form, so removing from it changes **every**
/// place it is drawn --- another page, or the same page twice. That is the same
/// posture `clear_struct_shadow_text` takes for a structure element shared
/// between pages, and for the same reason: a redaction may not quietly edit a
/// part of the document the reader did not mark.
///
/// A backstop since 2026-09-07: [`leave_shared`] takes a shared form's text out
/// of the plan before the plan is committed to, so a reader gets the finding
/// while they can still act on it instead of a refusal that cancels the rest of
/// the page. Reaching it here means the document changed under a plan that had
/// already been checked.
///
/// # Errors
///
/// `at` naming no form on this page; the page's content not decoding within
/// [`MAX_CONTENT_BYTES`]; the form-`Do` count disagreeing with `forms`; the named
/// XObject being absent or not a stream; the form being drawn more than once
/// anywhere; the form's own stream not decoding; its show-operator count
/// disagreeing with what PDFium reported; an ordinal naming no operator; what
/// [`clear_form_shadow_text`] refuses; or the rewritten stream not encoding.
pub fn remove_form_shows(
    doc: &mut Document,
    page: ObjectId,
    forms: &[(usize, usize)],
    at: usize,
    ordinals: &[usize],
) -> Result<Removed, String> {
    let which = forms
        .iter()
        .position(|(where_, _)| *where_ == at)
        .ok_or_else(|| {
            said!(
                "object {at} is not one of the {count} form(s) on this page",
                count = forms.len()
            )
        })?;
    let text_objects = forms[which].1;

    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .map_err(|why| said!("the page's content stream could not be read: {why}"))?;
    let content =
        Content::decode(&data).map_err(|why| said!("the content stream will not decode: {why}"))?;

    let names = form_draws(doc, page, &content)?;
    if names.len() != forms.len() {
        return Err(said!(
            "the page draws {draws} form XObject(s) and PDFium reported {reported}. Removing from one by \
             position needs those to agree, so nothing was removed.", draws = names.len(), reported = forms.len()));
    }
    let name = &names[which];
    let id = form_id(doc, page, name)?;
    if let Some(times) = drawn_more_than_once(doc, page, id, &names, name) {
        return Err(said!(
            "the text you marked is inside a form that this document draws {times} time(s). \
             Removing it would change every one of them, including places you did not mark, so \
             nothing was removed."
        ));
    }

    let stream = doc
        .get_object(id)
        .and_then(|object| object.as_stream())
        .map_err(|why| said!("the form's content stream could not be read: {why}"))?;
    let body = stream
        .decompressed_content_with_limit(MAX_CONTENT_BYTES)
        .map_err(|why| said!("the form's content stream will not decode: {why}"))?;
    let mut inside = decode_whole(&body, &said!("the form's content stream"))?;

    let shows: Vec<usize> = inside
        .operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| makes_text_object(operation))
        .map(|(at, _)| at)
        .collect();
    if shows.len() != text_objects {
        return Err(said!(
            "this form has {count} text-showing operator(s) and PDFium reported {text_objects} text \
             object(s). Removing by position needs those to agree, so nothing was removed.", count = shows.len()));
    }

    let mut positions: Vec<usize> = Vec::with_capacity(ordinals.len());
    for &ordinal in ordinals {
        let where_ = *shows.get(ordinal).ok_or_else(|| {
            said!(
                "there is no show operator {ordinal} in this form, which has {count}",
                count = shows.len()
            )
        })?;
        positions.push(where_);
    }
    positions.sort_unstable();
    positions.dedup();
    let removed = positions.len();

    // Form plans do not carry glyph advances. Refuse if a surviving show
    // would inherit the removed advance (including a run of removed shows).
    for (ordinal, &at) in shows.iter().enumerate() {
        if positions.binary_search(&at).is_ok()
            && glyph_cut::carries_on(&inside.operations, at)
            && shows
                .get(ordinal + 1)
                .is_some_and(|next| positions.binary_search(next).is_err())
        {
            return Err(said!(
                "removing this text inside a form would move the following text"
            ));
        }
    }

    // The form's own spans, before the removal renumbers them, for
    // `remove_shows`' reason. The page's walk never sees these: it reads the
    // page's operations, where the whole form is one `Do`. A span here carries
    // an `/MCID` in the form's numbering, which its own `/StructParents` keys.
    let carriers = clear_form_shadow_text(doc, page, id, &mut inside.operations, &positions)?;

    // Descending, for `remove_shows`' reason: an earlier removal moves every
    // later index.
    for where_ in positions.into_iter().rev() {
        let stays = without_drawing(&inside.operations[where_]);
        inside.operations.splice(where_..=where_, stays);
    }
    let struct_carriers = clear_struct_shadow_text(doc, id, &carriers.mcids);

    let encoded = inside
        .encode()
        .map_err(|why| said!("the rewritten form stream will not encode: {why}"))?;
    let stream = doc
        .get_object_mut(id)
        .and_then(|object| object.as_stream_mut())
        .map_err(|why| said!("the form's content stream could not be replaced: {why}"))?;
    stream.set_plain_content(encoded);
    stream
        .compress()
        .map_err(|why| said!("the rewritten form stream will not compress: {why}"))?;

    Ok(Removed {
        shows_before: shows.len(),
        removed,
        carriers: carriers.keys,
        struct_carriers,
    })
}

/// Takes pictures out of one Form XObject the page draws.
///
/// [`remove_form_shows`]'s twin for a form's pictures, and [`remove_images`]'s
/// one level down. `forms` is every form on the page with how many pictures
/// PDFium reported in it, `at` the form's position in the page's object list,
/// and `ordinals` which of its pictures, counted in the order its content draws
/// them.
///
/// The draw is removed from the form's content and the picture's name from the
/// form's own resources, so that nothing names the picture and the sweep takes
/// its bytes.
///
/// # Errors
///
/// When the page's forms or the form's pictures do not agree in number with
/// what PDFium reported, when the form is drawn more than once, when
/// [`clear_form_shadow_text`] refuses, or when the form's content cannot be
/// read or written. Nothing is changed.
pub fn remove_form_images(
    doc: &mut Document,
    page: ObjectId,
    forms: &[(usize, usize)],
    at: usize,
    ordinals: &[usize],
) -> Result<Removed, String> {
    let which = forms
        .iter()
        .position(|(where_, _)| *where_ == at)
        .ok_or_else(|| {
            said!(
                "object {at} is not one of the {count} form(s) on this page",
                count = forms.len()
            )
        })?;
    let pictures = forms[which].1;

    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .map_err(|why| said!("the page's content stream could not be read: {why}"))?;
    let content =
        Content::decode(&data).map_err(|why| said!("the content stream will not decode: {why}"))?;
    let names = form_draws(doc, page, &content)?;
    if names.len() != forms.len() {
        return Err(said!(
            "the page draws {draws} form XObject(s) and PDFium reported {reported}. Removing from one by \
             position needs those to agree, so nothing was removed.", draws = names.len(), reported = forms.len()));
    }
    let name = &names[which];
    let id = form_id(doc, page, name)?;
    if let Some(times) = drawn_more_than_once(doc, page, id, &names, name) {
        return Err(said!(
            "the picture you marked is inside a form that this document draws {times} time(s). \
             Removing it would change every one of them, including places you did not mark, so \
             nothing was removed."
        ));
    }

    let mut inside = form_content(doc, id)?;
    let drawn = picture_draws(doc, page, id, &inside);
    if drawn.len() != pictures {
        return Err(said!(
            "this form draws {count} picture(s) and PDFium reported {pictures}. Removing one by \
             position needs those to agree, so nothing was removed.",
            count = drawn.len()
        ));
    }

    let mut positions: Vec<usize> = Vec::with_capacity(ordinals.len());
    let mut forgotten: Vec<String> = Vec::new();
    for &ordinal in ordinals {
        let (where_, picture, _) = drawn.get(ordinal).ok_or_else(|| {
            said!(
                "there is no picture {ordinal} in this form, which draws {count}",
                count = drawn.len()
            )
        })?;
        positions.push(*where_);
        forgotten.push(picture.clone());
    }
    positions.sort_unstable();
    positions.dedup();
    let removed = positions.len();
    // A figure's `/Alt` describes the picture going, and in a form it sits on
    // a span the page's walk never reads. Before the removal, which renumbers
    // the operations the spans are found by.
    let cleared = clear_form_shadow_text(doc, page, id, &mut inside.operations, &positions)?;
    for where_ in positions.into_iter().rev() {
        inside.operations.remove(where_);
    }
    let in_structure = clear_struct_shadow_text(doc, id, &cleared.mcids);

    let encoded = inside
        .encode()
        .map_err(|why| said!("the rewritten form stream will not encode: {why}"))?;
    // For `remove_images`' reason: a name the form still draws through, or
    // one in a list that is not this form's alone, stays.
    forgotten.sort();
    forgotten.dedup();
    let shared_list = form_list_is_shared(doc, id);
    forgotten.retain(|name| {
        !shared_list
            && !inside.operations.iter().any(|operation| {
                operation.operator == "Do"
                    && operation.operands.first().and_then(|o| o.as_name().ok())
                        == Some(name.as_bytes())
            })
    });
    forget_form_xobjects(doc, id, &forgotten)?;
    let stream = doc
        .get_object_mut(id)
        .and_then(|object| object.as_stream_mut())
        .map_err(|why| said!("the form's content stream could not be replaced: {why}"))?;
    stream.set_plain_content(encoded);
    stream
        .compress()
        .map_err(|why| said!("the rewritten form stream will not compress: {why}"))?;

    Ok(Removed {
        shows_before: drawn.len(),
        removed,
        carriers: cleared.keys,
        struct_carriers: in_structure,
    })
}

/// Takes names out of a form's own XObject resources, wherever they are held:
/// in the stream's dictionary, or in objects it refers to.
///
/// A form with no resources of its own drew the picture through the page's,
/// and the name stays there: the page's list is the page's, and another draw
/// on the page may mean the same name.
fn forget_form_xobjects(
    doc: &mut Document,
    form: ObjectId,
    names: &[String],
) -> Result<(), String> {
    if names.is_empty() {
        return Ok(());
    }
    let dict = &doc
        .get_object(form)
        .and_then(|object| object.as_stream())
        .map_err(|why| said!("the form could not be read: {why}"))?
        .dict;
    let Ok(resources) = dict.get(b"Resources") else {
        return Ok(());
    };
    // Follow at most two references: to the resources, then to the list.
    let resources_id = resources.as_reference().ok();
    let list = match resources_id {
        Some(id) => doc
            .get_dictionary(id)
            .ok()
            .and_then(|d| d.get(b"XObject").ok()),
        None => resources
            .as_dict()
            .ok()
            .and_then(|d| d.get(b"XObject").ok()),
    };
    let list_id = list.and_then(|value| value.as_reference().ok());
    let strip = |xobjects: &mut Dictionary| {
        for name in names {
            xobjects.remove(name.as_bytes());
        }
    };
    if let Some(id) = list_id {
        let xobjects = doc
            .get_object_mut(id)
            .and_then(|object| object.as_dict_mut())
            .map_err(|why| said!("the form's XObject list could not be read: {why}"))?;
        strip(xobjects);
        return Ok(());
    }
    let holder: &mut Dictionary = match resources_id {
        Some(id) => doc
            .get_object_mut(id)
            .and_then(|object| object.as_dict_mut())
            .map_err(|why| said!("the form's resources could not be read: {why}"))?,
        None => doc
            .get_object_mut(form)
            .and_then(|object| object.as_stream_mut())
            .map_err(|why| said!("the form could not be read: {why}"))?
            .dict
            .get_mut(b"Resources")
            .and_then(|value| value.as_dict_mut())
            .map_err(|why| said!("the form's resources could not be read: {why}"))?,
    };
    if let Ok(xobjects) = holder
        .get_mut(b"XObject")
        .and_then(|value| value.as_dict_mut())
    {
        strip(xobjects);
    }
    Ok(())
}

/// Deletes the numbered images from a page, and the bytes behind them.
///
/// `ordinals` are positions among the page's **image objects**, as [`covered`]
/// produces them. `image_objects` is how many PDFium reported, and is the same
/// correspondence guard [`remove_shows`] applies to text.
///
/// ## Two removals, and only the second one redacts
///
/// Deleting the `Do` operation stops the page drawing the image. It does **not**
/// remove the image: the stream is still an object in the file, reachable from
/// the page's `/Resources /XObject`, and every byte of the picture is still
/// there for anyone who opens the file with something other than a viewer. So
/// the resource entry goes too, which leaves the object unreferenced --- and
/// `sweep::collect`, which the rewrite runs after any redaction, is what drops
/// it. `redact-apply-probe` greps the written file for the image's own pixels
/// rather than asking whether the page still draws it, because those are
/// different claims and only the second is a redaction.
///
/// ## An image drawn more than once loses the draw that was marked, and stays
///
/// The marked `Do` goes like any other. What stays is the **name**, whenever
/// something still draws through it: this page a second time, or another page
/// reading the same resource list. The object then stays reachable and its
/// bytes stay in the file, which is right --- they are still a picture on a
/// page nobody marked --- and when the last page that draws it is redacted the
/// name goes then, and the bytes with it.
///
/// **Refused here until 2026-09-07, and left where it was until 2026-10-03.**
/// The refusal was a writer's, so it cancelled the whole redaction and a region
/// over a letterhead removed nothing, the words included; leaving it meant a
/// logo drawn on every page could be redacted on none of them. [`leave_shared`]
/// now records the picture in [`Plan::shared`] with how many times it is drawn,
/// which is how a reader learns before anything is written that the picture
/// itself stays.
///
/// # Errors
///
/// The page having no content, or it not parsing to its end within
/// [`MAX_CONTENT_BYTES`]; the image-`Do` count disagreeing with `image_objects`;
/// an ordinal naming no image; everything [`clear_shadow_text`] refuses, since a
/// span around a removed picture loses its alternate text as one around a
/// removed show does; the rewritten stream not encoding; or the page not
/// reading back as what was written for it. A call that names no image reads
/// nothing and refuses nothing.
pub fn remove_images(
    doc: &mut Document,
    page: ObjectId,
    ordinals: &[usize],
    image_objects: usize,
) -> Result<Removed, String> {
    // **Before anything is read**, and it decides more than cost. This runs on
    // every redaction and most of them name no picture, so without it an
    // ordinary text removal pays a content decode --- and, the part that is
    // observable, it is subject to the correspondence guard below. That guard
    // protects a *removal by position*; a call that removes nothing cannot get a
    // position wrong, so a page whose image count disagrees must still succeed
    // when no picture was marked. `a_disagreeing_image_count_refuses_only_a_real
    // _removal` is that property, and it is what makes this line testable rather
    // than a speed-up nothing can see.
    if ordinals.is_empty() {
        return Ok(Removed {
            shows_before: 0,
            removed: 0,
            carriers: 0,
            struct_carriers: 0,
        });
    }

    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .map_err(|why| said!("the page's content stream could not be read: {why}"))?;
    let mut content = decode_whole(&data, &said!("the page's content stream"))?;

    let drawn = xobject_draws(doc, page, &content, b"Image");
    if drawn.len() != image_objects {
        return Err(said!(
            "the page draws {count} image(s) and PDFium reported {image_objects}. Removing one by \
             position needs those to agree, so nothing was removed.",
            count = drawn.len()
        ));
    }

    let mut positions: Vec<usize> = Vec::with_capacity(ordinals.len());
    let mut names: Vec<String> = Vec::new();
    for &ordinal in ordinals {
        let (at, name) = drawn.get(ordinal).ok_or_else(|| {
            said!(
                "there is no image {ordinal} on this page, which draws {count}",
                count = drawn.len()
            )
        })?;
        positions.push(*at);
        names.push(name.clone());
    }
    positions.sort_unstable();
    positions.dedup();
    let removed = positions.len();

    // A figure's `/Alt` describes the picture being taken, as it describes a
    // drawing in [`take_paths`]. Before the removal, which renumbers the
    // operations a span is found by.
    let figure = clear_shadow_text(doc, page, &mut content.operations, &positions)?;
    for at in positions.into_iter().rev() {
        content.operations.remove(at);
    }
    let figure_elements = clear_struct_shadow_text(doc, page, &figure.mcids);
    let encoded = content
        .encode()
        .map_err(|why| said!("the rewritten content stream will not encode: {why}"))?;
    replace_page_content(doc, page, encoded)?;

    // **The half that redacts.** Without it the stream is still reachable from
    // the page and every byte of the picture stays in the file.
    //
    // A name is forgotten when nothing draws through it any more. This page
    // may draw the picture a second time, and a list several pages read may
    // still be drawn through by another of them; in both cases the name is
    // somebody's and stays, and the picture with it. When the last page that
    // drew it is redacted the name goes then, and the bytes with it.
    names.sort();
    names.dedup();
    let nested = nested_image_names(doc, page, &names)?;
    let mut unused: Vec<String> = Vec::new();
    for name in names {
        if nested.contains(name.as_bytes()) {
            continue;
        }
        let still_here = content.operations.iter().any(|operation| {
            operation.operator == "Do"
                && operation.operands.first().and_then(|o| o.as_name().ok())
                    == Some(name.as_bytes())
        });
        if still_here {
            continue;
        }
        let elsewhere = list_is_shared(doc, page)
            && form_id(doc, page, &name).is_ok_and(|id| draws_across_pages(doc, id) > 0);
        if !elsewhere {
            unused.push(name);
        }
    }
    forget_xobjects(doc, page, &unused)?;

    Ok(Removed {
        shows_before: drawn.len(),
        removed,
        carriers: figure.keys,
        struct_carriers: figure_elements,
    })
}

/// Surviving Form draws that resolve a name through the very list we would edit.
/// A Form may inherit its caller's list, including through another Form.
fn nested_image_names(
    doc: &Document,
    page: ObjectId,
    names: &[String],
) -> Result<HashSet<Vec<u8>>, String> {
    let list = |resources| xobject_list(doc, resources);
    let target = nearest_resources(doc, page)
        .and_then(|(h, _)| held(doc, h))
        .and_then(list);
    let mut used = HashSet::new();
    let Some(target) = target else {
        return Ok(used);
    };
    let wanted: HashSet<&[u8]> = names.iter().map(String::as_bytes).collect();
    let mut pending = Vec::new();
    let mut seen = HashSet::new();
    // An explicit shared list can also belong to an annotation appearance.
    // Forms without resources are resolved in the calling context below.
    for (&id, object) in &doc.objects {
        let Ok(stream) = object.as_stream() else {
            continue;
        };
        if !stream
            .dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|v| v == b"Form")
        {
            continue;
        }
        if let Ok(resources) = stream.dict.get(b"Resources") {
            let own = doc
                .dereference(resources)
                .ok()
                .and_then(|(_, v)| v.as_dict().ok())
                .and_then(list);
            if own.is_some_and(|v| std::ptr::eq(v, target)) {
                pending.push(id);
            }
        }
    }
    // Any Form accessible through this list can inherit the list. Repeating
    // this for nested Forms would see the same entries, so enqueue them once.
    for (_, object) in target.iter() {
        let Ok(id) = object.as_reference() else {
            continue;
        };
        if let Ok(stream) = doc.get_object(id).and_then(Object::as_stream) {
            if !stream.dict.has(b"Resources")
                && stream
                    .dict
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|v| v == b"Form")
            {
                pending.push(id);
            }
        }
    }
    let page_placements = std::cell::OnceCell::new();
    let inherited_placements = std::cell::OnceCell::new();
    let mut remaining = MAX_CONTENT_BYTES;
    for id in pending {
        if !seen.insert(id) {
            continue;
        }
        let stream = doc
            .get_object(id)
            .and_then(Object::as_stream)
            .map_err(|e| e.to_string())?;
        let body = stream
            .decompressed_content_with_limit(remaining)
            .map_err(|e| e.to_string())?;
        remaining = remaining
            .checked_sub(body.len())
            .ok_or_else(|| said!("the form's content stream is too large"))?;
        let content = decode_whole(&body, &said!("the form's content stream"))?;
        for operation in &content.operations {
            if operation.operator == "Do" {
                if let [Object::Name(name)] = operation.operands.as_slice() {
                    if wanted.contains(name.as_slice()) {
                        let drawn = if stream.dict.has(b"Resources") {
                            page_placements.get_or_init(|| page_draw_counts(doc))
                        } else {
                            inherited_placements.get_or_init(|| {
                                page_draw_counts_where(doc, |page| {
                                    nearest_resources(doc, page)
                                        .and_then(|(holder, _)| held(doc, holder))
                                        .and_then(list)
                                        .is_some_and(|resources| std::ptr::eq(resources, target))
                                })
                            })
                        };
                        if !drawn.contains_key(&id) {
                            return Err(said!("the picture is referenced by a form whose placement could not be verified"));
                        }
                        used.insert(name.clone());
                    }
                }
            }
        }
    }
    Ok(used)
}

fn xobject_list<'a>(doc: &'a Document, resources: &'a Dictionary) -> Option<&'a Dictionary> {
    let (_, value) = doc.dereference(resources.get(b"XObject").ok()?).ok()?;
    value.as_dict().ok()
}

/// Deletes the numbered paths from a page's content stream.
///
/// `ordinals` are positions among the paths the page paints, as [`covered`]
/// produces them, and `path_objects` is how many path objects PDFium reported.
/// The construction operators go with the operator that paints them, so the
/// outline is not left in the stream for a reader of the bytes: replacing the
/// paint with `n` would stop the drawing and keep every coordinate of it.
///
/// A span of marked content the removal falls inside loses its shadow text, as
/// it does for [`remove_shows`]: a figure's `/Alt` describes the drawing that
/// is being taken out.
///
/// # Errors
///
/// The page having no content or it not decoding within [`MAX_CONTENT_BYTES`];
/// the painted-path count disagreeing with `path_objects`; an ordinal naming no
/// path; a path that also sets the clip, which [`leave_unplaced`] takes out of
/// a plan before it gets here; everything [`clear_shadow_text`] refuses; or the
/// rewritten stream not encoding.
pub fn remove_paths(
    doc: &mut Document,
    page: ObjectId,
    ordinals: &[usize],
    path_objects: usize,
) -> Result<Removed, String> {
    take_paths(doc, page, ordinals, &[], path_objects).map(|took| took.removed)
}

/// What [`take_paths`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathsTaken {
    /// The paths deleted whole, as [`remove_paths`] reports them. A path that
    /// was to be cut and had all of its ink inside the regions is among them.
    pub removed: Removed,
    /// How many paths were cut at a region's edge and are still drawn in part.
    pub cut: usize,
}

/// Deletes the numbered paths from a page's content stream, and cuts others at
/// the edges of the regions that cross them.
///
/// `cuts` pairs a path's ordinal with one region, in the page's own space; a
/// path crossed by two regions is listed twice. What is left of a cut path is
/// written by [`pathcut`] in place of its operators, as one path, so the
/// ordinals of the paths after it do not move. A path named in both lists is
/// removed.
///
/// # Errors
///
/// Everything [`remove_paths`] refuses, and a path in `cuts` that cannot be
/// split exactly. [`cut_crossing`] keeps those out of a plan, so reaching that
/// here means the page is not the one the plan was made from.
pub fn take_paths(
    doc: &mut Document,
    page: ObjectId,
    ordinals: &[usize],
    cuts: &[(usize, Rect)],
    path_objects: usize,
) -> Result<PathsTaken, String> {
    // Before anything is read, for `remove_images`' reason: a call that removes
    // nothing cannot get a position wrong, so a page whose counts disagree must
    // still succeed when no drawing was marked.
    let nothing_marked = ordinals.is_empty() && cuts.is_empty();
    if nothing_marked {
        return Ok(PathsTaken {
            removed: Removed {
                shows_before: 0,
                removed: 0,
                carriers: 0,
                struct_carriers: 0,
            },
            cut: 0,
        });
    }

    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .map_err(|why| said!("the page's content stream could not be read: {why}"))?;
    let mut content = decode_whole(&data, &said!("the page's content stream"))?;

    let painted = painted_paths(&content);
    if painted.len() != path_objects {
        return Err(said!(
            "the page paints {count} path(s) and PDFium reported {path_objects}. Removing one by \
             position needs those to agree, so nothing was removed.",
            count = painted.len()
        ));
    }

    let paths: Vec<&[usize]> = painted
        .iter()
        .map(|path| path.operations.as_slice())
        .collect();
    let PathEdits {
        positions,
        rewritten,
        removed: removed_whole,
        cut,
    } = path_edits(&painted, ordinals, cuts, || {
        pathcut::drawings(doc, page, &content, &paths)
    })?;

    // Before the removal, for `remove_shows`' reason: a span is addressed by
    // where its `BDC` sits, and deleting an operation renumbers the rest.
    let cleared = clear_shadow_text(doc, page, &mut content.operations, &positions)?;
    apply_path_edits(&mut content.operations, &positions, rewritten);
    let in_structure = clear_struct_shadow_text(doc, page, &cleared.mcids);

    let encoded = content
        .encode()
        .map_err(|why| said!("the rewritten content stream will not encode: {why}"))?;
    replace_page_content(doc, page, encoded)?;

    Ok(PathsTaken {
        cut,
        removed: Removed {
            shows_before: painted.len(),
            removed: removed_whole,
            carriers: cleared.keys,
            struct_carriers: in_structure,
        },
    })
}

/// What [`take_paths`] and [`take_form_paths`] do to one content stream.
struct PathEdits {
    /// Every operation index that goes or is replaced, ascending, each once.
    positions: Vec<usize>,
    /// What is written in place of each cut path, by the range it stood in.
    rewritten: Vec<(std::ops::RangeInclusive<usize>, Vec<Operation>)>,
    /// How many paths go whole.
    removed: usize,
    /// How many are cut and still drawn in part.
    cut: usize,
}

/// Works out which operations a removal of `ordinals` and a cutting of `cuts`
/// touches, among the paths `painted` lists.
///
/// `drawings` is asked only when something is to be cut, and answers in
/// `painted`'s order.
fn path_edits(
    painted: &[PaintedPath],
    ordinals: &[usize],
    cuts: &[(usize, Rect)],
    drawings: impl FnOnce() -> Vec<Option<pathcut::Drawing>>,
) -> Result<PathEdits, String> {
    let mut wanted: Vec<usize> = ordinals.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    let mut positions: Vec<usize> = Vec::new();
    for &ordinal in &wanted {
        let path = painted.get(ordinal).ok_or_else(|| {
            said!(
                "there is no path {ordinal} on this page, which paints {count}",
                count = painted.len()
            )
        })?;
        if path.clips {
            return Err(said!(
                "a drawing you marked also clips what is drawn after it, and removing it would \
                 change the page outside the region \u{2014} so nothing was removed."
            ));
        }
        positions.extend(path.operations.iter().copied());
    }

    // The regions each cut path is crossed by, less the paths already going.
    let mut crossed: std::collections::BTreeMap<usize, Vec<Rect>> =
        std::collections::BTreeMap::new();
    for (ordinal, region) in cuts {
        if wanted.binary_search(ordinal).is_err() {
            crossed.entry(*ordinal).or_default().push(*region);
        }
    }
    // What is written in place of each cut path, by its first operation.
    let mut rewritten: Vec<(std::ops::RangeInclusive<usize>, Vec<Operation>)> = Vec::new();
    if !crossed.is_empty() {
        let drawings = drawings();
        for (ordinal, regions) in &crossed {
            let path = painted.get(*ordinal).ok_or_else(|| {
                said!(
                    "there is no path {ordinal} on this page, which paints {count}",
                    count = painted.len()
                )
            })?;
            let verdict = drawings
                .get(*ordinal)
                .and_then(Option::as_ref)
                .map_or(pathcut::Verdict::Unsupported, |drawing| {
                    drawing.cut(regions)
                });
            match verdict {
                pathcut::Verdict::Cut(operations) => {
                    // `pathcut::drawings` answers only for a path whose
                    // operators are next to each other.
                    let first = path.operations[0];
                    let last = path.operations[path.operations.len() - 1];
                    positions.extend(path.operations.iter().copied());
                    rewritten.push((first..=last, operations));
                }
                pathcut::Verdict::Gone => {
                    positions.extend(path.operations.iter().copied());
                    wanted.push(*ordinal);
                }
                pathcut::Verdict::Outside => {}
                pathcut::Verdict::Unsupported => {
                    return Err(said!(
                        "a drawing that was to be cut at the region's edge cannot be split \
                         exactly on this page \u{2014} so nothing was removed."
                    ));
                }
            }
        }
    }
    positions.sort_unstable();
    positions.dedup();

    Ok(PathEdits {
        cut: rewritten.len(),
        removed: wanted.len(),
        positions,
        rewritten,
    })
}

/// Makes [`path_edits`]' changes to a stream's operations.
fn apply_path_edits(
    stream: &mut Vec<Operation>,
    positions: &[usize],
    mut rewritten: Vec<(std::ops::RangeInclusive<usize>, Vec<Operation>)>,
) {
    // From the back, so an index is still good when it is reached. A cut
    // path's operators are replaced where they stood; the rest are deleted.
    let mut at = positions.len();
    while at > 0 {
        at -= 1;
        let position = positions[at];
        match rewritten
            .iter()
            .position(|(range, _)| *range.end() == position)
        {
            Some(found) => {
                let (range, operations) = rewritten.swap_remove(found);
                at -= range.end() - range.start();
                stream.splice(range, operations);
            }
            None => {
                stream.remove(position);
            }
        }
    }
}

/// [`take_paths`] for one Form XObject the page draws.
///
/// `forms` is every form on the page with how many path objects PDFium
/// reported in it, `at` the form's position in the page's object list,
/// `ordinals` which of its paths go whole and `cuts` which are cut, each with
/// one region in the page's own space.
///
/// # Errors
///
/// When the page's forms or the form's paths do not agree in number with what
/// PDFium reported, when the document draws the form more than once, when a
/// path to be removed also clips or one to be cut cannot be split exactly, when
/// [`clear_form_shadow_text`] refuses, or when the form's content cannot be
/// read or written. Nothing is changed.
pub fn take_form_paths(
    doc: &mut Document,
    page: ObjectId,
    forms: &[(usize, usize)],
    at: usize,
    ordinals: &[usize],
    cuts: &[(usize, Rect)],
) -> Result<PathsTaken, String> {
    let which = forms
        .iter()
        .position(|(where_, _)| *where_ == at)
        .ok_or_else(|| {
            said!(
                "object {at} is not one of the {count} form(s) on this page",
                count = forms.len()
            )
        })?;
    let expected = forms[which].1;

    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .map_err(|why| said!("the page's content stream could not be read: {why}"))?;
    let content =
        Content::decode(&data).map_err(|why| said!("the content stream will not decode: {why}"))?;
    let draws = xobject_draws(doc, page, &content, b"Form");
    if draws.len() != forms.len() {
        return Err(said!(
            "the page draws {draws} form XObject(s) and PDFium reported {reported}. Removing from one by \
             position needs those to agree, so nothing was removed.", draws = draws.len(), reported = forms.len()));
    }
    let (drawn_at, name) = &draws[which];
    let id = form_id(doc, page, name)?;
    let names: Vec<String> = draws.iter().map(|(_, name)| name.clone()).collect();
    if let Some(times) = drawn_more_than_once(doc, page, id, &names, name) {
        return Err(said!(
            "the drawing you marked is inside a form that this document draws {times} time(s). \
             Changing it would change every one of them, including places you did not mark, so \
             nothing was removed."
        ));
    }

    let mut inside = form_content(doc, id)?;
    let painted = painted_paths(&inside);
    if painted.len() != expected {
        return Err(said!(
            "this form paints {count} path(s) and PDFium reported {expected}. Removing one by \
             position needs those to agree, so nothing was removed.",
            count = painted.len()
        ));
    }
    let paths: Vec<&[usize]> = painted
        .iter()
        .map(|path| path.operations.as_slice())
        .collect();
    let edits = path_edits(&painted, ordinals, cuts, || {
        pathcut::drawings_in_form(doc, page, &content, *drawn_at, id, &inside, &paths)
    })?;
    let (removed, cut) = (edits.removed, edits.cut);
    // The form's spans, before the edit renumbers them, for `take_paths`'
    // reason: a figure's `/Alt` describes the drawing being taken.
    let cleared = clear_form_shadow_text(doc, page, id, &mut inside.operations, &edits.positions)?;
    apply_path_edits(&mut inside.operations, &edits.positions, edits.rewritten);
    let in_structure = clear_struct_shadow_text(doc, id, &cleared.mcids);

    let encoded = inside
        .encode()
        .map_err(|why| said!("the rewritten form stream will not encode: {why}"))?;
    let stream = doc
        .get_object_mut(id)
        .and_then(|object| object.as_stream_mut())
        .map_err(|why| said!("the form's content stream could not be replaced: {why}"))?;
    stream.set_plain_content(encoded);
    stream
        .compress()
        .map_err(|why| said!("the rewritten form stream will not compress: {why}"))?;

    Ok(PathsTaken {
        cut,
        removed: Removed {
            shows_before: painted.len(),
            removed,
            carriers: cleared.keys,
            struct_carriers: in_structure,
        },
    })
}

/// Drops these names from a page's `/Resources /XObject`.
///
/// What makes the objects unreachable, so the rewrite's own `sweep::collect`
/// drops them. Nothing here deletes an object directly: a removal that reached
/// into `doc.objects` would have to know what else points at it, which is
/// exactly the question the sweep answers by walking.
fn forget_xobjects(doc: &mut Document, page: ObjectId, names: &[String]) -> Result<(), String> {
    if names.is_empty() {
        return Ok(());
    }
    // The list `form_id` resolved the names through, wherever it is written.
    // Until 2026-10-03 this looked for a `/Resources` key *inside* a resources
    // object, found none, and refused every page whose resources are an
    // object of their own.
    let missing = || said!("the page's resources name no XObject list to remove from");
    let (holder, _) = nearest_resources(doc, page).ok_or_else(missing)?;
    let list = held(doc, holder)
        .and_then(|resources| resources.get(b"XObject").ok())
        .ok_or_else(missing)?
        .as_reference()
        .ok();
    let xobjects: &mut Dictionary = match (list, holder) {
        (Some(id), _) => doc.get_object_mut(id).and_then(Object::as_dict_mut).ok(),
        (None, Holder::Object(id)) => doc
            .get_object_mut(id)
            .and_then(Object::as_dict_mut)
            .ok()
            .and_then(|resources| resources.get_mut(b"XObject").ok())
            .and_then(|value| value.as_dict_mut().ok()),
        (None, Holder::Inline(node)) => doc
            .get_object_mut(node)
            .and_then(Object::as_dict_mut)
            .ok()
            .and_then(|dict| dict.get_mut(b"Resources").ok())
            .and_then(|value| value.as_dict_mut().ok())
            .and_then(|resources| resources.get_mut(b"XObject").ok())
            .and_then(|value| value.as_dict_mut().ok()),
    }
    .ok_or_else(missing)?;
    for name in names {
        xobjects.remove(name.as_bytes());
    }
    Ok(())
}

/// The XObject names a page's content draws whose `/Subtype` is `subtype`.
///
/// `(operation index, name)`, in the order the `Do` operations appear --- which
/// is the order PDFium enumerates the corresponding page objects in.
fn xobject_draws(
    doc: &Document,
    page: ObjectId,
    content: &Content,
    subtype: &[u8],
) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (at, operation) in content.operations.iter().enumerate() {
        if operation.operator != "Do" {
            continue;
        }
        let Some(Object::Name(raw)) = operation.operands.first() else {
            continue;
        };
        let name = String::from_utf8_lossy(raw).into_owned();
        let Ok(id) = form_id(doc, page, &name) else {
            continue;
        };
        let is_wanted = doc
            .get_object(id)
            .and_then(|object| object.as_stream())
            .ok()
            .and_then(|stream| stream.dict.get(b"Subtype").ok())
            .and_then(|value| value.as_name().ok())
            .is_some_and(|found| found == subtype);
        if is_wanted {
            out.push((at, name));
        }
    }
    out
}

/// The XObject names a page's content draws that resolve to Form XObjects.
///
/// [`xobject_draws`] with the subtype fixed, rather than a second walk: the two
/// differ in one byte string, and a near-copy of a walk is the shape that drifts
/// --- `docs/TRAPS.md` records an existing mutation's anchor going ambiguous the
/// moment this file grew one.
fn form_draws(doc: &Document, page: ObjectId, content: &Content) -> Result<Vec<String>, String> {
    Ok(xobject_draws(doc, page, content, b"Form")
        .into_iter()
        .map(|(_, name)| name)
        .collect())
}

/// Where the resources a page draws through are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holder {
    /// Into this page-tree node's own dictionary: the page, or an ancestor.
    Inline(ObjectId),
    /// In an object of their own.
    Object(ObjectId),
}

/// The resources a page draws through, and whether it inherits them.
///
/// **The nearest `/Resources` on the way up the page tree, and that one
/// alone.** The entry is inherited whole: a page that has one of its own does
/// not also read its ancestors', so a name missing from it is a name the page
/// cannot draw, whatever a node above it lists.
///
/// Until 2026-10-03 this was `get_page_resources(page).0`, which is the
/// dictionary only when it is written into the page. On a page whose
/// `/Resources` is a reference nothing was found, every count came out as
/// zero, and a removal of a picture or of text inside a form was refused as
/// *the page draws 0*. Measured on 59 real documents: 22 hold their resources
/// that way, and a redaction of the whole first page was refused on 28.
fn nearest_resources(doc: &Document, page: ObjectId) -> Option<(Holder, bool)> {
    let mut node = page;
    for _ in 0..sweep::MAX_NESTING {
        let dict = doc.get_dictionary(node).ok()?;
        match dict.get(b"Resources") {
            Ok(Object::Dictionary(_)) => return Some((Holder::Inline(node), node != page)),
            Ok(Object::Reference(id)) => return Some((Holder::Object(*id), node != page)),
            _ => {}
        }
        node = dict.get(b"Parent").and_then(Object::as_reference).ok()?;
    }
    None
}

/// The dictionary a [`Holder`] holds.
fn held(doc: &Document, holder: Holder) -> Option<&Dictionary> {
    match holder {
        Holder::Inline(node) => doc
            .get_dictionary(node)
            .ok()?
            .get(b"Resources")
            .ok()?
            .as_dict()
            .ok(),
        Holder::Object(id) => doc.get_dictionary(id).ok(),
    }
}

/// The object a page's `/Resources /XObject` gives that name.
fn form_id(doc: &Document, page: ObjectId, name: &str) -> Result<ObjectId, String> {
    let resources = nearest_resources(doc, page)
        .and_then(|(holder, _)| held(doc, holder))
        .ok_or_else(|| said!("the page has no resource dictionary"))?;
    let xobjects = resources
        .get(b"XObject")
        .and_then(|object| doc.dereference(object).map(|(_, value)| value))
        .and_then(Object::as_dict)
        .map_err(|_| said!("the page's resources list no XObjects"))?;
    match xobjects.get(name.as_bytes()) {
        Ok(Object::Reference(id)) => Ok(*id),
        Ok(_) => Err(said!(
            "the form named {name} is written into the page rather than being its own object, \
             which this cannot rewrite"
        )),
        Err(_) => Err(said!("the page's resources do not name an XObject {name}")),
    }
}

/// How many times this document draws `id`, when that is more than once.
///
/// **Two counts from two sources, and neither is sufficient alone.** A reference
/// count over the object graph sees an XObject named by two pages' resource
/// dictionaries; it is blind to one page drawing the same XObject **twice**,
/// which is one dictionary entry and two `Do` operations. `names` is what this
/// page draws, in order, so the second shape is counted there.
///
/// One function rather than the same pair written out in `remove_form_shows` and
/// `remove_images`: the *rule* is one rule, and near-copies of it are what
/// `docs/TRAPS.md` records drifting. The **sentences** stay at the call sites,
/// because a form and a picture are different things to a reader --- the same
/// split [`Unhandled::sentence`] makes.
fn drawn_more_than_once(
    doc: &Document,
    page: ObjectId,
    id: ObjectId,
    names: &[String],
    name: &str,
) -> Option<usize> {
    drawn_more_than_once_in(doc, page, id, names, name, &mut PageDraws::default())
}

/// [`drawn_more_than_once`] with the pages' draws counted by the caller, so a
/// caller asking about many objects decodes the pages once.
fn drawn_more_than_once_in(
    doc: &Document,
    page: ObjectId,
    id: ObjectId,
    names: &[String],
    name: &str,
    draws: &mut PageDraws,
) -> Option<usize> {
    let here = names.iter().filter(|other| *other == name).count();
    let elsewhere = references_to(doc, id);
    // **A list other pages read is one reference however many of them draw
    // from it.** A page whose resources are an object several pages point at,
    // or are inherited from the page tree, names the picture once for all of
    // them --- so the reference count says *once* about a letterhead every
    // page draws, and taking the name out of the list would take it from all
    // of them. There the pages themselves are counted.
    let across = if list_is_shared(doc, page) {
        draws.of(doc, id)
    } else {
        here
    };
    // `across` is this page's own draws at the least, so it stands for them.
    let most = elsewhere.max(across);
    (most > 1).then_some(most)
}

/// Whether the XObject list that gives `name` to this page is one another page
/// can be reading too: an inherited one, or an object more than one thing
/// refers to. A list written into the page itself is the page's alone.
fn list_is_shared(doc: &Document, page: ObjectId) -> bool {
    let Some((holder, inherited)) = nearest_resources(doc, page) else {
        return false;
    };
    // Inherited resources are every page's under that node.
    if inherited {
        return true;
    }
    let list = held(doc, holder)
        .and_then(|resources| resources.get(b"XObject").ok())
        .and_then(|value| value.as_reference().ok());
    let object_shared = match holder {
        Holder::Inline(_) => false,
        Holder::Object(id) => references_to(doc, id) > 1,
    };
    object_shared || list.is_some_and(|list| references_to(doc, list) > 1)
}

/// How many times the document's pages draw `id`, each through its own
/// resources. Only what a page's own content draws: a draw from inside a form
/// is a reference from that form's resources, which `references_to` counts.
fn draws_across_pages(doc: &Document, id: ObjectId) -> usize {
    PageDraws::default().of(doc, id)
}

/// How many times the pages' own content draws each XObject, counted the
/// first time it is asked and kept for every later question.
///
/// A plan asks this about every picture and form a page draws, and each
/// question used to decode every page of the document again: 300 pages and 20
/// XObjects were 6,000 page decodes for one plan. The answers are the same
/// numbers [`draws_across_pages`] gives, from one pass.
#[derive(Default)]
struct PageDraws(Option<std::collections::HashMap<ObjectId, usize>>);

impl PageDraws {
    /// How many times the pages draw `id`.
    fn of(&mut self, doc: &Document, id: ObjectId) -> usize {
        self.0
            .get_or_insert_with(|| page_draw_counts(doc))
            .get(&id)
            .copied()
            .unwrap_or(0)
    }
}

/// Every page's `Do` operations, by the object each name resolves to on the
/// page that draws it.
fn page_draw_counts(doc: &Document) -> std::collections::HashMap<ObjectId, usize> {
    page_draw_counts_where(doc, |_| true)
}

fn page_draw_counts_where(
    doc: &Document,
    include: impl Fn(ObjectId) -> bool,
) -> std::collections::HashMap<ObjectId, usize> {
    let mut counts = std::collections::HashMap::new();
    for page in doc.get_pages().into_values().filter(|page| include(*page)) {
        let Some(content) = doc
            .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
            .ok()
            .and_then(|data| Content::decode(&data).ok())
        else {
            continue;
        };
        let names = content
            .operations
            .iter()
            .filter(|operation| operation.operator == "Do")
            .filter_map(|operation| match operation.operands.first() {
                Some(Object::Name(raw)) => Some(String::from_utf8_lossy(raw).into_owned()),
                _ => None,
            });
        for name in names {
            if let Ok(drawn) = form_id(doc, page, &name) {
                *counts.entry(drawn).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// How many times the document's object graph refers to `id`.
///
/// Every object, not only the pages': a form reached from a second page, from an
/// annotation's appearance or from another form's resources is shared just the
/// same, and a walk that only looked at pages would call it unshared. Bounded by
/// the object count rather than by recursion --- `lopdf` holds the objects flat,
/// so this is one pass and cannot be made to loop.
fn references_to(doc: &Document, id: ObjectId) -> usize {
    fn count(object: &Object, id: ObjectId, depth: usize) -> usize {
        if depth == 0 {
            return 0;
        }
        match object {
            Object::Reference(other) => usize::from(*other == id),
            Object::Array(items) => items.iter().map(|item| count(item, id, depth - 1)).sum(),
            Object::Dictionary(dict) => dict
                .iter()
                .map(|(_, value)| count(value, id, depth - 1))
                .sum(),
            Object::Stream(stream) => stream
                .dict
                .iter()
                .map(|(_, value)| count(value, id, depth - 1))
                .sum(),
            _ => 0,
        }
    }
    doc.objects
        .iter()
        .filter(|(other, _)| **other != id)
        .map(|(_, object)| count(object, id, sweep::MAX_NESTING))
        .sum()
}

/// One path a content stream paints: where its operations are, and whether it
/// also sets the clip.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PaintedPath {
    /// The indices of its construction operators and of the operator that
    /// paints it, ascending. `W` and `W*` are among them.
    operations: Vec<usize>,
    /// Whether the path is also intersected into the clip (`W` or `W*`).
    clips: bool,
}

/// The paths a content stream paints, in the order it paints them.
///
/// **PDFium's rule for when a path becomes a page object, restated**, because
/// the k-th entry here has to be the k-th `path` object it enumerates and
/// nothing connects the two but order. From `CPDF_StreamContentParser`
/// (`AddPathPoint`, `AddPathObject`): a path is an object when it is filled or
/// stroked and holds at least two points, where a move that follows a move
/// replaces it. So `n`, which ends a path without painting, makes none --- that
/// is the ordinary clip, `re W n` --- and neither does a lone `m` that is
/// painted. Points are counted, not coordinates read: `l` is one, a curve
/// three, `re` five.
///
/// The path is not reset by `q`, `Q`, `BT` or `ET`; PDFium keeps its points
/// until an operator paints or ends it, and so does this.
fn painted_paths(content: &Content) -> Vec<PaintedPath> {
    let mut found = Vec::new();
    let mut operations: Vec<usize> = Vec::new();
    let mut points = 0usize;
    let mut last_is_move = false;
    let mut clips = false;
    for (at, operation) in content.operations.iter().enumerate() {
        match operation.operator.as_str() {
            "m" => {
                if !(points > 0 && last_is_move) {
                    points += 1;
                }
                last_is_move = true;
                operations.push(at);
            }
            "l" => {
                points += 1;
                last_is_move = false;
                operations.push(at);
            }
            "c" | "v" | "y" => {
                points += 3;
                last_is_move = false;
                operations.push(at);
            }
            "re" => {
                points += if points > 0 && last_is_move { 4 } else { 5 };
                last_is_move = false;
                operations.push(at);
            }
            // Closing adds at most a line back to the start, which cannot take
            // a path from one point to two: with one point the start is the
            // current point and nothing is added.
            "h" => operations.push(at),
            "W" | "W*" => {
                clips = true;
                operations.push(at);
            }
            "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => {
                let painted = operation.operator != "n" && points >= 2;
                let mut taken = std::mem::take(&mut operations);
                if painted {
                    taken.push(at);
                    found.push(PaintedPath {
                        operations: taken,
                        clips,
                    });
                }
                points = 0;
                last_is_move = false;
                clips = false;
            }
            _ => {}
        }
    }
    found
}

/// How many paths a page's own content paints, as [`painted_paths`] counts them.
///
/// For `redact-apply-probe --survey`, which compares it with PDFium's count
/// over every fixture: the removal addresses a path by its place among these.
///
/// # Errors
///
/// The page's content cannot be read or decoded within [`MAX_CONTENT_BYTES`].
pub fn painted_path_count(doc: &Document, page: ObjectId) -> Result<usize, String> {
    let data = doc
        .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
        .map_err(|why| said!("the page's content stream could not be read: {why}"))?;
    let content =
        Content::decode(&data).map_err(|why| said!("the content stream will not decode: {why}"))?;
    Ok(painted_paths(&content).len())
}

/// Whether PDFium makes a text object of this show operator.
///
/// There are four show operators. `Tj` and `TJ` show a string and an array;
/// `'` and `"` show a string after moving to the next line, and both draw
/// glyphs exactly as the other two do. Leaving either quote form out would
/// make a redaction pass over a line that used it.
///
/// [`remove_shows`] addresses the nth text object as the nth show operator, so
/// the two lists have to be the same list. They are not when a show carries no
/// text: PDFium reads `() Tj` and moves on without making an object, and a
/// count of every show operator is then ahead of PDFium's by one per empty
/// show. Measured on a phone company's invoices, 2026-10-07: every page has
/// between 2 and 7 of them, so no page of those documents could be redacted.
///
/// The rule is PDFium's, measured shape by shape rather than read from its
/// source, and `tests/cli/redact.rs` holds each shape to the pinned engine:
///
/// * `Tj`, `'` and `"` make an object when their **last** operand is a string
///   or a name that is not empty. A number, an array or no operand makes none.
/// * `TJ` makes one when its array holds a string that is not empty. Numbers
///   alone, empty strings alone, a name, or a string in place of the array
///   make none.
///
/// A show that makes no object draws nothing, so leaving it in the stream
/// leaves no words behind. It is left, and not removed with its neighbours:
/// `'` and `"` still move to the next line when their string is empty.
#[must_use]
fn makes_text_object(operation: &Operation) -> bool {
    let text = |object: &Object| matches!(object, Object::String(bytes, _) if !bytes.is_empty());
    match operation.operator.as_str() {
        "Tj" | "'" | "\"" => operation.operands.last().is_some_and(|last| {
            text(last) || matches!(last, Object::Name(name) if !name.is_empty())
        }),
        "TJ" => operation
            .operands
            .last()
            .is_some_and(|last| matches!(last, Object::Array(parts) if parts.iter().any(text))),
        _ => false,
    }
}

/// How many outline entries to walk before giving up.
///
/// An outline is the document's to shape and a `/Next` or `/First` pointing
/// backwards is one dictionary away, so the walk needs a bound for the reason
/// [`MAX_ANCESTORS`] does. This one is a *visit* count rather than a depth,
/// because an outline's cycles are along the sibling chain as often as down it,
/// and a depth bound does not see a `/Next` that loops.
///
/// Generous on purpose: 131 entries is a real figure from one document measured
/// on 2026-08-27, and a table of contents for a standard runs to thousands. What
/// this bounds is a malformed file, not a large one --- so a document that hits
/// it has its outline walk cut short, which is reported as a carrier that could
/// not be cleared rather than passed over.
const MAX_OUTLINE_ITEMS: usize = 20_000;

/// The shortest title a removal will act on.
///
/// A title of one or two characters --- a chapter number, an initial --- is a
/// substring of almost any line, so matching on it would take the whole outline
/// off a document for the sake of a bookmark called `1`. The same floor the
/// verification scan uses, and for the same reason.
const MIN_OUTLINE_TITLE: usize = 4;

/// Outline entries whose title is text a removal took, and everything under
/// them.
///
/// **`docs/PLAN.md` §6's *Document level* row, and the one carrier a reader can
/// see in tpdf itself.** A bookmark's title is the heading it points at, so
/// redacting the heading leaves a verbatim copy in the outline --- and the
/// sidebar goes on showing it, so the words come back on screen in the file that
/// was supposed to have lost them.
///
/// **A string rule, where the same rule was refused for metadata**, and the
/// difference is measured rather than argued. Of 41 real PDFs, 8 carry outline
/// entries and **163 of their 165 titles are verbatim page text** --- against 4%
/// when each document's titles are matched against the *next* document's pages,
/// which is the control that makes the 99% mean anything. A title is the page's
/// own words; `/Info /Title` is a description of the document, and a description
/// that paraphrases a redacted line has nothing to match against at all.
///
/// **The direction is `taken.contains(title)`.** Route B removes the whole
/// text-showing operation, so what came out is a line and the bookmark names
/// part of it. The other direction would only fire on a bookmark that quotes
/// more than the line it points at.
///
/// **The entry and its subtree go; its ancestors do not**, which is the opposite
/// of [`clear_struct_shadow_text`] and is deliberate. A structure element's
/// `/Alt` on an ancestor *restates* what is beneath it, including what was
/// removed. An outline ancestor is a different heading, which nobody redacted,
/// and taking it would take every other section with it.
///
/// `taken` is the text the plan reported it would remove, which came from
/// PDFium through the font's own encoding. Not the operands
/// [`remove_shows`] deleted: those are font-encoded bytes, and on a Type0
/// document they are CIDs rather than characters.
///
/// **A walk cut short says so.** [`OutlineCover::cut`] is set when the
/// outline is larger than [`MAX_OUTLINE_ITEMS`], so entries past the bound were
/// never compared; the caller then takes the outline whole, because an entry
/// nobody read may name what went.
#[must_use]
pub fn covered_outline(doc: &Document, taken: &[CarrierLine]) -> OutlineCover {
    let mut cover = OutlineCover::default();
    let Some(first) = outline_first(doc) else {
        return cover;
    };
    if taken.iter().all(|line| line.text.is_empty()) {
        return cover;
    }

    let mut doomed: Vec<ObjectId> = Vec::new();
    // Depth-first, and the stack is what bounds it rather than recursion: this
    // walks a tree the document shaped, in a save, and a `/First` that points at
    // an ancestor is an infinite loop with no stack frame to run out of.
    let mut stack: Vec<ObjectId> = vec![first];
    let mut seen: std::collections::HashSet<ObjectId> = std::collections::HashSet::new();
    let mut visits = 0usize;
    while let Some(id) = stack.pop() {
        visits += 1;
        if visits > MAX_OUTLINE_ITEMS {
            cover.cut = true;
            break;
        }
        if !seen.insert(id) {
            continue;
        }
        let Ok(item) = doc.get_dictionary(id) else {
            continue;
        };
        // Siblings and children both, so a match anywhere in the tree is found.
        // A doomed item's children are collected below rather than here: they go
        // because their parent does, whatever their own titles say.
        if let Ok(next) = item.get(b"Next").and_then(Object::as_reference) {
            stack.push(next);
        }
        if let Ok(child) = item.get(b"First").and_then(Object::as_reference) {
            stack.push(child);
        }
        // Through a reference as well: `/Title 12 0 R` is legal, and a title
        // read only when it is written inline is a bookmark never compared.
        let title = item
            .get(b"Title")
            .and_then(|object| doc.dereference(object).map(|(_, object)| object))
            .and_then(Object::as_str)
            .map(annots::decode_text_string)
            .unwrap_or_default();
        if !distinctive(&title, MIN_OUTLINE_TITLE) {
            continue;
        }
        let title = fold(&title);
        if taken.iter().any(|line| line.matches(&title)) {
            doomed.push(id);
        }
    }

    // The subtrees, after the search rather than during it, so an entry that
    // matches is taken whole exactly once however it was reached.
    for id in doomed {
        if !collect_subtree(doc, id, &mut cover.entries) {
            cover.cut = true;
        }
    }
    cover
}

/// What [`covered_outline`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutlineCover {
    /// The entries to take, each matching entry with its subtree.
    pub entries: Vec<ObjectId>,
    /// The walk stopped at [`MAX_OUTLINE_ITEMS`], so entries past it were not
    /// compared and a subtree may be only partly listed.
    pub cut: bool,
}

/// The first entry of the catalog's outline, whether `/Outlines` is an object
/// of its own or a dictionary written into the catalog.
fn outline_first(doc: &Document) -> Option<ObjectId> {
    doc.catalog()
        .ok()?
        .get(b"Outlines")
        .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        .and_then(Object::as_dict)
        .ok()?
        .get(b"First")
        .and_then(Object::as_reference)
        .ok()
}

/// Count characters before case folding (a single sharp s folds into two).
fn distinctive(value: &str, minimum: usize) -> bool {
    let mut length = 0;
    for word in value.split_whitespace() {
        length += usize::from(length > 0) + word.chars().count();
        if length >= minimum {
            return true;
        }
    }
    false
}

/// Folds a title or a line for comparison.
///
/// Whitespace collapses because a title is typed by a producer and the line is
/// laid out by a typesetter: the same words routinely differ by a line break, a
/// double space or a non-breaking space, and none of those is a difference in
/// what the bookmark says. Case folds for the reason `search.rs` folds --- see
/// its note on why `char::to_lowercase` is the wrong operation for matching.
fn fold(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut space = false;
    for ch in caseless::default_case_fold_str(value).chars() {
        if ch.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(ch);
    }
    out
}

/// Folded text from a touched line and the byte intervals actually removed.
/// A carrier can quote a whole line or part of it, including across a cut.
pub struct CarrierLine {
    text: String,
    removed: Vec<std::ops::Range<usize>>,
}

impl CarrierLine {
    pub fn new(raw: &str, kept: &[(usize, usize)]) -> Self {
        if kept.is_empty() {
            let text = fold(raw);
            let removed = std::iter::once(0..text.len()).collect();
            return Self { text, removed };
        }
        let mut text = String::new();
        let mut removed: Vec<std::ops::Range<usize>> = Vec::new();
        let mut spans = kept.iter().peekable();
        let mut whitespace = None;
        let mut append = |text: &mut String, ch: char, cut: bool| {
            let start = text.len();
            text.push(ch);
            if cut {
                if let Some(last) = removed.last_mut().filter(|r| r.end == start) {
                    last.end = text.len();
                } else {
                    removed.push(start..text.len());
                }
            }
        };
        for (offset, ch) in raw.char_indices() {
            while spans.peek().is_some_and(|span| span.1 <= offset) {
                spans.next();
            }
            let cut = !spans.peek().is_some_and(|span| span.0 <= offset);
            if ch.is_whitespace() {
                if !text.is_empty() {
                    whitespace = Some(whitespace.unwrap_or(false) || cut);
                }
                continue;
            }
            if let Some(cut_space) = whitespace.take() {
                append(&mut text, ' ', cut_space);
            }
            for folded in caseless::default_case_fold_str(ch.encode_utf8(&mut [0; 4])).chars() {
                append(&mut text, folded, cut);
            }
        }
        Self { text, removed }
    }

    fn matches(&self, needle: &str) -> bool {
        // Start the search close enough to each cut to include any overlapping
        // occurrence, including repeated, overlapping strings such as "aaaa".
        !needle.is_empty()
            && self.removed.iter().any(|cut| {
                let mut start = cut.start.saturating_sub(needle.len() - 1);
                let mut end = cut
                    .end
                    .saturating_add(needle.len() - 1)
                    .min(self.text.len());
                while !self.text.is_char_boundary(start) {
                    start += 1;
                }
                while !self.text.is_char_boundary(end) {
                    end -= 1;
                }
                self.text[start..end]
                    .find(needle)
                    .is_some_and(|offset| start + offset < cut.end)
            })
    }
}

/// The catalog's `/Outlines`, if the document has one.
pub(crate) fn outline_root(doc: &Document) -> Option<ObjectId> {
    doc.catalog()
        .ok()?
        .get(b"Outlines")
        .and_then(Object::as_reference)
        .ok()
}

/// The `/First` of a node, if it names one.
pub(crate) fn first_child(doc: &Document, node: ObjectId) -> Option<ObjectId> {
    doc.get_dictionary(node)
        .ok()?
        .get(b"First")
        .and_then(Object::as_reference)
        .ok()
}

/// Adds `id` and everything under it to `into`, once each, and says whether it
/// got to the end: `false` when [`MAX_OUTLINE_ITEMS`] cut it short.
fn collect_subtree(doc: &Document, id: ObjectId, into: &mut Vec<ObjectId>) -> bool {
    let mut stack = vec![id];
    let mut visits = 0usize;
    while let Some(at) = stack.pop() {
        visits += 1;
        if visits > MAX_OUTLINE_ITEMS {
            return false;
        }
        if into.contains(&at) {
            continue;
        }
        into.push(at);
        let Ok(item) = doc.get_dictionary(at) else {
            continue;
        };
        if let Ok(child) = item.get(b"First").and_then(Object::as_reference) {
            stack.push(child);
        }
        // The children's siblings, and **not** `at`'s own `/Next`: a subtree is
        // one entry and what hangs under it. Following the sibling chain from
        // the root of the subtree would take everything after it in the
        // document, which is the outline equivalent of dropping the whole tree.
        if at != id {
            if let Ok(next) = item.get(b"Next").and_then(Object::as_reference) {
                stack.push(next);
            }
        }
    }
    true
}

/// Removes outline entries, repairing the chains they were in first.
///
/// **`pagetree::forget` alone is wrong here, and it looks right.** It removes a
/// reference from an *array* by dropping the element, which is correct for
/// `/Annots`, and from a *dictionary* by dropping the key, which is correct for
/// `/Info`. An outline is neither: it is a doubly-linked sibling chain. Forget
/// an item in the middle of one and its predecessor loses the `/Next` key that
/// named it --- so a reader walks `/First`, `/Next`, and stops one entry early.
/// Every entry after the removed one is unreachable, the file is valid, no
/// parser complains, and nothing says so.
///
/// So the chain is spliced before the objects go: each removed subtree's root
/// has its neighbours joined to each other and its parent's `/First` and `/Last`
/// moved off it. Only the *roots* need it --- an item inside a doomed subtree
/// has a parent that is going too, and splicing a chain that is about to be
/// deleted whole is work with no reader.
///
/// `/Count` is **recomputed** for the whole tree afterwards rather than
/// decremented. A delta needs the number of visible items in each removed
/// subtree, which is the sign of every `/Count` beneath it; recomputing needs
/// only the tree that is left, and cannot drift. The sign is preserved, because
/// it is not a count at all: a negative `/Count` means the reader had that
/// section collapsed, which the removal has no business changing.
///
/// # Errors
///
/// Only what [`crate::pagetree::forget`] refuses: an object nested deeper than
/// the sweep's bound.
pub fn drop_outline_items(doc: &mut Document, doomed: &[ObjectId]) -> Result<usize, String> {
    if doomed.is_empty() {
        return Ok(0);
    }
    let doomed_set: std::collections::HashSet<ObjectId> = doomed.iter().copied().collect();
    // An `/Outlines` written into the catalog has no id for a top-level
    // entry's `/Parent` to name, so its `/First` and `/Last` would be reached
    // by no splice and `forget` would take the key, and with it every entry
    // after the removed one. Made an object of its own first, which is the
    // same outline, and spliced as every entry's root below.
    let root = own_outline_root(doc);

    for &id in doomed {
        let Ok(item) = doc.get_dictionary(id) else {
            continue;
        };
        let parent = item.get(b"Parent").and_then(Object::as_reference).ok();
        // A root of a removed subtree is one whose parent is staying. Anything
        // else is being deleted along with the dictionary that names it.
        if parent.is_some_and(|at| doomed_set.contains(&at)) {
            continue;
        }
        let prev = item.get(b"Prev").and_then(Object::as_reference).ok();
        let next = item.get(b"Next").and_then(Object::as_reference).ok();

        if let Some(at) = prev {
            set_or_clear(doc, at, b"Next", next);
        }
        if let Some(at) = next {
            set_or_clear(doc, at, b"Prev", prev);
        }
        // The parent the entry names, and the outline's root whatever the
        // entry says: a top-level `/Parent` that is missing or wrong must not
        // leave the root's `/First` naming an entry that is going.
        let mut holders: Vec<ObjectId> = parent.into_iter().collect();
        if let Some(root) = root.filter(|root| Some(*root) != parent) {
            holders.push(root);
        }
        for at in holders {
            if names(doc, at, b"First", id) {
                set_or_clear(doc, at, b"First", next);
            }
            if names(doc, at, b"Last", id) {
                set_or_clear(doc, at, b"Last", prev);
            }
        }
    }

    pagetree::forget(doc, &doomed_set)?;
    if let Some(root) = outline_root(doc) {
        // An outline whose every entry went is a `/Outlines` naming nothing.
        // Dropped rather than left: a root with no `/First` is legal and a
        // reader draws an empty panel for it, which reads as a document that
        // never had an outline. This one did, and saying so is not this
        // function's job --- the count it returns is.
        if first_child(doc, root).is_none() {
            pagetree::drop_outline(doc)?;
        } else {
            recount(doc, root, 0);
        }
    }
    Ok(doomed.len())
}

/// The outline's root as an object, moving an `/Outlines` dictionary written
/// into the catalog out into one of its own first. `None` when there is no
/// outline.
fn own_outline_root(doc: &mut Document) -> Option<ObjectId> {
    if let Some(root) = outline_root(doc) {
        return Some(root);
    }
    let written = doc
        .catalog()
        .ok()?
        .get(b"Outlines")
        .and_then(Object::as_dict)
        .ok()?
        .clone();
    let root = doc.add_object(written);
    doc.catalog_mut().ok()?.set("Outlines", root);
    Some(root)
}

/// Sets `key` on `at` to `value`, or removes it when there is no value.
///
/// The removal is the half that matters: a spliced-out first sibling leaves its
/// successor with no `/Prev`, and writing a null there rather than dropping the
/// key gives readers a reference to nothing.
fn set_or_clear(doc: &mut Document, at: ObjectId, key: &[u8], value: Option<ObjectId>) {
    let Ok(Object::Dictionary(dict)) = doc.get_object_mut(at) else {
        return;
    };
    match value {
        Some(id) => dict.set(key.to_vec(), Object::Reference(id)),
        None => {
            dict.remove(key);
        }
    }
}

/// Whether `at`'s `key` names `id`.
fn names(doc: &Document, at: ObjectId, key: &[u8], id: ObjectId) -> bool {
    doc.get_dictionary(at)
        .ok()
        .and_then(|dict| dict.get(key).ok())
        .and_then(|value| value.as_reference().ok())
        == Some(id)
}

/// Rewrites `/Count` on `node` and everything under it, returning how many
/// entries `node` shows.
///
/// A node's `/Count` is its visible descendants: its children, plus the
/// descendants of any child that is *open*. Sign carries whether it is open, and
/// is read off the value that is there --- the removal must not expand a section
/// the reader had collapsed.
///
/// **Bounded in work, not only in depth.** A `/First` naming an entry already
/// counted elsewhere would otherwise count it again under every parent that
/// reaches it, and a few such links nested to [`MAX_TREE_DEPTH`] are more
/// calls than a save can finish. An entry is descended into once, keeping the
/// `/Count` its first visit wrote, and the walk stops after
/// [`MAX_OUTLINE_ITEMS`] entries, as [`covered_outline`]'s does.
pub(crate) fn recount(doc: &mut Document, node: ObjectId, depth: usize) -> i64 {
    let mut walk = TreeWalk::default();
    recount_in(doc, node, depth, &mut walk)
}

/// [`recount`], with the entries already met and the visits so far.
fn recount_in(doc: &mut Document, node: ObjectId, depth: usize, walk: &mut TreeWalk) -> i64 {
    if depth > MAX_TREE_DEPTH {
        return 0;
    }
    let mut children: Vec<ObjectId> = Vec::new();
    let mut chained: std::collections::HashSet<ObjectId> = std::collections::HashSet::new();
    let mut at = first_child(doc, node);
    while let Some(id) = at {
        if children.len() > MAX_OUTLINE_ITEMS || !chained.insert(id) {
            break;
        }
        children.push(id);
        at = doc
            .get_dictionary(id)
            .ok()
            .and_then(|item| item.get(b"Next").ok())
            .and_then(|value| value.as_reference().ok());
    }

    let mut visible = i64::try_from(children.len()).unwrap_or(i64::MAX);
    for child in children {
        walk.visits += 1;
        if walk.visits > MAX_OUTLINE_ITEMS {
            break;
        }
        if !walk.seen.insert(child) {
            continue;
        }
        let open = doc
            .get_dictionary(child)
            .ok()
            .and_then(|item| item.get_deref(b"Count", doc).ok())
            .and_then(|value| value.as_i64().ok())
            .is_none_or(|count| count > 0);
        let under = recount_in(doc, child, depth + 1, walk);
        if under == 0 {
            // No children left. `/Count` is only defined for a node that has
            // some, so the key goes rather than being written as zero.
            if let Ok(Object::Dictionary(item)) = doc.get_object_mut(child) {
                item.remove(b"Count");
            }
            continue;
        }
        if open {
            visible += under;
        }
        if let Ok(Object::Dictionary(item)) = doc.get_object_mut(child) {
            item.set(
                b"Count".to_vec(),
                Object::Integer(if open { under } else { -under }),
            );
        }
    }
    if depth == 0 {
        if let Ok(Object::Dictionary(item)) = doc.get_object_mut(node) {
            item.set(b"Count".to_vec(), Object::Integer(visible));
        }
    }
    visible
}

/// The shortest field value a removal will act on.
///
/// [`MIN_OUTLINE_TITLE`]'s reason, and it bites harder here: a form is full of
/// short answers. A field holding `Yes`, `N` or a two-digit day is a substring
/// of almost any line, and matching on one would take a whole form apart for the
/// sake of a checkbox.
const MIN_FIELD_VALUE: usize = 4;

/// Why a redaction of an XFA document is refused: `save.rs`'s pre-flight says
/// it, and `tpdf redact` says it before asking anything, in the same words.
pub const XFA_REDACTION: &str = "this document carries an XFA form, which keeps its own copy of \
     every answer --- tpdf cannot redact one, and writing the file would leave that copy behind";

/// Whether the document carries an XFA form.
///
/// **`docs/PLAN.md` §6 refuses a redaction of one, and this is what that refusal
/// reads.** XFA is a dead Adobe extension that keeps a *complete second copy* of
/// the form's data as XML in `/AcroForm /XFA`, entirely separate from the
/// `/AcroForm` field values a redaction can reach. Removing a field's `/V` while
/// leaving the packet holding the same answer is exactly the confident lie §6
/// opens by forbidding --- and it is worse than an ordinary miss, because nothing
/// a reader can see in any viewer would show the copy is there.
///
/// Sanitising the packet properly is a project of its own: it is an XML dialect
/// with its own datasets, its own templates and its own scripting, so a rule
/// that reached into it would be a second document editor. Refusing is the
/// honest answer and §6 chose it before any of this was written.
///
/// **The key alone, not its contents.** `/XFA` may be a stream or an array of
/// alternating names and streams, and either way its presence is the whole
/// question --- so this reads no packet, which also means an XFA document costs
/// nothing to refuse.
#[must_use]
pub fn has_xfa(doc: &Document) -> bool {
    doc.catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"AcroForm").ok())
        .and_then(|object| doc.dereference(object).map(|(_, object)| object).ok())
        .and_then(|object| object.as_dict().ok().cloned())
        .is_some_and(|form| form.has(b"XFA"))
}

/// Form fields a redaction has to take with it, and the widgets under them.
///
/// **`docs/PLAN.md` §6's *Forms* row.** A filled field's value *is* the content ---
/// a name, an account number, a date somebody typed --- so where a form carries
/// one it is the document rather than a description of it.
///
/// Two rules, and only the second is a string match:
///
/// **A field any of whose widgets has gone.** `covered_annots` already removes a
/// widget over a region, because a widget *is* an annotation. What it leaves is
/// the field dictionary above it, which is a separate object when the field has
/// `/Kids` --- so the value stays in the file with nothing drawing it. Nothing
/// displays it and every search finds it, which is the worst combination: a
/// reader looking at the redacted page sees the field gone. Measured before this
/// was written, on a fixture with a parent holding the value and one kid over
/// the region: the kid went, the parent survived with its `/V`.
///
/// **Any, not all, since 2026-09-26.** The rule asked whether *every* widget
/// had gone, and a field with a second widget outside the region --- a name
/// repeated in every page's header, which is what a multi-widget field is for
/// --- kept its `/V`, went on drawing it through the widget that stayed, and
/// the redaction reported itself verified: the value was never a verification
/// needle and never page text, so nothing looked for it. The widget the reader
/// covered *was* that answer, so the field goes whole, and every other widget
/// showing it with it.
///
/// **A field whose value is text the removal took.** §6 names *widgets outside
/// the redacted rectangle* explicitly, and this is what reaches them: the same
/// answer typed into a second copy of the field, or a field whose widget sits on
/// another page. `taken.contains(value)` for [`covered_outline`]'s reason ---
/// route B removes a whole line and the field holds part of it.
///
/// **`taken` is more than page text.** A widget's answer is drawn by its
/// appearance stream, which PDFium does not report as a page text object, so
/// route B's `taking` never holds it. The caller adds [`widget_answers`] for the
/// widgets the annotation pass removed; without them this rule reaches a second
/// copy of an answer only when the same words were also printed on the page.
///
/// `/DV` is read as well as `/V`. A default value is the same string in the same
/// dictionary, put there by whoever built the form, and a redaction that took the
/// answer and left the default it was pre-filled from has removed nothing.
///
/// **A name is not a value.** A checkbox's `/V` is `/Off` or `/Yes` --- a *name*
/// object, not a string --- and comparing one against page text is comparing two
/// different things. Only strings are read, which also means a checkbox is never
/// taken by the value rule; if its widget is over the region it goes as an
/// annotation like anything else.
///
/// `lost` is the fields the annotation pass took a widget from, read by
/// [`widget_fields`] **before** the widgets were forgotten --- which is why it
/// is passed in rather than read here. `pagetree::forget` removes a widget from
/// its parent's `/Kids`, so afterwards a field that lost one of two widgets
/// looks exactly like a field that only ever had one; asking the document then
/// was what made the first attempt at *any* in this rule a no-op.
#[must_use]
pub fn covered_fields(
    doc: &Document,
    taken: &[CarrierLine],
    lost: &HashSet<ObjectId>,
) -> Vec<ObjectId> {
    // The traversal is `fields.rs`; the two rules below are what stays here.
    // **No depth bound, deliberately**, and that is the one place these bounds
    // differ from `docinfo::read_signatures`'s in a direction worth stating: a
    // field this walk declines to reach is a value left in a redacted document,
    // where a field the properties panel declines to reach is a line missing
    // from a list. The node budget bounds the work either way.
    let bounds = fields::Bounds {
        nodes: MAX_FIELD_NODES,
        depth: None,
        dedup: true,
        names: false,
        order: fields::Order::Queue,
    };

    let mut doomed: Vec<ObjectId> = Vec::new();
    fields::walk(doc, &bounds, |node| {
        let Some(field) = node.dict else {
            return fields::Flow::Leaf;
        };
        // **An entry written out in place is walked, and judged by the second
        // rule.** It has no object for `forget` to name, so
        // [`drop_inline_fields`] removes it from its array after the referenced
        // fields have gone; what is decided here is the widgets under it,
        // which are objects and go as a referenced field's do. Until
        // 2026-11-19 such an entry ended the walk, so neither its value nor
        // any field under it was looked at.
        let Some(id) = node.id else {
            if carries_taken(doc, field, taken) {
                if let Ok(kids) = field.get_deref(b"Kids", doc).and_then(Object::as_array) {
                    fields::descend_entries(doc, kids, &bounds, |child| {
                        if let Some(id) = child.id {
                            doomed.push(id);
                            fields::Flow::Leaf
                        } else {
                            fields::Flow::Descend
                        }
                    });
                }
                return fields::Flow::Leaf;
            }
            return fields::Flow::Descend;
        };

        let empty_kids = field
            .get(b"Kids")
            .and_then(|object| doc.dereference(object))
            .and_then(|(_, object)| object.as_array())
            .is_ok_and(Vec::is_empty);
        // Rule one. `has(b"Kids")` rather than `!kids.is_empty()`: a field whose
        // array `forget` has emptied still has the key, and that emptiness is
        // precisely the signal. A merged field has no `/Kids` at all and was
        // removed as an annotation, so it must not fall in here. `lost` is the
        // *any*: a field that still has widgets but lost one to the region.
        let orphaned = lost.contains(&id) || empty_kids;

        // Rule two.
        let carries = carries_taken(doc, field, taken);

        if orphaned || carries {
            doomed.push(id);
        }
        fields::Flow::Descend
    });

    // The subtrees, so a field taken by its value takes its widgets with it.
    //
    // `all` is the dedup rather than the walk's own, because it spans the roots:
    // a node already collected under an earlier root is not descended into
    // twice, which is what keeps a shared subtree from spending the budget of
    // every root that reaches it.
    let mut all: Vec<ObjectId> = Vec::new();
    for id in doomed {
        fields::descend(doc, &[id], &bounds, |node| {
            let Some(at) = node.id else {
                return fields::Flow::Descend;
            };
            if all.contains(&at) {
                return fields::Flow::Leaf;
            }
            all.push(at);
            fields::Flow::Descend
        });
    }
    all
}

/// Whether a field's own `/V` or `/DV` is text the removal took: the second rule
/// of [`covered_fields`]. `folded` is the taken lines, each through [`fold`].
fn carries_taken(doc: &Document, field: &Dictionary, folded: &[CarrierLine]) -> bool {
    [b"V".as_slice(), b"DV".as_slice()].into_iter().any(|key| {
        let Ok(value) = field
            .get(key)
            .and_then(|object| doc.dereference(object).map(|(_, object)| object))
        else {
            return false;
        };
        // A name is not a string, and `as_str` on `/Off` answers nothing.
        value.as_str().is_ok_and(|bytes| holds_taken(bytes, folded))
    })
}

/// Whether a field value, as its string's bytes, is text the removal took.
///
/// The one statement of the rule, for a field that is an object of its own
/// ([`carries_taken`]) and for one written out in place ([`prune_inline`]). A
/// value shorter than [`MIN_FIELD_VALUE`] is not matched: it occurs inside
/// unrelated words.
fn holds_taken(bytes: &[u8], folded: &[CarrierLine]) -> bool {
    let value = annots::decode_text_string(bytes);
    let text = fold(&value);
    distinctive(&value, MIN_FIELD_VALUE) && folded.iter().any(|line| line.matches(&text))
}

/// Removes the fields written out in place that [`covered_fields`]'s rules
/// take, and answers how many went.
///
/// **The half `forget` cannot do.** A field may be a dictionary written
/// straight into `/AcroForm /Fields` or into another field's `/Kids`, and then
/// there is no object id to forget: the entry is taken out of its array here
/// instead. The rules are the same two. The second is the value. The first is
/// a field whose `/Kids` is now empty, which is what an entry looks like once
/// [`drop_fields`] has taken the widgets [`covered_fields`] doomed under it.
///
/// Run after [`drop_fields`], for that reason. Bounded by the arrays the
/// form's own objects hold and by [`MAX_FIELD_NODES`] entries in all.
pub fn drop_inline_fields(doc: &mut Document, taken: &[CarrierLine]) -> usize {
    let bounds = fields::Bounds {
        nodes: MAX_FIELD_NODES,
        depth: None,
        dedup: true,
        names: false,
        order: fields::Order::Queue,
    };
    // The objects whose arrays may hold an entry written out in place: the
    // `/AcroForm` (whatever holds its `/Fields`), and every referenced field.
    let mut holders: Vec<ObjectId> = Vec::new();
    fields::walk(doc, &bounds, |node| {
        if let Some(id) = node.id {
            holders.push(id);
        }
        fields::Flow::Descend
    });
    let form = doc
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"AcroForm").ok())
        .and_then(|object| object.as_reference().ok());
    let fields_array = doc
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"AcroForm").ok())
        .and_then(|object| doc.dereference(object).map(|(_, object)| object).ok())
        .and_then(|object| object.as_dict().ok())
        .and_then(|form| form.get(b"Fields").ok())
        .and_then(|object| object.as_reference().ok());

    let mut budget = MAX_FIELD_NODES;
    let mut gone = 0;
    // Each holder's own array, and an array held as an object of its own.
    let mut arrays: Vec<(Option<ObjectId>, &'static [u8])> = holders
        .iter()
        .map(|&id| (Some(id), b"Kids".as_slice()))
        .collect();
    arrays.push((form, b"Fields".as_slice()));
    for id in fields_array
        .into_iter()
        .chain(holders.iter().filter_map(|&id| {
            doc.get_dictionary(id)
                .ok()?
                .get(b"Kids")
                .ok()?
                .as_reference()
                .ok()
        }))
    {
        arrays.push((Some(id), b"".as_slice()));
    }
    for (at, key) in arrays {
        if let Some(array) = array_at(doc, at, key) {
            // Detach just the array while resolving values against the live
            // document. The original holder survives every child edit.
            let mut entries = std::mem::take(array);
            let mut active = HashSet::new();
            if key.is_empty() {
                active.extend(at);
            }
            gone += prune_inline(doc, &mut entries, taken, &mut budget, &mut active, 0);
            *array_at(doc, at, key).expect("the field array's holder remains") = entries;
        }
    }
    if gone > 0 {
        drop_empty_form(doc);
    }
    gone
}

/// The array under `key` in object `at`, or the object itself when `key` is
/// empty, or under `key` in the catalog's own `/AcroForm` when `at` is `None`.
fn array_at<'a>(
    doc: &'a mut Document,
    at: Option<ObjectId>,
    key: &[u8],
) -> Option<&'a mut Vec<Object>> {
    let holder = match at {
        Some(id) if key.is_empty() => return doc.get_object_mut(id).ok()?.as_array_mut().ok(),
        Some(id) => doc.get_object_mut(id).ok()?.as_dict_mut().ok()?,
        None => doc
            .catalog_mut()
            .ok()?
            .get_mut(b"AcroForm")
            .ok()?
            .as_dict_mut()
            .ok()?,
    };
    holder.get_mut(key).ok()?.as_array_mut().ok()
}

/// Takes out of `entries` every field written out in place that the rules of
/// [`drop_inline_fields`] take, after doing the same inside each one kept.
///
fn prune_inline(
    doc: &mut Document,
    entries: &mut Vec<Object>,
    folded: &[CarrierLine],
    budget: &mut usize,
    active: &mut HashSet<ObjectId>,
    depth: usize,
) -> usize {
    let mut gone = 0;
    entries.retain_mut(|entry| {
        let Object::Dictionary(field) = entry else {
            return true;
        };
        let Some(left) = budget.checked_sub(1) else {
            return true;
        };
        *budget = left;
        let carries = carries_taken(doc, field, folded);
        let orphaned = match field.get_mut(b"Kids") {
            Ok(Object::Array(kids)) => {
                if depth < sweep::MAX_NESTING {
                    gone += prune_inline(doc, kids, folded, budget, active, depth + 1);
                }
                kids.is_empty()
            }
            Ok(Object::Reference(id)) if depth < sweep::MAX_NESTING => {
                let id = *id;
                if active.insert(id) {
                    let empty = if let Some(kids) = array_at(doc, Some(id), b"") {
                        let mut kids = std::mem::take(kids);
                        gone += prune_inline(doc, &mut kids, folded, budget, active, depth + 1);
                        let empty = kids.is_empty();
                        *array_at(doc, Some(id), b"").expect("the child array remains") = kids;
                        empty
                    } else {
                        false
                    };
                    active.remove(&id);
                    empty
                } else {
                    false
                }
            }
            _ => false,
        };
        if carries || orphaned {
            gone += 1;
            false
        } else {
            true
        }
    });
    gone
}

/// The fields the given widgets belong to, read before they are removed.
///
/// A widget's field is its `/Parent`; a widget with none is a merged field and
/// goes as the annotation it is. [`covered_fields`] takes every field named
/// here, because the widget the reader covered was drawing that field's answer.
#[must_use]
pub fn widget_fields(doc: &Document, widgets: &HashSet<ObjectId>) -> HashSet<ObjectId> {
    widgets
        .iter()
        .filter_map(|widget| {
            doc.get_dictionary(*widget)
                .ok()?
                .get(b"Parent")
                .and_then(Object::as_reference)
                .ok()
        })
        .collect()
}

/// The answers the given widgets were drawing, read before they are removed.
///
/// A widget shows its field's `/V`, which is inherited: it may sit on the
/// widget itself (a merged field), on its parent, or further up. So each chain
/// is walked to the first `/V` and, separately, to the first `/DV` --- the value
/// a reader of that widget would have seen and the one it would reset to.
/// [`covered_fields`]'s value rule then takes every other field holding the
/// same answer, which is the reach §6 names and the page text never gave it.
///
/// Strings only, for [`covered_fields`]'s reason: a checkbox's `/V` is a name.
/// Bounded like `forms.rs`'s own walk up the same chain, at 32 levels with a
/// cycle guard, because `/Parent` is the document's to point anywhere.
///
/// **Before `pagetree::forget`, not after**, which is why this takes the ids
/// rather than asking the document what went: once the widget is forgotten
/// there is no chain left to walk from.
#[must_use]
pub fn widget_answers(doc: &Document, widgets: &HashSet<ObjectId>) -> Vec<String> {
    let mut ordered: Vec<ObjectId> = widgets.iter().copied().collect();
    // A set's order is not the document's; sorted so the answers come out the
    // same way on every run.
    ordered.sort_unstable();
    let mut answers: Vec<String> = Vec::new();
    for widget in ordered {
        for key in [b"V".as_slice(), b"DV".as_slice()] {
            let Some(bytes) = first_inherited_string(doc, widget, key) else {
                continue;
            };
            let answer = annots::decode_text_string(bytes);
            if !answer.trim().is_empty() && !answers.contains(&answer) {
                answers.push(answer);
            }
        }
    }
    answers
}

/// The first `key` on `start` or its `/Parent` chain, if it is a string.
///
/// A name or a number found first ends the walk with nothing: inheritance
/// stops at the first entry of the key whatever its type, and a checkbox under
/// a parent that happens to carry a string `/V` does not show that string.
fn first_inherited_string<'a>(doc: &'a Document, start: ObjectId, key: &[u8]) -> Option<&'a [u8]> {
    let mut at = start;
    let mut seen: HashSet<ObjectId> = HashSet::new();
    for _ in 0..32 {
        if !seen.insert(at) {
            return None;
        }
        let dict = doc.get_dictionary(at).ok()?;
        if let Ok(value) = dict.get(key) {
            let (_, value) = doc.dereference(value).ok()?;
            return value.as_str().ok();
        }
        at = dict.get(b"Parent").and_then(Object::as_reference).ok()?;
    }
    None
}

/// The answers a redaction's regions cover, as verification needles.
///
/// [`widget_answers`] is the writer's half: it takes the fields. This is the
/// verifier's, and it has to exist separately because the needles are fixed
/// before the write, in the coordinator, from what the workers reported ---
/// `forms::scan`'s widget list, whose `rect` is in the page's own space like
/// the planned `areas`. A widget over any area contributes its answer: the one
/// the reader typed this session when there is one, because that is what the
/// writer puts in the file before it redacts, and the file's own otherwise.
///
/// **Text answers only, and the length guard applies.** A needle is searched
/// for across the whole written file, so a short one --- `Yes`, an initial ---
/// would find itself everywhere and make every redaction on a form *not
/// verified*; [`MIN_FIELD_VALUE`] is the same judgement the removal makes. A
/// choice is left out for a second reason: its answer is one of the options,
/// and every other field offering the same list names it too.
#[must_use]
pub fn covered_answers(
    form: &forms::Form,
    page: u32,
    areas: &[Rect],
    pending: &[forms::Change],
) -> Vec<String> {
    let mut answers: Vec<String> = Vec::new();
    for widget in form.widgets.iter().filter(|widget| widget.page == page) {
        // `forms::scan` refuses a rectangle that is not finite or exceeds
        // 100,000 points, so the narrowing cannot lose one that matters.
        #[allow(clippy::cast_possible_truncation)]
        let rect = widget.rect.map(|value| value as f32);
        if !areas.iter().any(|area| overlaps(rect, *area)) {
            continue;
        }
        let value = pending
            .iter()
            .find(|change| change.object == widget.object)
            .map_or(&widget.value, |change| &change.value);
        let forms::Value::Text(answer) = value else {
            continue;
        };
        let answer = answer.trim();
        if distinctive(answer, MIN_FIELD_VALUE) && !answers.iter().any(|seen| seen == answer) {
            answers.push(answer.to_string());
        }
    }
    answers
}

/// How many field-tree nodes to walk before giving up.
///
/// A bound on the work rather than on the tree: the tree is the document's to
/// shape, and a `/Kids` naming an ancestor is one dictionary away.
///
/// **Five times `docinfo.rs`'s bound on the same tree, which this said was the
/// same number until the two walks were put side by side in `fields.rs`.** The
/// asymmetry is the right way round and worth keeping deliberate: a node this
/// walk does not reach is a form value left in a document somebody redacted,
/// and a node the properties panel does not reach is a line missing from a
/// list.
const MAX_FIELD_NODES: usize = 20_000;

/// Removes form fields, and the `/AcroForm` when nothing is left in it.
///
/// **`pagetree::forget` is the right instrument here, which is worth saying
/// after the outline.** Every structure naming a field is an *array* ---
/// `/AcroForm /Fields`, a field's `/Kids`, the page's `/Annots`, and `/CO`, the
/// calculation order --- and `forget` drops an array element by removing it,
/// leaving the array shorter and correct. The outline's chain was the exception,
/// not this. A field's `/Parent` back-pointer is the one dictionary key
/// involved, and it points *up*, so a subtree removed whole carries it away.
///
/// # Errors
///
/// Only what [`crate::pagetree::forget`] refuses: an object nested deeper than
/// the sweep's bound.
pub fn drop_fields(doc: &mut Document, doomed: &[ObjectId]) -> Result<usize, String> {
    if doomed.is_empty() {
        return Ok(0);
    }
    pagetree::forget(doc, &doomed.iter().copied().collect())?;
    drop_empty_form(doc);
    Ok(doomed.len())
}

/// Removes an `/AcroForm` with no fields left.
///
/// Dropped whole rather than kept empty, for the reason an emptied outline is:
/// a form with no fields reads as a document that never had one, and what it
/// still carries --- `/DA`, `/DR`, `/NeedAppearances` --- describes fields that
/// are gone.
fn drop_empty_form(doc: &mut Document) {
    let empty = doc
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"AcroForm").ok())
        .and_then(|object| doc.dereference(object).map(|(_, object)| object).ok())
        .and_then(|object| object.as_dict().ok().cloned())
        .is_some_and(|form| {
            form.get(b"Fields")
                .and_then(Object::as_array)
                .is_ok_and(|fields| fields.is_empty())
        });
    if empty {
        if let Ok(catalog) = doc.catalog_mut() {
            catalog.remove(b"AcroForm");
        }
    }
}

/// What a result says beside its verdict.
///
/// Two kinds of note, and they differ in when they are true. A *sizing* note
/// says how small the print is that a clean verdict vouches for, so it
/// qualifies a clean verdict and means nothing beside any other. A
/// *taken here* note says a picture was removed from one page and is still in
/// the file, which is a fact about the file whatever the verdict.
#[must_use]
pub fn notes_for(verified: bool, sizing: Vec<String>, taken_here: Vec<String>) -> Vec<String> {
    let mut notes = if verified { sizing } else { Vec::new() };
    notes.extend(taken_here);
    notes
}

/// One page's worth of redaction bookkeeping, aggregated from its region plans.
///
/// [`aggregate`]'s answer. Five things come out of one walk over the plans, and
/// they are returned together because building them separately would be four
/// more walks that could disagree with each other.
#[derive(Debug)]
pub struct PageAggregate {
    /// What a reader should be told that is not a reason to doubt the result:
    /// a picture taken off this page that the document draws elsewhere too.
    pub notes: Vec<String>,
    /// What the writer is asked to remove from this page.
    pub planned: edits::PlannedRedaction,
    /// What the OCR gate is asked to look at afterwards.
    pub gate: ocr_gate::GatePage,
    /// Objects the removal cannot take. Page numbers are attached once the output order is known.
    pub concerns: Vec<String>,
    /// The strings the removal takes, for the whole-file verification.
    pub needles: Vec<String>,
    /// How many distinct removals this page contributes: page text, form text
    /// and image draws --- the number a reader is shown before committing.
    pub shows: usize,
}

/// What one page's removal takes, counted, for a report rather than a writer.
///
/// **Read off a [`PageAggregate`] and never computed beside one**, so a count a
/// dry run prints and the removal that follows it are the same count: the
/// ordinals in [`PageAggregate::planned`] are what the writer takes, and these
/// are their lengths. `tpdf redact` is the reader; the window's review panel
/// asks per region instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSummary {
    /// The page in the file the removal reads, counted from 0.
    pub page: u32,
    /// How many regions were asked about on it.
    pub regions: usize,
    /// Text-showing operations in the page's own content that go, merged.
    pub text: usize,
    /// Text-showing operations inside Form XObjects that go, merged.
    pub form_text: usize,
    /// Image draws that go, merged.
    pub images: usize,
    /// Painted paths that go, merged.
    pub paths: usize,
    /// Painted paths cut at a region's edge, each counted once.
    pub cuts: usize,
    /// What the removed operations draw, one string per region that took any.
    ///
    /// Wider than what a region covers whenever an operation runs past it:
    /// route B takes a whole operation. This is the collateral a reader has to
    /// see, and the needles the written file is scanned for.
    pub taking: Vec<String>,
    /// What the removal cannot take, one sentence each: the reasons the file
    /// will not be called clean before anything is written.
    pub left: Vec<String>,
}

/// How many different paths a list of cuts names.
fn cut_paths(cuts: &[(usize, [f32; 4])]) -> usize {
    let mut ordinals: Vec<usize> = cuts.iter().map(|(ordinal, _)| *ordinal).collect();
    ordinals.sort_unstable();
    ordinals.dedup();
    ordinals.len()
}

fn on_page(slot: usize, messages: &[String]) -> impl Iterator<Item = String> + '_ {
    messages
        .iter()
        .map(move |message| format!("page {}: {message}", slot + 1))
}

impl PageAggregate {
    /// Object findings and shared-image notes for each placement in the written file.
    pub(crate) fn output_messages(&self, pages: &[edits::PageView]) -> (Vec<String>, Vec<String>) {
        let mut concerns = Vec::new();
        let mut notes = Vec::new();
        if !self.concerns.is_empty() || !self.notes.is_empty() {
            for (slot, page) in pages.iter().enumerate() {
                if page.source == docmodel::PageSource::Baseline(self.planned.source) {
                    concerns.extend(on_page(slot, &self.concerns));
                    notes.extend(on_page(slot, &self.notes));
                }
            }
        }
        (concerns, notes)
    }

    /// This page's counts, from the plan the writer will be handed.
    #[must_use]
    pub fn summary(&self) -> PageSummary {
        PageSummary {
            page: self.planned.source,
            regions: self.planned.areas.len(),
            text: self.planned.shows.len() + self.planned.show_cuts.len(),
            form_text: self.planned.form_shows.len(),
            // A picture is a picture to a reader, whichever stream draws it.
            images: self.planned.images.len() + self.planned.form_images.len(),
            // And a drawing is a drawing.
            paths: self.planned.paths.len() + self.planned.form_paths.whole.len(),
            cuts: cut_paths(&self.planned.cuts) + self.planned.form_paths.cut_count(),
            taking: self.planned.taking.clone(),
            left: on_page(self.planned.source as usize, &self.concerns).collect(),
        }
    }
}

/// Turns one page's region plans into what the writer, the gate and the reader need.
///
/// **Pure, and that is the point of it living here.** It performs no I/O, holds
/// no handle and asks nothing: every input is already in hand by the time it is
/// called. It used to be the body of a loop inside the Tauri command layer,
/// interleaved with the two service round-trips that fetch its arguments --- so
/// none of this arithmetic could be reached by a test, and the mutation harness
/// could not aim at it at all.
///
/// `displayed` is the reader's regions in **display** space, which is the space
/// they arrived in; `plans` has already converted them to the page's own. The
/// gate works in the first and the writer in the second, which is why both are
/// carried rather than one being derived.
///
/// `text` is the page's text before the removal, or `None` when it could not be
/// read --- which is not a refusal: the gate reports *not verified* for those
/// regions, and that is the honest answer either way.
#[must_use]
pub fn aggregate(
    page: u32,
    displayed: Vec<[f32; 4]>,
    plans: Vec<RegionPlan>,
    text: Option<&text::PageText>,
) -> PageAggregate {
    let mut concerns: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut needles: Vec<String> = Vec::new();
    let mut shows: Vec<usize> = Vec::new();
    let mut show_cuts: Vec<ShowCut> = Vec::new();
    // Every plan on a page reports the same count, because it is a fact about
    // the page rather than about the region. Taken from the last rather than
    // asserted equal across them: they come from one walk of one page in one
    // reply, so a disagreement would be a defect in the worker and not something
    // a caller can do anything about.
    let mut text_objects = 0usize;
    // One per region, kept rather than merged: they are rectangles and two of
    // them do not combine into one. The writer asks each annotation whether it
    // is over *any* of them.
    let mut areas: Vec<[f32; 4]> = Vec::new();
    // The same strings as `needles`, kept per page as well as flat. The flat
    // list verifies the written file and the per-page one reaches the writer,
    // which needs to know what a removal took in order to ask whether an outline
    // entry names it. One source, two readers --- built in the same loop so they
    // cannot come to disagree.
    let mut taken: Vec<String> = Vec::new();
    // And the lines those came out of, in full, for the carriers of a line.
    let mut lines: Vec<String> = Vec::new();
    let mut kept_spans = Vec::new();
    // The same two facts one level down: which text inside a form goes, and how
    // many text objects each form on the page holds. `form_text_objects` is a
    // property of the page like `text_objects` and is taken from the last plan
    // for the same reason.
    let mut form_shows: Vec<(usize, usize)> = Vec::new();
    let mut form_text_objects: Vec<(usize, usize)> = Vec::new();
    let mut form_images: Vec<(usize, usize)> = Vec::new();
    let mut form_image_objects: Vec<(usize, usize)> = Vec::new();
    let mut form_paths = FormPathsPlanned::default();
    // And the pictures. `image_objects` is a property of the page like
    // `text_objects` and is taken from the last plan for the same reason.
    let mut images: Vec<usize> = Vec::new();
    let mut image_objects = 0usize;
    // And the drawings, the same way.
    let mut paths: Vec<usize> = Vec::new();
    let mut path_objects = 0usize;
    // A cut is a path and the region that crosses it, so two regions over one
    // rule are two cuts of one path and neither is dropped.
    let mut cuts: Vec<(usize, [f32; 4])> = Vec::new();

    for plan in plans {
        cuts.extend(plan.cuts.iter().map(|ordinal| (*ordinal, plan.area)));
        text_objects = plan.text_objects;
        image_objects = plan.image_objects;
        images.extend(plan.images.iter().copied());
        path_objects = plan.path_objects;
        paths.extend(plan.paths.iter().copied());
        form_text_objects = plan.form_text_objects.clone();
        form_image_objects = plan.form_image_objects.clone();
        form_images.extend(plan.form_images.iter().copied());
        form_paths.objects.clone_from(&plan.form_paths.objects);
        form_paths
            .whole
            .extend(plan.form_paths.whole.iter().copied());
        form_paths.cuts.extend(
            plan.form_paths
                .cuts
                .iter()
                .map(|(at, ordinal)| (*at, *ordinal, plan.area)),
        );
        for object in &plan.unhandled {
            let concern = object.sentence();
            // One drawing across four regions is one thing to say.
            if !concerns.contains(&concern) {
                concerns.push(concern);
            }
        }
        for object in &plan.shared {
            let note = object.taken_here();
            // One picture under two regions is one thing to say.
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        shows.extend(plan.shows.iter().copied());
        show_cuts.extend(plan.show_cuts.iter().cloned());
        form_shows.extend(plan.form_shows.iter().copied());
        areas.push(plan.area);
        let line = plan.lines.trim();
        if !line.is_empty() {
            let trim = plan.lines.len() - plan.lines.trim_start().len();
            let spans = plan
                .kept_spans
                .iter()
                .filter_map(|&(a, b)| {
                    let start = a.saturating_sub(trim).min(line.len());
                    let end = b.saturating_sub(trim).min(line.len());
                    (start < end).then_some((start, end))
                })
                .collect::<Vec<_>>();
            if !spans.is_empty() {
                kept_spans.push((lines.len(), spans));
            }
            lines.push(line.to_string());
        }
        let taking = plan.taking.trim();
        if !taking.is_empty() {
            needles.push(taking.to_string());
            taken.push(taking.to_string());
        }
    }

    // Merged: two regions over one line name the same operator, and removing it
    // twice is removing it once. Sorted because `remove_shows` walks them
    // backwards and says so.
    shows.sort_unstable();
    shows.dedup();
    // A show one region takes whole goes whole, whatever another cuts from it.
    let show_cuts = merge_cuts(show_cuts, &mut shows);
    let mut total = shows.len() + show_cuts.len();
    // Merged the same way, and it matters as much: two regions over one line
    // inside a form name the same operator there too.
    form_shows.sort_unstable();
    form_shows.dedup();
    total += form_shows.len();
    // Two regions over one picture name the same `Do`, and removing it twice is
    // removing it once.
    images.sort_unstable();
    images.dedup();
    total += images.len();
    form_images.sort_unstable();
    form_images.dedup();
    total += form_images.len();
    // And two regions that each hold one drawing name the same path.
    paths.sort_unstable();
    paths.dedup();
    total += paths.len();
    // A path one region holds all of goes whole, whatever another cuts off it.
    cuts.retain(|(ordinal, _)| paths.binary_search(ordinal).is_err());
    total += cut_paths(&cuts);
    // The same three rules for the drawings inside the page's forms.
    form_paths.whole.sort_unstable();
    form_paths.whole.dedup();
    let whole = form_paths.whole.clone();
    form_paths
        .cuts
        .retain(|(at, ordinal, _)| whole.binary_search(&(*at, *ordinal)).is_err());
    total += form_paths.whole.len() + form_paths.cut_count();

    let (words, width_pt, height_pt) = match text {
        Some(text) => (ocr_gate::words_from(text), text.width_pt, text.height_pt),
        None => (Vec::new(), 0.0, 0.0),
    };
    let gate = ocr_gate::GatePage {
        unit: 1.0,
        page,
        regions: displayed,
        words,
        taking: taken.join(" "),
        width_pt,
        height_pt,
    };
    let planned = edits::PlannedRedaction {
        source: page,
        shows,
        show_cuts,
        text_objects,
        areas,
        taking: taken,
        kept_spans,
        lines,
        form_shows,
        form_images,
        form_image_objects,
        form_paths,
        form_text_objects,
        images,
        image_objects,
        paths,
        path_objects,
        cuts,
    };
    PageAggregate {
        notes,
        planned,
        gate,
        concerns,
        needles,
        shows: total,
    }
}

/// Moves each gate page from its number in the source file to its slot in the
/// written one.
///
/// **The gate reads the file the removal produced, and everything else in a
/// redaction is addressed to the file it came from.** `PlannedRedaction::source`
/// is a page of the opened document, because that is what the ordinals were
/// computed against and what `save::apply_redactions` looks up; the OCR gate is
/// the one step that reopens the *output* and renders a page of it by number.
/// Those two numbers are the same only for a plan that keeps every page in its
/// original order.
///
/// ⚠ **They had been assumed the same since the gate was written, and a
/// deletion was already enough to part them** --- delete page 1 and redact page
/// 3, and the gate rendered position 3 of a file whose redacted page is at
/// position 2. That failed *safe*, which is why it went unnoticed: the control
/// word comes from the page that was redacted, it is not on the page that gets
/// rendered, and the gate answers *not verified*. A certification thrown away
/// rather than one wrongly given. Inserting pages from another file makes the
/// same mismatch ordinary rather than rare, which is what brought it to light.
///
/// `crate::redaction_fill::output_plan` does the identical remap for the black
/// fill and has since it was written; this is that rule reaching the third
/// reader of it.
///
/// **A page the plan does not place is dropped**, not defaulted to a slot: it
/// is not in the written file, so there is nothing to render. `redaction_targets`
/// cannot produce one --- it resolves a region against the kept pages --- so
/// this arm is unreachable rather than merely correct, and it is written out
/// for the trap about a failure path that acts hardest where it knows least.
///
/// **The first slot when a baseline page is placed twice**, which is the only
/// arm with a choice in it. Two positions showing one page of the file are one
/// page *object*, so the removal takes the content from both and either renders
/// the same pixels; a second gate page would judge the same image twice.
#[must_use]
pub fn gate_at_output_slots(
    pages: &[edits::PageView],
    gate: Vec<ocr_gate::GatePage>,
) -> Vec<ocr_gate::GatePage> {
    gate.into_iter()
        .filter_map(|mut one| {
            let slot = pages
                .iter()
                .position(|page| page.source == docmodel::PageSource::Baseline(one.page))?;
            one.page = u32::try_from(slot).ok()?;
            Some(one)
        })
        .collect()
}

/// What to add to a redaction's reasons when the scan found a word and the
/// document holds pages from another file.
///
/// **Only when something was found**, which is the whole care in it. A sentence
/// added to every redaction in such a document would make `redact::Applied`
/// report *not verified* for every one of them --- `verified` is
/// `why.is_empty()` --- and that is the document-wide refusal arriving again
/// wearing a different coat. When the scan finds nothing the file is exactly as
/// certifiable as it would be without the inserted pages, and it says so.
///
/// **And it adds a sentence rather than removing one.** The finding stays: a
/// word the scan can still see is reported as still in the file, because that is
/// what was measured. What this says is the thing the scan structurally cannot
/// --- `verify::scan` reads the whole output and never says which page a hit was
/// on, so a reader looking at *"4711-0815 is still in the file"* cannot tell a
/// removal that failed from a second copy somewhere else. That ambiguity is not
/// new and is not about imports: it is already true of the document's own page
/// five, and `verify`'s `a_needle_on_another_page_reads_as_still_in_the_file` is
/// the measurement that says so. What *is* new is that some of the pages it
/// covers were never the reader's to redact, so the count of them is worth
/// stating.
///
/// Every clause is provable at the point it is written. The inserted pages were
/// not marked --- [`crate::docmodel::Refusal::RedactionOnImportedPage`] is why
/// --- and nothing in the write touches one: `save::apply_redactions` addresses
/// baseline page objects and `merge::import` copies the rest across untouched.
/// Nothing here claims the removal worked, which the scan has just said it
/// cannot show.
///
/// ⚠ **`placed` was added on 2026-09-21 and it narrows this to what is still
/// true.** The sentence's first clause --- *the scan does not say which page a
/// word is on* --- was a statement about `verify::scan`, and since that day the
/// scan says so whenever a page can be earned. Leaving the note unconditional
/// would have made it the thing it was written to avoid being: a sentence added
/// to a report that is not about the report's contents, keeping `verified`
/// false on the strength of a blindness that is no longer there. So it speaks
/// only when at least one finding went unplaced, which is exactly when its
/// first clause is a fact rather than a memory.
#[must_use]
pub fn inserted_pages_note(
    inserted: usize,
    found: &std::collections::BTreeSet<String>,
    placed: bool,
) -> Option<String> {
    if inserted == 0 || found.is_empty() || placed {
        return None;
    }
    Some(said!(
        "the scan reads the whole file and could not say which page every word above is on, \
         and this document holds {inserted} page(s) inserted from another document --- no \
         region was marked on any of them and nothing in the write changed them, so a word \
         reported above may be a second copy sitting on one of those pages"
    ))
}

/// How long a searched-for piece has to be before finding it means something.
pub const SHORT_NEEDLE: usize = 2;

/// Why a piece of one or two characters cannot be cleared, when one was found.
///
/// **The verdict is unchanged, and this says why it cannot change.** The scan
/// reads the whole file for what a region took. A region that took a single
/// digit or a comma gives it `4` or `,` to look for, and a page's content is
/// full of both: its coordinates are numbers and its other sentences have
/// commas. So the piece is always found, the copy is always *not verified*,
/// and before this sentence a reader could not tell that from a removal that
/// failed. It was met on 2026-10-11, when a hit on `4,250.00` was cut into
/// three regions; that cut is repaired in `cli/regions.rs`, and a box drawn
/// over one character, or a pattern such as `\d`, still gets here.
///
/// It names the pieces, so the reader can see which finding it is about, and
/// says what would get an answer. It does not say the piece is gone: nothing
/// established that.
#[must_use]
pub fn short_needle_note(report: &verify::Report) -> Option<String> {
    let short: Vec<String> = report
        .found
        .iter()
        .filter(|needle| needle.chars().count() <= SHORT_NEEDLE)
        .map(|needle| format!("\"{needle}\""))
        .collect();
    if short.is_empty() {
        return None;
    }
    Some(said!(
        "{words} is too short to be told apart from the rest of the file: the check reads the whole \
         file, where one or two characters also occur in the page's own numbers and other \
         text, so it cannot say whether the marked one was removed --- mark the whole word or \
         number to get an answer", words = short.join(", ")))
}

/// How to read the findings against the pages the reader actually marked.
///
/// **The caller-side half of attribution, and only the caller has both facts.**
/// `verify::scan` knows where a surviving word is, in slots of the file it just
/// read; only the command knows which of those slots carry a region somebody
/// marked, because that mapping is `gate_at_output_slots`' and is made from the
/// plan. Neither half is a sentence on its own: a page number with nothing to
/// compare it against is trivia, and *"the pages you marked are clean"* with no
/// page numbers behind it is a claim.
///
/// **Silent unless every finding was placed.** [`crate::verify::Report::placed`]
/// is `all` and not `any` for the reason this function is the only consumer of:
/// one word the walk would not place makes the whole comparison unsound, since
/// the unplaced one could be sitting on the marked page. When that happens this
/// says nothing and the reasons stay as the scan wrote them --- which is the
/// same rule [`inserted_pages_note`] follows from the other side.
///
/// A match identifies a page, not which copy of the word survived. Omitted
/// locations prevent a negative conclusion even if every word was placed.
#[must_use]
pub fn marked_pages_note(report: &verify::Report, marked: &[u32]) -> Option<String> {
    if !report.placed() {
        return None;
    }
    // Nothing to read against the pages when every finding is a piece too
    // short to mean anything: *the removal did not take it there* would be a
    // claim about a `4` that is on every page. [`short_needle_note`] speaks.
    if report
        .found
        .iter()
        .all(|needle| needle.chars().count() <= SHORT_NEEDLE)
    {
        return None;
    }
    let marked: std::collections::BTreeSet<u32> = marked.iter().copied().collect();
    let mut hit = std::collections::BTreeSet::new();
    let mut complete = true;
    for needle in &report.found {
        let Some(verify::Located::Pages(placed)) = report.located.get(needle) else {
            continue; // placed() above requires a page list for every finding.
        };
        let meaningful = needle.chars().count() > SHORT_NEEDLE;
        complete &=
            placed.more == 0 && (meaningful || placed.pages.iter().all(|p| !marked.contains(p)));
        if meaningful {
            hit.extend(placed.pages.iter().copied().filter(|p| marked.contains(p)));
        }
    }
    if !hit.is_empty() {
        return Some(said!(
            "a word reported above is still on {pages}, where regions were marked for removal",
            pages = verify::Placed::of(&hit).sentence()
        ));
    }
    if !complete {
        return None;
    }
    Some(match marked.is_empty() {
        true => said!("every word reported above is on a page no region was marked on"),
        false => said!(
            "every word reported above is on a page no region was marked on --- {pages} carried the \
             regions, and none of them carries any of those words", pages = verify::Placed::of(&marked).sentence()),
    })
}

mod glyph_cut;
pub use glyph_cut::{
    after_cuts, cut_shows, cut_within, merge_cuts, show_facts, ShowCut, ShowFacts,
};

#[cfg(test)]
mod form_image_tests;
#[cfg(test)]
mod form_path_tests;
#[cfg(test)]
mod form_shadow_tests;
#[cfg(test)]
mod inline_field_tests;
#[cfg(test)]
mod resource_tests;
#[cfg(test)]
mod tree_bound_tests;

#[cfg(test)]
mod tests {

    /// A text widget on `page` at `rect`, for [`super::covered_answers`].
    fn widget(
        object: u32,
        page: u32,
        rect: [f64; 4],
        value: crate::forms::Value,
    ) -> crate::forms::Widget {
        crate::forms::Widget {
            unit: 1.0,
            object: (object, 0),
            widget: (object, 0),
            page,
            rect,
            display_rect: [0.0; 4],
            name: String::new(),
            value,
            control: crate::forms::Control::Text,
            multiline: false,
            max_length: None,
            reason: None,
            hidden: false,
            tooltip: String::new(),
            required: false,
            read_only: false,
            align: crate::forms::Align::Left,
            text_size: None,
            default_value: String::new(),
            turns: 0,
        }
    }

    /// The answer a region covers is a needle, and the scan finds a copy of it.
    ///
    /// The verifier's half of the multi-widget fix: before it, no needle ever
    /// named a form answer, so a field that kept one was reported verified.
    /// Each widget here exists so that one clause decides it --- far away, on
    /// another page, too short, and one whose answer the reader replaced this
    /// session, which is what the writer puts in the file before it redacts.
    #[test]
    fn a_covered_answer_is_a_needle_and_a_surviving_copy_is_not_verified() {
        use crate::forms::{Change, Form, Value};
        let text = |value: &str| Value::Text(value.to_string());
        let form = Form {
            widgets: vec![
                widget(1, 0, [100.0, 100.0, 200.0, 120.0], text("COVERED-ANSWER")),
                widget(2, 0, [400.0, 700.0, 500.0, 720.0], text("FAR-ANSWER")),
                widget(3, 1, [100.0, 100.0, 200.0, 120.0], text("OTHER-PAGE")),
                widget(4, 0, [100.0, 130.0, 200.0, 150.0], text("NO")),
                widget(5, 0, [100.0, 155.0, 200.0, 170.0], text("FILE-VALUE")),
            ],
        };
        let pending = vec![Change {
            object: (5, 0),
            value: text("TYPED-ANSWER"),
        }];
        let needles = super::covered_answers(&form, 0, &[[90.0, 90.0, 210.0, 175.0]], &pending);
        assert_eq!(needles, vec!["COVERED-ANSWER", "TYPED-ANSWER"]);

        // A written file in which one of them survived, as a field value.
        let mut doc = lopdf::Document::with_version("1.7");
        let field = doc.add_object(lopdf::dictionary! {
            "FT" => "Tx", "V" => lopdf::Object::string_literal("COVERED-ANSWER"),
        });
        let form = doc.add_object(lopdf::dictionary! { "Fields" => vec![field.into()] });
        let pages = doc.add_object(lopdf::dictionary! {
            "Type" => "Pages", "Kids" => Vec::<lopdf::Object>::new(), "Count" => 0,
        });
        let catalog = doc.add_object(lopdf::dictionary! {
            "Type" => "Catalog", "Pages" => pages, "AcroForm" => form,
        });
        doc.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("serialise");
        let report = crate::verify::scan(&bytes, &needles, None);
        assert!(
            !matches!(report.verdict(), crate::verify::Verdict::Verified),
            "an answer still in the file is not a clean redaction"
        );
    }

    /// `aggregate`'s fixtures: one plan, with everything empty but what a test sets.
    fn plan_of(shows: &[usize], taking: &str) -> super::RegionPlan {
        super::RegionPlan {
            lines: String::new(),
            kept_spans: Vec::new(),
            show_cuts: Vec::new(),
            form_paths: Default::default(),
            shared: Vec::new(),
            shows: shows.to_vec(),
            text_objects: 9,
            images: Vec::new(),
            image_objects: 0,
            paths: Vec::new(),
            path_objects: 0,
            cuts: Vec::new(),
            form_shows: Vec::new(),
            form_images: Vec::new(),
            form_image_objects: Vec::new(),
            form_text_objects: Vec::new(),
            area: [1.0, 2.0, 3.0, 4.0],
            taking: taking.to_string(),
            unhandled: Vec::new(),
        }
    }

    /// Two regions over one line name one operator, and it is counted once.
    ///
    /// **The number a reader is shown before committing.** Removing an operator
    /// twice is removing it once, so a page with two overlapping regions must
    /// not report two --- and the count is what tells somebody how much of their
    /// document is about to change.
    #[test]
    fn two_regions_over_one_line_are_one_removal() {
        let one = super::aggregate(
            0,
            vec![[0.0; 4], [0.0; 4]],
            vec![plan_of(&[4, 7], "alpha"), plan_of(&[7, 9], "beta")],
            None,
        );
        assert_eq!(
            one.planned.shows,
            vec![4, 7, 9],
            "the operators are merged and sorted --- `remove_shows` walks them backwards"
        );
        assert_eq!(one.shows, 3, "and counted once each");
    }

    /// Form text is merged the same way, and adds to the same total.
    ///
    /// Its own test rather than another assertion in the one above: the two
    /// deduplications are separate statements, and a fixture that exercised both
    /// at once could not say which of them a surviving mutation had broken.
    #[test]
    fn text_inside_a_form_is_merged_and_counted_too() {
        let mut first = plan_of(&[], "");
        first.form_shows = vec![(2, 5), (2, 6)];
        let mut second = plan_of(&[], "");
        second.form_shows = vec![(2, 6)];
        let one = super::aggregate(0, vec![[0.0; 4]], vec![first, second], None);
        assert_eq!(one.planned.form_shows, vec![(2, 5), (2, 6)]);
        assert_eq!(
            one.shows, 2,
            "page text and form text land in one number, because a reader is being told how \
             many removals there are rather than where they live"
        );
    }

    #[test]
    fn image_draws_are_merged_and_counted_without_a_text_layer() {
        let mut first = plan_of(&[], "");
        first.images = vec![4, 1];
        first.image_objects = 8;
        let mut second = plan_of(&[], "");
        second.images = vec![4, 7];
        second.image_objects = 8;
        let one = super::aggregate(0, vec![[0.0; 4]; 2], vec![first, second], None);
        assert_eq!(one.planned.images, vec![1, 4, 7]);
        assert_eq!(
            one.shows, 3,
            "image-only removals must not be reported as zero"
        );
        assert!(one.needles.is_empty());
    }

    #[test]
    fn removal_count_adds_images_page_text_and_form_text() {
        let mut plan = plan_of(&[1], "synthetic");
        plan.form_shows = vec![(1, 1)];
        plan.images = vec![1];
        plan.image_objects = 2;
        let one = super::aggregate(0, vec![[0.0; 4]], vec![plan], None);
        assert_eq!(
            one.shows, 3,
            "matching ordinals name different kinds of removals"
        );
    }

    /// What the removal takes reaches two readers, and they cannot disagree.
    ///
    /// The flat `needles` list verifies the written file; the gate's `taking`
    /// string is what the OCR control is chosen from. Built from one walk, so a
    /// page cannot verify one thing and check another.
    #[test]
    fn what_is_taken_reaches_both_the_verifier_and_the_gate() {
        let one = super::aggregate(
            0,
            vec![[0.0; 4]],
            vec![plan_of(&[1], "alpha"), plan_of(&[2], "  beta  ")],
            None,
        );
        assert_eq!(one.needles, vec!["alpha", "beta"], "trimmed, and in order");
        assert_eq!(one.planned.taking, vec!["alpha", "beta"]);
        assert_eq!(one.gate.taking, "alpha beta");
    }

    /// A cut takes part of a line. What goes is what the file is searched
    /// for; the line it came out of is what a bookmark is compared with.
    #[test]
    fn a_cut_is_counted_and_carries_its_line_beside_what_it_takes() {
        let cut = |ordinal, take: &[usize]| super::ShowCut {
            ordinal,
            pens: vec![0.0, 500.0, 1000.0],
            tail: None,
            take: take.to_vec(),
        };
        let mut first = plan_of(&[4], "one 123");
        first.lines = "one  account 123 end ".to_string();
        first.show_cuts = vec![cut(6, &[0])];
        let mut second = plan_of(&[], "45");
        second.lines = "   ".to_string();
        second.show_cuts = vec![cut(6, &[2]), cut(4, &[1])];
        let one = super::aggregate(0, vec![[0.0; 4], [0.0; 4]], vec![first, second], None);

        assert_eq!(one.planned.shows, vec![4]);
        assert_eq!(
            one.planned.show_cuts,
            vec![cut(6, &[0, 2])],
            "two regions cut show 6 once, and show 4 goes whole so it is not also cut"
        );
        assert_eq!(one.shows, 2, "one whole removal and one cut");
        assert_eq!(one.planned.taking, vec!["one 123", "45"]);
        assert_eq!(
            one.planned.lines,
            vec!["one  account 123 end"],
            "trimmed, and a region with no line adds none"
        );
    }

    /// A plan that takes nothing contributes no needle.
    ///
    /// The control for the test above. An empty string in `needles` would be
    /// found in every file ever written, so the verification would report a leak
    /// on a perfectly clean redaction.
    #[test]
    fn a_region_that_takes_no_text_adds_no_needle() {
        let one = super::aggregate(0, vec![[0.0; 4]], vec![plan_of(&[1], "   ")], None);
        assert!(one.needles.is_empty(), "{:?}", one.needles);
        assert!(one.planned.taking.is_empty());
        assert_eq!(one.gate.taking, "");
    }

    /// An object the removal cannot take is reported with the page a reader sees.
    ///
    /// One-based, because the reader's page 1 is the model's page 0 and a
    /// concern naming the wrong page sends somebody to look at the wrong sheet.
    #[test]
    fn an_object_that_cannot_be_removed_names_the_readers_page_number() {
        let mut plan = plan_of(&[1], "alpha");
        plan.unhandled = vec![super::Unhandled {
            at: 3,
            kind: "image".to_string(),
            drawn: None,
        }];
        let one = super::aggregate(6, vec![[0.0; 4]], vec![plan], None);
        let original = view(6, crate::docmodel::PageSource::Baseline(6));
        let neighbour = view(0, crate::docmodel::PageSource::Baseline(0));
        let first = one.output_messages(&[original]).0;
        assert_eq!(first.len(), 1);
        assert!(first[0].starts_with("page 1: "));
        let second = one.output_messages(&[neighbour, original]).0;
        assert!(second[0].starts_with("page 2: "));
        assert!(one.output_messages(&[neighbour]).0.is_empty());
    }

    /// One object left under two regions is reported once.
    ///
    /// Until 26.12.6 it was said once per region, so three drawings behind
    /// four marks filled the window with twelve sentences. The second object
    /// is the control: a different one is still said.
    #[test]
    fn an_object_left_under_two_regions_is_said_once() {
        let left = |at| super::Unhandled {
            at,
            kind: "path".to_string(),
            drawn: None,
        };
        let mut first = plan_of(&[1], "alpha");
        first.unhandled = vec![left(3)];
        let mut second = plan_of(&[2], "beta");
        second.unhandled = vec![left(3), left(4)];
        let one = super::aggregate(0, vec![[0.0; 4]; 2], vec![first, second], None);
        let original = view(0, crate::docmodel::PageSource::Baseline(0));
        let said = one.output_messages(&[original]).0;
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].starts_with("page 1: object 3 "));
        assert!(said[1].starts_with("page 1: object 4 "));
        assert_eq!(one.summary().left.len(), 2);
    }

    /// A page whose text could not be read is not a refusal.
    ///
    /// The gate reports *not verified* for its regions, which is the honest
    /// answer; what must not happen is the aggregation failing and taking the
    /// whole redaction with it.
    #[test]
    fn a_page_whose_text_is_unreadable_still_produces_a_gate_page() {
        let one = super::aggregate(
            2,
            vec![[1.0, 2.0, 3.0, 4.0]],
            vec![plan_of(&[1], "x")],
            None,
        );
        assert_eq!(one.gate.page, 2);
        assert_eq!(one.gate.regions, vec![[1.0, 2.0, 3.0, 4.0]]);
        assert!(one.gate.words.is_empty());
        assert_eq!(one.gate.width_pt, 0.0);
        assert_eq!(one.gate.height_pt, 0.0);
    }

    /// The regions the gate is given are the reader's, in display space.
    ///
    /// `plans` has already converted them to the page's own space, so handing
    /// the gate the plan's rectangles would put every control somewhere else on
    /// the page. Two spaces, and only one of them is the one the marks are in.
    #[test]
    fn the_gate_gets_the_display_space_regions_rather_than_the_plans() {
        let mut plan = plan_of(&[1], "x");
        plan.area = [90.0, 91.0, 92.0, 93.0];
        let one = super::aggregate(0, vec![[5.0, 6.0, 7.0, 8.0]], vec![plan], None);
        assert_eq!(one.gate.regions, vec![[5.0, 6.0, 7.0, 8.0]]);
        assert_eq!(
            one.planned.areas,
            vec![[90.0, 91.0, 92.0, 93.0]],
            "and the writer gets the page's own"
        );
    }

    use super::{
        aggregate, covered, covered_annots, cut_crossing, leave_shared, leave_unplaced,
        makes_text_object, overlaps, painted_path_count, painted_paths, parent_tree_entry,
        path_clips, path_drawings, rect_of, remove_form_shows, remove_images, remove_paths,
        remove_shows, shared_draws, take_inline_annots, take_paths, FormObject, FormOther,
        FormText, PageObject, Plan, RegionPlan, SharedDraws, Unhandled, CLIP_PATH,
        MAX_CONTENT_BYTES, UNPLACED_PATH,
    };
    use lopdf::content::Content;
    use lopdf::{dictionary, Dictionary, Document, Object, Stream};

    fn text(bounds: [f32; 4]) -> PageObject {
        PageObject {
            bounds,
            kind: "text".to_string(),
        }
    }

    fn image(bounds: [f32; 4]) -> PageObject {
        PageObject {
            bounds,
            kind: "image".to_string(),
        }
    }

    /// A one-page document whose content stream is exactly `stream`.
    ///
    /// Built rather than loaded: these checks are about which *operator* is
    /// removed, and a fixture would make every assertion depend on what some
    /// generator happened to emit. `docs/TRAPS.md` records a hand-built fixture
    /// agreeing with its author, so nothing here asserts anything a real
    /// document decides --- the corpus control for that lives in the probe.
    fn one_page(stream: &str) -> (Document, lopdf::ObjectId) {
        let mut doc = Document::with_version("1.7");
        let content = doc.add_object(Stream::new(dictionary! {}, stream.as_bytes().to_vec()));
        let pages_id = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page.into()],
                "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog);
        (doc, page)
    }

    fn form_object(bounds: [f32; 4]) -> PageObject {
        PageObject {
            bounds,
            kind: "form".to_string(),
        }
    }

    fn form(at: usize, text: &[[f32; 4]]) -> FormObject {
        FormObject {
            paths: Vec::new(),
            at,
            text: text
                .iter()
                .map(|bounds| FormText {
                    bounds: *bounds,
                    draws: String::new(),
                })
                .collect(),
            images: Vec::new(),
            unreachable: Vec::new(),
        }
    }

    /// A page drawing `forms` XObjects, each holding `lines` show operators.
    ///
    /// The forms are separate objects, so a check can say which stream a removal
    /// touched --- and the page's own content is a `Do` per form and nothing
    /// else, which is what makes the order the correspondence depends on
    /// visible in the fixture rather than an accident of it.
    fn page_with_forms(
        forms: usize,
        lines: usize,
    ) -> (Document, lopdf::ObjectId, Vec<lopdf::ObjectId>) {
        let mut doc = Document::with_version("1.7");
        let mut ids = Vec::new();
        let mut xobjects = Dictionary::new();
        let mut drawn = String::new();
        for at in 0..forms {
            let body: String = (0..lines)
                .map(|line| format!("BT (f{at}L{line}) Tj ET\n"))
                .collect();
            let id = doc.add_object(Stream::new(
                dictionary! { "Type" => "XObject", "Subtype" => "Form" },
                body.into_bytes(),
            ));
            xobjects.set(format!("Fm{at}"), Object::Reference(id));
            drawn.push_str(&format!("/Fm{at} Do\n"));
            ids.push(id);
        }
        let content = doc.add_object(Stream::new(dictionary! {}, drawn.into_bytes()));
        let pages_id = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content,
            "Resources" => dictionary! { "XObject" => Object::Dictionary(xobjects) },
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page.into()],
                "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        (doc, page, ids)
    }

    /// What one form's stream still draws, in order.
    fn form_says(doc: &Document, id: lopdf::ObjectId) -> Vec<String> {
        let stream = doc.get_object(id).unwrap().as_stream().unwrap();
        let body = stream
            .decompressed_content()
            .unwrap_or(stream.content.clone());
        Content::decode(&body)
            .expect("decode")
            .operations
            .into_iter()
            .filter(|operation| is_show(&operation.operator))
            .filter_map(|operation| match operation.operands.first() {
                Some(Object::String(bytes, _)) => Some(String::from_utf8_lossy(bytes).into_owned()),
                _ => None,
            })
            .collect()
    }

    /// A page drawing `n` images, each its own object with its own marker byte.
    fn page_with_images(n: usize) -> (Document, lopdf::ObjectId, Vec<lopdf::ObjectId>) {
        let mut doc = Document::with_version("1.7");
        let mut ids = Vec::new();
        let mut xobjects = Dictionary::new();
        let mut drawn = String::new();
        for at in 0..n {
            let id = doc.add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Image",
                    "Width" => 1,
                    "Height" => 1,
                },
                vec![at as u8; 3],
            ));
            xobjects.set(format!("Im{at}"), Object::Reference(id));
            drawn.push_str(&format!("q 1 0 0 1 0 0 cm /Im{at} Do Q\n"));
            ids.push(id);
        }
        let content = doc.add_object(Stream::new(dictionary! {}, drawn.into_bytes()));
        let pages_id = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content,
            "Resources" => dictionary! { "XObject" => Object::Dictionary(xobjects) },
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page.into()],
                "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        (doc, page, ids)
    }

    /// The XObject names a page's resources still list.
    fn resource_names(doc: &Document, page: lopdf::ObjectId) -> Vec<String> {
        let (resources, _) = doc.get_page_resources(page).expect("resources");
        let Some(dict) = resources else {
            return Vec::new();
        };
        let xobjects = dict
            .get(b"XObject")
            .and_then(|value| doc.dereference(value).map(|(_, v)| v))
            .and_then(Object::as_dict)
            .expect("xobjects");
        let mut out: Vec<String> = xobjects
            .iter()
            .map(|(name, _)| String::from_utf8_lossy(name).into_owned())
            .collect();
        out.sort();
        out
    }

    fn image_at(bounds: [f32; 4]) -> PageObject {
        PageObject {
            bounds,
            kind: "image".to_string(),
        }
    }

    #[test]
    fn a_region_over_an_image_names_it_rather_than_refusing() {
        // Until 2026-08-27 this was `unhandled`, which is a redaction that does
        // nothing on a scanned page.
        let objects = [image_at([0.0, 0.0, 100.0, 100.0])];
        let plan = covered(&objects, &[], [10.0, 10.0, 20.0, 20.0]);
        assert_eq!(plan.images, vec![0]);
        assert!(plan.unhandled.is_empty());
        assert!(plan.is_complete());
    }

    #[test]
    fn an_image_ordinal_counts_images_and_not_every_object() {
        // The counter advances on every image whether or not the region covers
        // it, or the second picture on a page would be named as the first.
        let objects = [
            text([0.0, 0.0, 10.0, 10.0]),
            image_at([0.0, 0.0, 10.0, 10.0]),
            text([0.0, 0.0, 10.0, 10.0]),
            image_at([0.0, 50.0, 100.0, 100.0]),
        ];
        let plan = covered(&objects, &[], [10.0, 60.0, 20.0, 70.0]);
        assert_eq!(
            plan.images,
            vec![1],
            "the second image, not the fourth object"
        );
        assert!(plan.shows.is_empty());
    }

    #[test]
    fn a_region_that_misses_the_picture_does_not_name_it() {
        let objects = [image_at([0.0, 0.0, 10.0, 10.0])];
        assert_eq!(
            covered(&objects, &[], [500.0, 500.0, 600.0, 600.0]),
            Plan::default()
        );
    }

    /// A second page naming the same XObject, which is what makes it shared.
    fn also_named_by_a_second_page(doc: &mut Document, name: &str, id: lopdf::ObjectId) {
        doc.add_object(dictionary! {
            "Type" => "Page",
            "Resources" => dictionary! {
                "XObject" => dictionary! { name => Object::Reference(id) }
            },
        });
    }

    #[test]
    fn a_picture_this_page_alone_draws_is_not_reported_as_shared() {
        // The control for every check below. Without it a `shared_draws` that
        // answered `Some` for everything would pass them all, and every picture
        // in every document would silently stop being removable.
        let (doc, page, _) = page_with_images(2);
        let shared = shared_draws(&doc, page, 2, 0);
        assert_eq!(shared.images, vec![None, None]);
    }

    #[test]
    fn a_picture_a_second_page_also_names_is_counted() {
        let (mut doc, page, ids) = page_with_images(2);
        also_named_by_a_second_page(&mut doc, "Im1", ids[1]);
        let shared = shared_draws(&doc, page, 2, 0);
        assert_eq!(
            shared.images,
            vec![None, Some(2)],
            "the second picture is the shared one, and the first is untouched"
        );
    }

    #[test]
    fn a_picture_drawn_twice_by_this_page_is_counted() {
        // The shape a reference count cannot see: one entry in the resource
        // dictionary and two `Do` operations.
        let (mut doc, page, _) = page_with_images(1);
        let content = doc
            .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
            .unwrap();
        let mut twice = content.clone();
        twice.extend_from_slice(&content);
        doc.change_page_content(page, twice).unwrap();
        assert_eq!(
            shared_draws(&doc, page, 2, 0).images,
            vec![Some(2), Some(2)]
        );
    }

    #[test]
    fn an_image_count_that_disagrees_answers_nothing_at_all() {
        // The safe direction, and it is the whole reason `None` means both
        // *drawn once* and *could not answer*: `remove_images` asks again with
        // the document in hand and refuses on the same disagreement, so an
        // answer this could not give leaves that refusal standing rather than
        // promising a removal.
        let (mut doc, page, ids) = page_with_images(2);
        also_named_by_a_second_page(&mut doc, "Im1", ids[1]);
        assert_eq!(
            shared_draws(&doc, page, 5, 0).images,
            vec![None; 5],
            "a shared picture is not reported when the positions are in doubt"
        );
    }

    #[test]
    fn a_form_a_second_page_also_names_is_counted() {
        let (mut doc, page, ids) = page_with_forms(2, 1);
        also_named_by_a_second_page(&mut doc, "Fm0", ids[0]);
        let shared = shared_draws(&doc, page, 0, 2);
        assert_eq!(shared.forms, vec![Some(2), None]);
    }

    #[test]
    fn a_picture_drawn_elsewhere_too_is_taken_off_this_page_and_said_to_stay() {
        // A logo repeated on every page. First the *writer* refused it, which
        // took the region's words with it; then it was left where it was and
        // reported, which meant it could not be redacted on any page. Its draw
        // on this page goes now, and what is said is that the picture itself
        // is still in the file.
        let objects = [image_at([0.0, 0.0, 100.0, 100.0])];
        let mut plan = covered(&objects, &[], [10.0, 10.0, 20.0, 20.0]);
        let shared = SharedDraws {
            form_images: Vec::new(),
            images: vec![Some(22)],
            forms: Vec::new(),
        };
        leave_shared(&mut plan, &shared, &objects, &[]);
        assert_eq!(plan.images, vec![0], "its draw here is removed");
        assert_eq!(
            plan.shared,
            vec![Unhandled {
                at: 0,
                kind: "image".to_string(),
                drawn: Some(22),
            }],
            "and the count that explains what stays reaches the reader"
        );
        assert!(
            plan.is_complete(),
            "nothing the region covers is left on this page"
        );
        let said = plan.shared[0].taken_here();
        assert!(
            said.contains("draws 22 time(s)")
                && said.contains("Placements outside the marked regions remain")
        );
        assert!(!said.contains("still in the file"), "{said}");
    }

    #[test]
    fn a_picture_that_is_not_shared_is_left_in_the_plan() {
        // The control. A `leave_shared` that emptied `images` unconditionally
        // would pass the check above and remove no picture from any document.
        let objects = [image_at([0.0, 0.0, 100.0, 100.0])];
        let mut plan = covered(&objects, &[], [10.0, 10.0, 20.0, 20.0]);
        leave_shared(&mut plan, &SharedDraws::unknown(1, 0), &objects, &[]);
        assert_eq!(plan.images, vec![0]);
        assert!(plan.shared.is_empty(), "and nothing is said to stay");
        assert!(plan.unhandled.is_empty());
    }

    #[test]
    fn a_note_names_the_page_object_rather_than_the_image_ordinal() {
        // The two are different numbers and the reader's is the first. A page
        // whose only picture is its fourth object says object 3, not image 0
        // -- which is the same translation `Unhandled::at` carries everywhere
        // else.
        let objects = [
            text([0.0, 0.0, 10.0, 10.0]),
            text([0.0, 0.0, 10.0, 10.0]),
            text([0.0, 0.0, 10.0, 10.0]),
            image_at([0.0, 0.0, 100.0, 100.0]),
        ];
        let mut plan = covered(&objects, &[], [10.0, 10.0, 20.0, 20.0]);
        let shared = SharedDraws {
            form_images: Vec::new(),
            images: vec![Some(3)],
            forms: Vec::new(),
        };
        leave_shared(&mut plan, &shared, &objects, &[]);
        assert_eq!(plan.shared[0].at, 3);
    }

    #[test]
    fn a_shared_form_is_one_finding_however_many_of_its_lines_are_covered() {
        // A form's stream belongs to the form, so a region covering three of
        // its lines is one thing that cannot be done rather than three.
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [form(
            0,
            &[
                [0.0, 0.0, 50.0, 10.0],
                [0.0, 10.0, 50.0, 20.0],
                [0.0, 20.0, 50.0, 30.0],
            ],
        )];
        let mut plan = covered(&objects, &forms, [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(plan.form_shows.len(), 3, "the region covers three lines");
        let shared = SharedDraws {
            form_images: Vec::new(),
            images: Vec::new(),
            forms: vec![Some(4)],
        };
        leave_shared(&mut plan, &shared, &objects, &forms);
        assert!(plan.form_shows.is_empty());
        assert_eq!(
            plan.unhandled,
            vec![Unhandled {
                at: 0,
                kind: "form".to_string(),
                drawn: Some(4),
            }]
        );
    }

    #[test]
    fn a_shared_form_does_not_take_another_forms_lines_with_it() {
        // The control for the one above: the entries dropped are the ones
        // carrying that form's position, not every entry on the page.
        let objects = [
            form_object([0.0, 0.0, 100.0, 40.0]),
            form_object([0.0, 50.0, 100.0, 90.0]),
        ];
        let forms = [
            form(0, &[[0.0, 0.0, 50.0, 10.0]]),
            form(1, &[[0.0, 50.0, 50.0, 60.0]]),
        ];
        let mut plan = covered(&objects, &forms, [0.0, 0.0, 100.0, 100.0]);
        let shared = SharedDraws {
            form_images: Vec::new(),
            images: Vec::new(),
            forms: vec![Some(4), None],
        };
        leave_shared(&mut plan, &shared, &objects, &forms);
        assert_eq!(plan.form_shows, vec![(1, 0)]);
        assert_eq!(plan.unhandled.len(), 1);
    }

    #[test]
    fn findings_stay_in_page_order_when_a_shared_one_joins_them() {
        // A reader checks a page from the top, and the sort is what keeps a
        // finding appended here from landing after one `covered` reported for
        // an object further down. The shared thing is a form: a shared picture
        // is no finding any more.
        let objects = [
            form_object([0.0, 0.0, 100.0, 100.0]),
            PageObject {
                bounds: [0.0, 0.0, 100.0, 100.0],
                kind: "shading".to_string(),
            },
        ];
        let forms = [form(0, &[[0.0, 0.0, 50.0, 50.0]])];
        let mut plan = covered(&objects, &forms, [10.0, 10.0, 20.0, 20.0]);
        assert_eq!(plan.unhandled[0].at, 1, "the shading, reported on its own");
        let shared = SharedDraws {
            form_images: Vec::new(),
            images: Vec::new(),
            forms: vec![Some(2)],
        };
        leave_shared(&mut plan, &shared, &objects, &forms);
        assert_eq!(
            plan.unhandled.iter().map(|one| one.at).collect::<Vec<_>>(),
            vec![0, 1]
        );
    }

    #[test]
    fn a_repeated_object_says_why_it_stayed_and_an_ordinary_one_does_not() {
        // Two reasons an object is left and only one of them is about this
        // document. The sentences have to differ, or the verdict tells a reader
        // that tpdf cannot handle their letterhead.
        let repeated = Unhandled {
            at: 3,
            kind: "image".to_string(),
            drawn: Some(22),
        };
        assert!(repeated
            .sentence()
            .starts_with("object 3 is a picture drawn 22 time(s)"));
        assert!(repeated.sentence().contains("every other copy"));
        let ordinary = Unhandled {
            at: 3,
            kind: "shading".to_string(),
            drawn: None,
        };
        assert!(!ordinary.sentence().contains("copy"));
        assert_eq!(
            ordinary.sentence(),
            "object 3 is a colour gradient that overlaps the region and was left in place"
        );
        // No kind is printed as the program spells it, a later one included.
        for (kind, what) in [
            ("form", "a reusable block of content"),
            ("unsupported", "something of a kind tpdf cannot read"),
            ("a-later-kind", "something of a kind tpdf cannot read"),
        ] {
            let left = Unhandled {
                at: 0,
                kind: kind.to_string(),
                drawn: None,
            };
            assert_eq!(
                left.sentence(),
                format!("object 0 is {what} that overlaps the region and was left in place")
            );
            let repeated = Unhandled {
                drawn: Some(2),
                ..left
            };
            assert!(repeated
                .sentence()
                .starts_with(&format!("object 0 is {what} drawn 2 time(s)")));
        }
        let clip = Unhandled {
            at: 0,
            kind: CLIP_PATH.to_string(),
            drawn: Some(2),
        };
        assert!(clip
            .sentence()
            .starts_with("object 0 is a drawing drawn 2 time(s)"));
    }

    #[test]
    fn removing_an_image_takes_its_draw_and_its_resource_entry() {
        // Two removals, and only the second one redacts: without the resource
        // entry the stream is still reachable and every byte of the picture
        // stays in the file.
        let (mut doc, page, _) = page_with_images(2);
        let took = remove_images(&mut doc, page, &[1], 2).expect("removed");
        assert_eq!(took.removed, 1);
        assert_eq!(
            operators(&doc, page),
            vec!["q", "cm", "Do", "Q", "q", "cm", "Q"]
        );
        assert_eq!(resource_names(&doc, page), vec!["Im0".to_string()]);
    }

    #[test]
    fn removing_one_image_leaves_the_other_drawn_and_listed() {
        // The control. A removal that emptied the page would pass the check
        // above on its first assertion and this is what tells them apart.
        let (mut doc, page, _) = page_with_images(3);
        remove_images(&mut doc, page, &[1], 3).expect("removed");
        let names = resource_names(&doc, page);
        assert_eq!(names, vec!["Im0".to_string(), "Im2".to_string()]);
        assert_eq!(
            operators(&doc, page)
                .iter()
                .filter(|op| *op == "Do")
                .count(),
            2
        );
    }

    #[test]
    fn an_image_drawn_twice_on_one_page_loses_the_one_draw_and_keeps_its_name() {
        // One reference in the object graph and two `Do` operations. The draw
        // that was marked goes; the other still needs the name, so the name
        // and the picture stay.
        let (mut doc, page, _) = page_with_images(1);
        let content = doc
            .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
            .unwrap();
        let mut twice = content.clone();
        twice.extend_from_slice(&content);
        doc.change_page_content(page, twice).unwrap();
        let took = remove_images(&mut doc, page, &[0], 2).expect("removed");
        assert_eq!(took.removed, 1);
        assert_eq!(resource_names(&doc, page), vec!["Im0".to_string()]);
        // And the second draw takes the name with it.
        remove_images(&mut doc, page, &[0], 1).expect("removed");
        assert!(resource_names(&doc, page).is_empty());
    }

    #[test]
    fn an_image_another_page_also_names_goes_from_this_page_and_stays_named_by_the_other() {
        let (mut doc, page, ids) = page_with_images(1);
        let other = doc.add_object(dictionary! {
            "Type" => "Page",
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Im0" => Object::Reference(ids[0]) }
            },
        });
        remove_images(&mut doc, page, &[0], 1).expect("removed");
        // This page's list is its own, so the name goes from it; the other
        // page's list still names the picture, which is why it is not swept.
        assert!(resource_names(&doc, page).is_empty());
        assert_eq!(resource_names(&doc, other), vec!["Im0".to_string()]);
    }

    #[test]
    fn an_image_count_that_disagrees_with_pdfium_removes_nothing() {
        let (mut doc, page, _) = page_with_images(2);
        let why = remove_images(&mut doc, page, &[0], 5).unwrap_err();
        assert!(why.contains("PDFium reported 5"), "{why}");
        assert_eq!(resource_names(&doc, page).len(), 2, "nothing went");
    }

    #[test]
    fn an_image_ordinal_past_the_end_removes_nothing() {
        let (mut doc, page, _) = page_with_images(2);
        let why = remove_images(&mut doc, page, &[9], 2).unwrap_err();
        assert!(why.contains("no image 9"), "{why}");
        assert_eq!(resource_names(&doc, page).len(), 2, "nothing went");
    }

    #[test]
    fn a_disagreeing_image_count_refuses_only_a_real_removal() {
        // The correspondence guard protects a removal *by position*. A call that
        // removes nothing cannot name the wrong picture, so it must not be
        // refused -- and `apply_redactions` makes this call on every redaction,
        // including the ones about text on a page it cannot count images on.
        let (mut doc, page, _) = page_with_images(2);
        remove_images(&mut doc, page, &[], 99).expect("nothing was being removed");
        assert!(
            remove_images(&mut doc, page, &[0], 99).is_err(),
            "and a real removal on the same disagreement is still refused"
        );
    }

    #[test]
    fn removing_no_image_leaves_the_page_exactly_as_it_was() {
        // The control for every check above: `remove_images` runs on every
        // redaction, including the ones that name no picture at all.
        let (mut doc, page, _) = page_with_images(2);
        let before = operators(&doc, page);
        let took = remove_images(&mut doc, page, &[], 2).expect("nothing to do");
        assert_eq!(took.removed, 0);
        assert_eq!(operators(&doc, page), before);
        assert_eq!(resource_names(&doc, page).len(), 2);
    }

    #[test]
    fn a_region_over_a_forms_text_names_it_by_form_and_ordinal() {
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [form(
            0,
            &[[0.0, 0.0, 100.0, 20.0], [0.0, 40.0, 100.0, 60.0]],
        )];
        let plan = covered(&objects, &forms, [10.0, 45.0, 20.0, 55.0]);
        assert_eq!(plan.form_shows, vec![(0, 1)]);
        assert!(plan.shows.is_empty(), "nothing is on the page itself");
        assert!(plan.is_complete(), "a form this can read is not unhandled");
    }

    /// The control: a form the region reaches is not a licence to take its
    /// contents. Without it, a rule that named every child of every covered form
    /// would pass the check above.
    #[test]
    fn a_region_over_a_form_takes_only_the_lines_it_covers() {
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [form(
            0,
            &[[0.0, 0.0, 100.0, 20.0], [0.0, 40.0, 100.0, 60.0]],
        )];
        let plan = covered(&objects, &forms, [10.0, 5.0, 20.0, 15.0]);
        assert_eq!(plan.form_shows, vec![(0, 0)]);
    }

    #[test]
    fn a_form_this_could_not_look_inside_is_unhandled() {
        // No entry in `forms`, which is what a descent that found nothing looks
        // like. The region must be refused, not certified.
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let plan = covered(&objects, &[], [10.0, 45.0, 20.0, 55.0]);
        assert!(plan.form_shows.is_empty());
        assert_eq!(plan.unhandled.len(), 1);
        assert_eq!(plan.unhandled[0].kind, "form");
    }

    #[test]
    fn what_the_descent_could_not_reach_is_reported_even_when_nothing_was_covered() {
        // A form holding a nested form and nothing else: the region takes
        // nothing and must still say so. Reporting only alongside a hit would
        // make the quiet case the silent one.
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [FormObject {
            paths: Vec::new(),
            at: 0,
            text: Vec::new(),
            images: Vec::new(),
            unreachable: vec![FormOther {
                bounds: [0.0, 40.0, 100.0, 60.0],
                kind: "form".to_string(),
            }],
        }];
        let plan = covered(&objects, &forms, [10.0, 45.0, 20.0, 55.0]);
        assert!(plan.form_shows.is_empty());
        assert_eq!(plan.unhandled.len(), 1);
        assert!(!plan.is_complete());
    }

    #[test]
    fn a_form_child_the_region_misses_is_not_reported() {
        // The fix this pairs with, and the one the corpus asked for: a form is
        // routinely a whole-page container, so a region over one line inside one
        // used to report every picture in the letterhead. `unreachable` is a
        // list of objects on the sheet, not a property of the form.
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [FormObject {
            paths: Vec::new(),
            at: 0,
            text: vec![FormText {
                bounds: [0.0, 40.0, 100.0, 60.0],
                draws: String::new(),
            }],
            images: Vec::new(),
            unreachable: vec![FormOther {
                // Along the top of the sheet; the region is in the middle.
                bounds: [0.0, 0.0, 100.0, 10.0],
                kind: "image".to_string(),
            }],
        }];
        let plan = covered(&objects, &forms, [10.0, 45.0, 20.0, 55.0]);
        assert_eq!(plan.form_shows, vec![(0, 0)]);
        assert!(
            plan.unhandled.is_empty(),
            "a picture the region does not cover is not a reason: {:?}",
            plan.unhandled
        );
        assert!(plan.is_complete());
    }

    #[test]
    fn a_form_child_the_region_covers_is_still_reported() {
        // The control for the test above, and the half that must not move: the
        // overlap test is what decides, so a child under the region is refused
        // exactly as a page object under it would be.
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [FormObject {
            paths: Vec::new(),
            at: 0,
            text: Vec::new(),
            images: Vec::new(),
            unreachable: vec![FormOther {
                bounds: [0.0, 40.0, 100.0, 60.0],
                kind: "image".to_string(),
            }],
        }];
        let plan = covered(&objects, &forms, [10.0, 45.0, 20.0, 55.0]);
        assert_eq!(plan.unhandled.len(), 1);
        assert_eq!(plan.unhandled[0].kind, "image");
        // The form's own index, not the child's: a child has none on the page.
        assert_eq!(plan.unhandled[0].at, 0);
        assert!(!plan.is_complete());
    }

    #[test]
    fn a_form_child_that_cannot_be_placed_is_reported_wherever_the_region_is() {
        // The destructive direction, kept: `objects::UNMEASURABLE` overlaps
        // every region, so a child PDFium would not hand over is refused from
        // anywhere on the sheet. Without this the fix above would have turned
        // "could not measure it" into "it is not there".
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [FormObject {
            paths: Vec::new(),
            at: 0,
            text: Vec::new(),
            images: Vec::new(),
            unreachable: vec![FormOther {
                bounds: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
                kind: "unsupported".to_string(),
            }],
        }];
        let plan = covered(&objects, &forms, [10.0, 45.0, 20.0, 55.0]);
        assert_eq!(plan.unhandled.len(), 1);
        assert_eq!(plan.unhandled[0].kind, "unsupported");
    }

    #[test]
    fn a_form_the_region_misses_is_neither_taken_nor_reported() {
        let objects = [form_object([0.0, 0.0, 100.0, 100.0])];
        let forms = [FormObject {
            paths: Vec::new(),
            at: 0,
            text: vec![FormText {
                bounds: [0.0, 0.0, 100.0, 20.0],
                draws: String::new(),
            }],
            images: Vec::new(),
            unreachable: vec![FormOther {
                bounds: [0.0, 0.0, 100.0, 20.0],
                kind: "image".to_string(),
            }],
        }];
        assert_eq!(
            covered(&objects, &forms, [500.0, 500.0, 600.0, 600.0]),
            Plan::default()
        );
    }

    #[test]
    fn form_text_is_refused_only_if_a_surviving_show_uses_its_advance() {
        let (mut doc, page, ids) = page_with_forms(1, 2);
        doc.get_object_mut(ids[0])
            .unwrap()
            .as_stream_mut()
            .unwrap()
            .set_plain_content(b"BT (FIRST) Tj (SECOND) Tj ET".to_vec());
        let reason = remove_form_shows(&mut doc, page, &[(0, 2)], 0, &[0]).unwrap_err();
        assert!(reason.contains("would move the following text"), "{reason}");
        assert_eq!(form_says(&doc, ids[0]), ["FIRST", "SECOND"]);
        remove_form_shows(&mut doc, page, &[(0, 2)], 0, &[0, 1]).unwrap();
        assert!(form_says(&doc, ids[0]).is_empty());
    }

    #[test]
    fn removing_from_a_form_touches_that_form_and_no_other() {
        let (mut doc, page, ids) = page_with_forms(2, 2);
        let took = remove_form_shows(&mut doc, page, &[(0, 2), (1, 2)], 1, &[0]).expect("removed");
        assert_eq!(took.removed, 1);
        assert_eq!(form_says(&doc, ids[0]), vec!["f0L0", "f0L1"]);
        assert_eq!(form_says(&doc, ids[1]), vec!["f1L1"]);
    }

    /// [`empty_shows_are_passed_over_and_left_where_they_are`] one level down:
    /// the form's count is a second copy of the page's, and it has to pass
    /// over the same shows.
    #[test]
    fn empty_shows_in_a_form_are_passed_over_and_left_where_they_are() {
        let (mut doc, page, ids) = page_with_forms(1, 2);
        doc.get_object_mut(ids[0])
            .and_then(|object| object.as_stream_mut())
            .expect("the form")
            .set_plain_content(b"BT 14 TL () Tj (f0L0) Tj () ' (f0L1) Tj ET".to_vec());
        let took = remove_form_shows(&mut doc, page, &[(0, 2)], 0, &[0]).expect("removed");
        assert_eq!((took.shows_before, took.removed), (2, 1));
        assert_eq!(form_says(&doc, ids[0]), vec!["", "", "f0L1"]);
    }

    #[test]
    fn removing_two_lines_from_one_form_takes_both_and_keeps_the_rest() {
        // Descending order inside the form, which is the same trap one level up:
        // an earlier removal moves every later index.
        let (mut doc, page, ids) = page_with_forms(1, 3);
        remove_form_shows(&mut doc, page, &[(0, 3)], 0, &[0, 2]).expect("removed");
        assert_eq!(form_says(&doc, ids[0]), vec!["f0L1"]);
    }

    #[test]
    fn a_form_drawn_twice_on_one_page_is_refused() {
        // **One** reference in the object graph and two `Do` operations, so a
        // reference count alone calls this unshared. It is not: the stream is
        // the same stream, and removing from it changes both places.
        let (mut doc, page, ids) = page_with_forms(1, 2);
        let content = doc
            .get_page_content_with_limit(page, MAX_CONTENT_BYTES)
            .unwrap();
        let mut twice = content.clone();
        twice.extend_from_slice(&content);
        doc.change_page_content(page, twice).unwrap();
        let why = remove_form_shows(&mut doc, page, &[(0, 2), (1, 2)], 0, &[0]).unwrap_err();
        assert!(why.contains("draws 2 time(s)"), "{why}");
        assert_eq!(
            form_says(&doc, ids[0]),
            vec!["f0L0", "f0L1"],
            "nothing went"
        );
    }

    #[test]
    fn a_form_another_page_also_draws_is_refused() {
        // The other shape, and it is the one a graph reference count *does* see:
        // two references, one `Do` here.
        let (mut doc, page, ids) = page_with_forms(1, 2);
        let elsewhere = doc.add_object(dictionary! {
            "Type" => "Page",
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Fm0" => Object::Reference(ids[0]) }
            },
        });
        let _ = elsewhere;
        let why = remove_form_shows(&mut doc, page, &[(0, 2)], 0, &[0]).unwrap_err();
        assert!(why.contains("draws 2 time(s)"), "{why}");
        assert_eq!(
            form_says(&doc, ids[0]),
            vec!["f0L0", "f0L1"],
            "nothing went"
        );
    }

    #[test]
    fn a_form_count_that_disagrees_with_pdfium_removes_nothing() {
        // The correspondence guard: nothing connects PDFium's form objects to
        // the page's `Do` operations but order, so a disagreement is a refusal
        // rather than a removal aimed at whichever form happens to be there.
        let (mut doc, page, ids) = page_with_forms(2, 2);
        let why = remove_form_shows(&mut doc, page, &[(0, 2)], 0, &[0]).unwrap_err();
        assert!(why.contains("draws 2 form XObject(s)"), "{why}");
        assert_eq!(
            form_says(&doc, ids[0]),
            vec!["f0L0", "f0L1"],
            "nothing went"
        );
    }

    #[test]
    fn a_show_count_that_disagrees_with_pdfium_removes_nothing() {
        let (mut doc, page, ids) = page_with_forms(1, 2);
        let why = remove_form_shows(&mut doc, page, &[(0, 5)], 0, &[0]).unwrap_err();
        assert!(why.contains("PDFium reported 5"), "{why}");
        assert_eq!(
            form_says(&doc, ids[0]),
            vec!["f0L0", "f0L1"],
            "nothing went"
        );
    }

    #[test]
    fn an_ordinal_past_the_end_removes_nothing() {
        let (mut doc, page, ids) = page_with_forms(1, 2);
        let why = remove_form_shows(&mut doc, page, &[(0, 2)], 0, &[7]).unwrap_err();
        assert!(why.contains("no show operator 7"), "{why}");
        assert_eq!(
            form_says(&doc, ids[0]),
            vec!["f0L0", "f0L1"],
            "nothing went"
        );
    }

    #[test]
    fn a_form_position_this_page_does_not_have_removes_nothing() {
        let (mut doc, page, _) = page_with_forms(1, 2);
        let why = remove_form_shows(&mut doc, page, &[(0, 2)], 9, &[0]).unwrap_err();
        assert!(why.contains("is not one of the 1 form(s)"), "{why}");
    }

    /// The operators a page's content stream holds, in order.
    fn operators(doc: &Document, page: lopdf::ObjectId) -> Vec<String> {
        let data = doc
            .get_page_content_with_limit(page, super::MAX_CONTENT_BYTES)
            .expect("content");
        Content::decode(&data)
            .expect("decode")
            .operations
            .into_iter()
            .map(|operation| operation.operator)
            .collect()
    }

    /// The page's content stream as it is stored, which is where a carrier lives.
    ///
    /// [`operators`] and [`shown`] both read the decoded operation list, and a
    /// property list is an **operand** --- so neither of them can see a
    /// shadow-text key at all, and a check built on either would pass whether the
    /// key went or stayed. This is what makes the carrier assertions able to
    /// fail.
    fn stream(doc: &Document, page: lopdf::ObjectId) -> String {
        let data = doc
            .get_page_content_with_limit(page, super::MAX_CONTENT_BYTES)
            .expect("content");
        String::from_utf8_lossy(&data).into_owned()
    }

    /// A one-page document whose `/Resources /Properties` holds one named entry.
    ///
    /// The shared form of a marked-content property list: `BDC` names it instead
    /// of carrying it, and the dictionary it names may be used by any number of
    /// other pages --- which is the whole reason `clear_shadow_text` will not
    /// edit one.
    fn one_page_named(
        stream: &str,
        name: &str,
        entry: lopdf::Dictionary,
    ) -> (Document, lopdf::ObjectId) {
        let (mut doc, page) = one_page(stream);
        let mut properties = lopdf::Dictionary::new();
        properties.set(name.as_bytes().to_vec(), Object::Dictionary(entry));
        let resources = doc.add_object(dictionary! { "Properties" => properties });
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(page) else {
            panic!("the page is a dictionary")
        };
        dictionary.set("Resources", resources);
        (doc, page)
    }

    /// A one-page document whose `/Annots` is an inline array of these.
    ///
    /// Returns the ids in the order given, so a check can name the one it means.
    fn one_page_annots(
        stream: &str,
        annots: Vec<lopdf::Dictionary>,
    ) -> (Document, lopdf::ObjectId, Vec<lopdf::ObjectId>) {
        let (mut doc, page) = one_page(stream);
        let ids: Vec<lopdf::ObjectId> = annots
            .into_iter()
            .map(|annot| doc.add_object(annot))
            .collect();
        let entries: Vec<Object> = ids.iter().map(|id| Object::Reference(*id)).collect();
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(page) else {
            panic!("the page is a dictionary")
        };
        dictionary.set("Annots", entries);
        (doc, page, ids)
    }

    /// A `/Text` annotation at these corners, with a body nobody reads here.
    fn note(rect: [f32; 4]) -> lopdf::Dictionary {
        dictionary! {
            "Type" => "Annot",
            "Subtype" => "Text",
            "Rect" => vec![
                Object::from(rect[0]), Object::from(rect[1]),
                Object::from(rect[2]), Object::from(rect[3]),
            ],
            "Contents" => Object::string_literal("a note"),
        }
    }

    /// A one-page tagged document: `leaves` structure elements, one per `/MCID`.
    ///
    /// The parent tree's entry for the page lists them in order, which is the
    /// shape §14.7.4.4 describes and the one every producer emits. Each element
    /// carries an `/ActualText` naming itself, so a check can say **which** one
    /// went. With `ancestor`, all of them hang under one `/Part` carrying its
    /// own.
    ///
    /// Returns the page, the leaves in `/MCID` order, and the ancestor.
    fn one_page_tagged(
        stream: &str,
        leaves: usize,
        ancestor: bool,
    ) -> (
        Document,
        lopdf::ObjectId,
        Vec<lopdf::ObjectId>,
        Option<lopdf::ObjectId>,
    ) {
        let (mut doc, page) = one_page(stream);
        let root = doc.new_object_id();
        let parent = ancestor.then(|| doc.new_object_id());
        let ids: Vec<lopdf::ObjectId> = (0..leaves)
            .map(|at| {
                doc.add_object(dictionary! {
                    "Type" => "StructElem",
                    "S" => "P",
                    "P" => parent.unwrap_or(root),
                    "Pg" => page,
                    "K" => at as i64,
                    "ActualText" => Object::string_literal(format!("leaf {at}")),
                })
            })
            .collect();
        if let Some(parent) = parent {
            let kids: Vec<Object> = ids.iter().map(|id| Object::Reference(*id)).collect();
            doc.objects.insert(
                parent,
                Object::Dictionary(dictionary! {
                    "Type" => "StructElem",
                    "S" => "Part",
                    "P" => root,
                    "K" => kids,
                    "ActualText" => Object::string_literal("ancestor"),
                }),
            );
        }
        let entry: Vec<Object> = ids.iter().map(|id| Object::Reference(*id)).collect();
        let tree = doc.add_object(dictionary! {
            "Nums" => vec![Object::Integer(0), Object::Array(entry)],
        });
        doc.objects.insert(
            root,
            Object::Dictionary(dictionary! {
                "Type" => "StructTreeRoot",
                "ParentTree" => tree,
            }),
        );
        let catalog = doc
            .trailer
            .get(b"Root")
            .and_then(Object::as_reference)
            .expect("catalog");
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(catalog) else {
            panic!("the catalog is a dictionary")
        };
        dictionary.set("StructTreeRoot", root);
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(page) else {
            panic!("the page is a dictionary")
        };
        dictionary.set("StructParents", 0);
        (doc, page, ids, parent)
    }

    /// Whether an object still carries `/ActualText`.
    fn has_shadow_text(doc: &Document, id: lopdf::ObjectId) -> bool {
        doc.get_dictionary(id)
            .is_ok_and(|dictionary| dictionary.has(b"ActualText"))
    }

    /// The string each surviving show operator draws, in order.
    fn shown(doc: &Document, page: lopdf::ObjectId) -> Vec<String> {
        let data = doc
            .get_page_content_with_limit(page, super::MAX_CONTENT_BYTES)
            .expect("content");
        Content::decode(&data)
            .expect("decode")
            .operations
            .into_iter()
            .filter(|operation| is_show(&operation.operator))
            .filter_map(|operation| match operation.operands.first() {
                Some(Object::String(bytes, _)) => Some(String::from_utf8_lossy(bytes).into_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_region_over_one_text_object_names_it() {
        let objects = [
            text([0.0, 0.0, 100.0, 20.0]),
            text([0.0, 40.0, 100.0, 60.0]),
        ];
        let plan = covered(&objects, &[], [10.0, 45.0, 20.0, 55.0]);
        assert_eq!(plan.shows, vec![1]);
        assert!(plan.is_complete());
    }

    /// The control: a region over nothing removes nothing, and says so.
    ///
    /// Without it every check here is satisfied by a function that names every
    /// object on the page.
    #[test]
    fn a_region_over_nothing_names_nothing() {
        let objects = [text([0.0, 0.0, 100.0, 20.0])];
        assert_eq!(
            covered(&objects, &[], [500.0, 500.0, 600.0, 600.0]),
            Plan::default()
        );
    }

    /// **Ordinals count text objects, not objects.**
    ///
    /// The one that decides whether the right words are deleted. PDFium
    /// enumerates every object on the page and the content stream's show
    /// operators are only the text ones, so an image sitting between two lines
    /// shifts the numbering by one --- and a redaction addressed by a shifted
    /// ordinal removes a line the reader did not mark, while reporting success.
    #[test]
    fn an_image_between_two_lines_does_not_shift_the_text_ordinals() {
        let objects = [
            text([0.0, 0.0, 100.0, 20.0]),
            image([0.0, 25.0, 100.0, 35.0]),
            text([0.0, 40.0, 100.0, 60.0]),
        ];
        let plan = covered(&objects, &[], [10.0, 45.0, 20.0, 55.0]);
        assert_eq!(
            plan.shows,
            vec![1],
            "the second TEXT object is ordinal 1, whatever else is on the page"
        );
    }

    /// §6's deny-by-default rule: an object this cannot remove is reported.
    ///
    /// **This named an image until 2026-08-27**, when a region over a picture
    /// stopped being a refusal and became a removal. The rule did not change and
    /// still needs a subject, so it names a **path** --- which cannot be taken
    /// wholesale, because a rule under a line of text is what almost every real
    /// document has and taking those would damage every redaction. `docs/PLAN.md`
    /// §6 measures paths at 49,521 of 154,095 realistic regions for that reason.
    #[test]
    fn an_object_this_cannot_remove_makes_the_plan_incomplete() {
        let objects = [
            text([0.0, 0.0, 100.0, 20.0]),
            PageObject {
                bounds: [0.0, 0.0, 100.0, 20.0],
                kind: "path".to_string(),
            },
        ];
        let plan = covered(&objects, &[], [10.0, 5.0, 20.0, 15.0]);
        assert_eq!(plan.shows, vec![0], "the text is still removable");
        assert!(
            !plan.is_complete(),
            "and the drawing over it is not, so the region is not redactable here"
        );
        assert_eq!(
            plan.unhandled,
            vec![Unhandled {
                at: 1,
                kind: "path".to_string(),
                drawn: None,
            }],
            "the finding names which object and what it is"
        );
        assert_eq!(
            plan.unhandled[0].sentence(),
            "object 1 is a drawing that reaches beyond the region and is not a straight line \
             or a rectangle that can be cut at its edge, so it was left",
            "and the sentence it renders as says which object and why, word for word"
        );
        assert!(
            plan.paths.is_empty(),
            "nothing of it is planned for removal"
        );
    }

    fn path(bounds: [f32; 4]) -> PageObject {
        PageObject {
            bounds,
            kind: "path".to_string(),
        }
    }

    #[test]
    fn a_drawing_the_region_holds_all_of_is_removed_and_one_reaching_beyond_is_left() {
        // Three paths: a rule running on past the region, a scribble inside it,
        // and one elsewhere. Only the second is taken, and by its place among
        // the page's paths, not among its objects.
        let objects = [
            text([0.0, 0.0, 100.0, 20.0]),
            path([0.0, 9.0, 500.0, 10.0]),
            path([12.0, 6.0, 18.0, 14.0]),
            path([300.0, 300.0, 310.0, 310.0]),
        ];
        let plan = covered(&objects, &[], [10.0, 5.0, 20.0, 15.0]);
        assert_eq!(plan.paths, vec![1], "the second path, counted among paths");
        assert_eq!(
            plan.unhandled,
            vec![Unhandled {
                at: 1,
                kind: "path".to_string(),
                drawn: None,
            }],
            "the rule is reported and the far path is not mentioned"
        );
    }

    #[test]
    fn a_drawing_flush_with_the_region_s_edges_is_inside_it() {
        let plan = covered(
            &[path([10.0, 5.0, 20.0, 15.0])],
            &[],
            [10.0, 5.0, 20.0, 15.0],
        );
        assert_eq!(plan.paths, vec![0]);
        assert!(plan.is_complete());
        // One hundredth past one edge is beyond it.
        let plan = covered(
            &[path([10.0, 5.0, 20.01, 15.0])],
            &[],
            [10.0, 5.0, 20.0, 15.0],
        );
        assert!(plan.paths.is_empty() && !plan.is_complete());
    }

    /// The operators of the paths a stream paints, joined, one string a path.
    fn painted(stream: &str) -> Vec<(String, bool)> {
        let content = Content::decode(stream.as_bytes()).expect("decodes");
        painted_paths(&content)
            .into_iter()
            .map(|path| {
                let ops: Vec<&str> = path
                    .operations
                    .iter()
                    .map(|at| content.operations[*at].operator.as_str())
                    .collect();
                (ops.join(" "), path.clips)
            })
            .collect()
    }

    #[test]
    fn a_path_is_counted_when_it_is_painted_and_has_two_points() {
        assert_eq!(
            painted("0 0 m 10 10 l S\n1 1 5 5 re f\n0 0 m 1 1 2 2 3 3 c h B*"),
            vec![
                ("m l S".to_string(), false),
                ("re f".to_string(), false),
                ("m c h B*".to_string(), false),
            ]
        );
        // The ordinary clip paints nothing, and neither does a lone point.
        assert_eq!(painted("0 0 9 9 re W n\n5 5 m S\n5 5 m 6 6 m f"), vec![]);
        // A path that clips and paints is counted, and says that it clips.
        assert_eq!(
            painted("0 0 9 9 re W* f"),
            vec![("re W* f".to_string(), true)]
        );
    }

    #[test]
    fn a_path_keeps_its_points_across_text_and_saved_state() {
        // PDFium does not reset the path at `q` or `BT`, so neither may this:
        // the operators between are not the path's and are not taken with it.
        assert_eq!(
            painted("0 0 m q BT (x) Tj ET Q 10 10 l S"),
            vec![("m l S".to_string(), false)]
        );
    }

    #[test]
    fn removing_a_path_takes_its_outline_and_leaves_its_neighbours() {
        let (mut doc, page) = one_page(
            "q 1 w\n0 0 m 10 10 l S\n20 20 m 30 30 l 40 20 l h f\nBT (kept) Tj ET\n5 5 9 9 re S\nQ",
        );
        let took = remove_paths(&mut doc, page, &[1], 3).expect("removed");
        assert_eq!((took.removed, took.shows_before), (1, 3));
        assert_eq!(
            operators(&doc, page),
            ["q", "w", "m", "l", "S", "BT", "Tj", "ET", "re", "S", "Q"]
        );
        let stored = stream(&doc, page);
        assert!(
            !stored.contains("30 30") && !stored.contains("40 20"),
            "the outline's coordinates are not left in the stream: {stored}"
        );
    }

    #[test]
    fn a_disagreeing_path_count_refuses_only_a_real_removal() {
        let (mut doc, page) = one_page("0 0 m 10 10 l S");
        remove_paths(&mut doc, page, &[], 99).expect("nothing was being removed");
        let before = operators(&doc, page);
        let why = remove_paths(&mut doc, page, &[0], 2).unwrap_err();
        assert!(why.contains("paints 1 path(s)"), "{why}");
        remove_paths(&mut doc, page, &[4], 1).expect_err("no such path");
        assert_eq!(operators(&doc, page), before, "and nothing was changed");
    }

    #[test]
    fn a_path_that_also_clips_is_refused_by_the_writer_and_left_by_the_planner() {
        let (mut doc, page) = one_page("0 0 9 9 re W f\n20 20 m 30 30 l S");
        let before = operators(&doc, page);
        let why = remove_paths(&mut doc, page, &[0], 2).unwrap_err();
        assert!(why.contains("clips"), "{why}");
        assert_eq!(operators(&doc, page), before);

        // The planner asks first, so the writer's refusal is not what a reader
        // meets: the clipping path is reported and the other one still goes.
        assert_eq!(path_clips(&doc, page, 2), Some(vec![true, false]));
        let objects = [path([0.0, 0.0, 9.0, 9.0]), path([20.0, 20.0, 30.0, 30.0])];
        let mut plan = covered(&objects, &[], [0.0, 0.0, 40.0, 40.0]);
        assert_eq!(plan.paths, vec![0, 1]);
        leave_unplaced(&mut plan, path_clips(&doc, page, 2).as_deref(), &objects);
        assert_eq!(plan.paths, vec![1]);
        assert_eq!(
            plan.unhandled,
            vec![Unhandled {
                at: 0,
                kind: CLIP_PATH.to_string(),
                drawn: None,
            }]
        );
        assert!(plan.unhandled[0].sentence().contains("also clips"));
    }

    #[test]
    fn paths_that_cannot_be_placed_are_all_left_and_say_so() {
        let (doc, page) = one_page("0 0 m 10 10 l S");
        assert_eq!(path_clips(&doc, page, 2), None, "one painted, two reported");
        let objects = [
            text([0.0, 0.0, 5.0, 5.0]),
            path([1.0, 1.0, 2.0, 2.0]),
            path([3.0, 3.0, 4.0, 4.0]),
        ];
        let mut plan = covered(&objects, &[], [0.0, 0.0, 40.0, 40.0]);
        leave_unplaced(&mut plan, None, &objects);
        assert!(plan.paths.is_empty());
        let kinds: Vec<(usize, &str)> = plan
            .unhandled
            .iter()
            .map(|object| (object.at, object.kind.as_str()))
            .collect();
        assert_eq!(kinds, [(1, UNPLACED_PATH), (2, UNPLACED_PATH)]);
        assert!(plan.unhandled[0].sentence().contains("by position"));

        // The control: paths that can be placed and do not clip are untouched.
        let mut plan = covered(&objects, &[], [0.0, 0.0, 40.0, 40.0]);
        leave_unplaced(&mut plan, Some(&[false, false]), &objects);
        assert_eq!(plan.paths, vec![0, 1]);
        assert!(plan.is_complete());
    }

    #[test]
    fn a_figure_s_description_goes_with_the_drawing_it_describes() {
        let (mut doc, page) = one_page(
            "/Figure << /Alt (a signature of J. Doe) >> BDC\n0 0 m 10 10 l S\nEMC\n/Figure << /Alt (a border) >> BDC\n1 1 5 5 re S\nEMC",
        );
        let took = remove_paths(&mut doc, page, &[0], 2).expect("removed");
        assert_eq!(took.carriers, 1);
        let stored = stream(&doc, page);
        assert!(!stored.contains("J. Doe"), "{stored}");
        assert!(
            stored.contains("a border"),
            "the other figure keeps its own"
        );
    }

    #[test]
    fn two_regions_holding_one_drawing_remove_it_once() {
        let plan = |paths: Vec<usize>| RegionPlan {
            paths,
            path_objects: 3,
            ..RegionPlan::default()
        };
        let merged = aggregate(0, Vec::new(), vec![plan(vec![2, 0]), plan(vec![2])], None);
        assert_eq!(merged.planned.paths, vec![0, 2]);
        assert_eq!(merged.planned.path_objects, 3);
        assert_eq!(merged.shows, 2, "counted in what the reader is shown");
    }

    /// A rule and the planner's four answers about it, each from the operators
    /// that draw it rather than from the bounds PDFium reports.
    #[test]
    fn a_drawing_that_crosses_the_region_is_cut_when_it_can_be() {
        // The bounds are the ones PDFium reports for a stroke: a whole line
        // width past the path on every side.
        //
        // Five paths: a rule, a curve, a short rule inside the region, a rule
        // that only touches the region, and one far away. The text is first in
        // PDFium's list, so a path's place among the paths is not its place
        // among the objects.
        let (doc, page) = one_page(
            "1 w 0 100 m 500 100 l S\n0 100 m 250 150 500 100 v S\n\
             210 100 m 240 100 l S\n250 100 m 400 100 l S\n0 700 m 500 700 l S",
        );
        let objects = [
            text([200.0, 95.0, 250.0, 105.0]),
            path([-1.0, 99.0, 501.0, 101.0]),
            path([0.0, 100.0, 500.0, 125.0]),
            path([209.0, 99.0, 241.0, 101.0]),
            path([249.0, 99.0, 401.0, 101.0]),
            path([-1.0, 699.0, 501.0, 701.0]),
        ];
        let region = [200.0, 90.0, 250.0, 110.0];
        let drawings = path_drawings(&doc, page, 5).expect("the counts agree");
        let mut plan = covered(&objects, &[], region);
        assert_eq!(
            plan.unhandled
                .iter()
                .map(|left| left.at)
                .collect::<Vec<_>>(),
            vec![1, 2, 4],
            "before: every path reaching beyond the region is reported"
        );
        assert_eq!(plan.paths, vec![2], "and the one inside it goes");
        cut_crossing(&mut plan, Some(&drawings), region, &objects);
        assert_eq!(plan.cuts, vec![0], "the rule is cut");
        assert_eq!(plan.paths, vec![2]);
        assert_eq!(
            plan.unhandled,
            vec![Unhandled {
                at: 2,
                kind: "path".to_string(),
                drawn: None
            }],
            "the curve is still reported, and the rule that only touches is not"
        );

        // A page whose paths cannot be placed moves nothing.
        let mut plan = covered(&objects, &[], region);
        cut_crossing(&mut plan, None, region, &objects);
        assert!(plan.cuts.is_empty() && plan.unhandled.len() == 3);
        assert!(
            path_drawings(&doc, page, 4).is_none(),
            "a count that disagrees"
        );
    }

    #[test]
    fn a_rule_the_region_covers_part_of_the_thickness_of_is_still_reported() {
        // 6 pt thick, inked from 105 to 111, under a region that stops at 110.
        let (doc, page) = one_page("6 w 0 108 m 500 108 l S");
        let objects = [path([-6.0, 102.0, 506.0, 114.0])];
        let region = [200.0, 90.0, 250.0, 110.0];
        let drawings = path_drawings(&doc, page, 1).expect("the counts agree");
        assert!(
            drawings[0].is_some(),
            "it is a rule, and could be cut elsewhere"
        );
        let mut plan = covered(&objects, &[], region);
        cut_crossing(&mut plan, Some(&drawings), region, &objects);
        assert!(plan.cuts.is_empty() && plan.paths.is_empty());
        assert_eq!(plan.unhandled.len(), 1, "left, and said");
        // The control: one point taller, the region takes its whole thickness.
        let region = [200.0, 90.0, 250.0, 111.0];
        let mut plan = covered(&objects, &[], region);
        cut_crossing(&mut plan, Some(&drawings), region, &objects);
        assert!(plan.cuts == vec![0] && plan.is_complete());
    }

    #[test]
    fn a_rule_whose_ink_the_region_holds_goes_whole() {
        // PDFium's bounds reach a whole width past it on every side, so
        // `covered` reports it.
        let (doc, page) = one_page("1 w 210 100 m 240 100 l S");
        let objects = [path([209.0, 99.0, 241.0, 101.0])];
        let region = [210.0, 90.0, 240.0, 110.0];
        let drawings = path_drawings(&doc, page, 1).expect("the counts agree");
        let mut plan = covered(&objects, &[], region);
        assert!(!plan.is_complete() && plan.paths.is_empty());
        cut_crossing(&mut plan, Some(&drawings), region, &objects);
        assert_eq!(plan.paths, vec![0]);
        assert!(plan.cuts.is_empty() && plan.is_complete());
    }

    #[test]
    fn a_drawing_inside_a_reusable_block_is_not_one_of_the_page_s_paths() {
        // The block is object 0 and reports its child under its own position
        // with the kind `path`. The page's first path is a rule the region
        // crosses, and it must not be cut on the block's behalf.
        let (doc, page) = one_page("1 w 0 100 m 500 100 l S");
        let objects = [
            form_object([0.0, 0.0, 500.0, 200.0]),
            path([-1.0, 99.0, 501.0, 101.0]),
        ];
        let region = [200.0, 90.0, 250.0, 110.0];
        let drawings = path_drawings(&doc, page, 1).expect("the counts agree");
        let mut plan = Plan {
            unhandled: vec![Unhandled {
                at: 0,
                kind: "path".to_string(),
                drawn: None,
            }],
            ..Plan::default()
        };
        cut_crossing(&mut plan, Some(&drawings), region, &objects);
        assert!(plan.cuts.is_empty() && plan.unhandled.len() == 1);
        // The control: the same entry naming the rule itself is cut.
        plan.unhandled[0].at = 1;
        cut_crossing(&mut plan, Some(&drawings), region, &objects);
        assert!(plan.cuts == vec![0] && plan.unhandled.is_empty());
    }

    #[test]
    fn cutting_a_path_rewrites_it_where_it_stood_and_leaves_its_neighbours() {
        let (mut doc, page) = one_page(
            "q 1 w\n0 0 m 10 10 l S\n0 100 m 500 100 l S\nBT (kept) Tj ET\n5 5 9 9 re S\nQ",
        );
        let region = [200.0, 90.0, 250.0, 110.0];
        let took = take_paths(&mut doc, page, &[], &[(1, region)], 3).expect("cut");
        assert_eq!((took.cut, took.removed.removed), (1, 0));
        assert_eq!(
            operators(&doc, page),
            ["q", "w", "m", "l", "S", "m", "l", "m", "l", "S", "BT", "Tj", "ET", "re", "S", "Q"]
        );
        let stored = stream(&doc, page);
        assert!(
            stored.contains("200.0 100.0 l") && stored.contains("250.0 100.0 m"),
            "{stored}"
        );
        assert!(
            !stored.contains("0 100 m 500 100 l"),
            "the whole rule is gone: {stored}"
        );
        // Still three paths, so the ordinals after it did not move.
        assert_eq!(painted_path_count(&doc, page), Ok(3));
    }

    #[test]
    fn a_cut_and_a_removal_on_one_page_each_land_on_their_own_path() {
        let (mut doc, page) = one_page(
            "1 w 0 100 m 500 100 l S\n210 95 20 10 re f\n0 200 m 500 200 l S\n\
             220 195 5 10 re f",
        );
        let low = [200.0, 90.0, 250.0, 110.0];
        let high = [200.0, 190.0, 250.0, 210.0];
        let took = take_paths(&mut doc, page, &[1, 3], &[(0, low), (2, high)], 4).expect("both");
        assert_eq!((took.cut, took.removed.removed), (2, 2));
        let stored = stream(&doc, page);
        assert_eq!(
            stored.split_whitespace().collect::<Vec<_>>().join(" "),
            "1 w 0.0 100.0 m 200.0 100.0 l 250.0 100.0 m 500.0 100.0 l S \
             0.0 200.0 m 200.0 200.0 l 250.0 200.0 m 500.0 200.0 l S"
        );
    }

    #[test]
    fn a_path_that_is_both_removed_and_cut_is_removed() {
        let (mut doc, page) = one_page("1 w 0 100 m 500 100 l S");
        let region = [200.0, 90.0, 250.0, 110.0];
        let took = take_paths(&mut doc, page, &[0], &[(0, region)], 1).expect("removed");
        assert_eq!((took.cut, took.removed.removed), (0, 1));
        assert_eq!(operators(&doc, page), ["w"]);
    }

    #[test]
    fn a_cut_whose_regions_together_hold_all_the_ink_removes_the_path() {
        let (mut doc, page) = one_page("1 w 100 100 m 300 100 l S");
        let cuts = [
            (0, [100.0, 90.0, 200.0, 110.0]),
            (0, [200.0, 90.0, 300.0, 110.0]),
        ];
        let took = take_paths(&mut doc, page, &[], &cuts, 1).expect("gone");
        assert_eq!((took.cut, took.removed.removed), (0, 1));
        assert_eq!(operators(&doc, page), ["w"]);
    }

    #[test]
    fn the_writer_refuses_a_cut_it_cannot_make_and_one_on_a_count_that_disagrees() {
        let region = [200.0, 90.0, 250.0, 110.0];
        let (mut doc, page) = one_page("1 w 0 100 m 250 150 500 100 v S");
        let before = stream(&doc, page);
        let why = take_paths(&mut doc, page, &[], &[(0, region)], 1).unwrap_err();
        assert!(why.contains("cannot be split exactly"), "{why}");
        assert_eq!(stream(&doc, page), before, "and nothing was written");

        let (mut doc, page) = one_page("1 w 0 100 m 500 100 l S");
        let why = take_paths(&mut doc, page, &[], &[(0, region)], 2).unwrap_err();
        assert!(why.contains("paints 1 path(s)"), "{why}");
        take_paths(&mut doc, page, &[], &[(3, region)], 1).expect_err("no such path");
        // The control: the same call with the right count cuts.
        assert_eq!(
            take_paths(&mut doc, page, &[], &[(0, region)], 1).map(|took| took.cut),
            Ok(1)
        );
    }

    #[test]
    fn a_cut_takes_a_figure_s_description_as_a_removal_does() {
        let (mut doc, page) = one_page(
            "/Figure <</Alt (the signature line of J. Doe)>> BDC\n1 w 0 100 m 500 100 l S\nEMC",
        );
        let region = [200.0, 90.0, 250.0, 110.0];
        let took = take_paths(&mut doc, page, &[], &[(0, region)], 1).expect("cut");
        assert_eq!(took.removed.carriers, 1);
        assert!(!stream(&doc, page).contains("J. Doe"));
    }

    #[test]
    fn two_regions_over_one_rule_cut_it_twice_and_count_it_once() {
        let plan = |cuts: Vec<usize>, paths: Vec<usize>, area: [f32; 4]| RegionPlan {
            cuts,
            paths,
            path_objects: 4,
            area,
            ..RegionPlan::default()
        };
        let (first, second) = ([0.0, 0.0, 10.0, 10.0], [50.0, 0.0, 60.0, 10.0]);
        let merged = aggregate(
            0,
            Vec::new(),
            vec![
                plan(vec![1, 3], vec![], first),
                plan(vec![1, 2], vec![3], second),
            ],
            None,
        );
        // Path 3 is held whole by the second region, so it is removed, not cut.
        assert_eq!(merged.planned.paths, vec![3]);
        assert_eq!(
            merged.planned.cuts,
            vec![(1, first), (1, second), (2, second)]
        );
        assert_eq!(merged.summary().cuts, 2, "two paths are cut");
        assert_eq!(
            merged.shows, 3,
            "one removed and two cut, as the reader is shown"
        );
    }

    #[test]
    fn a_picture_beside_the_text_is_removed_with_it() {
        // The mirror of the check above, and the change that made it necessary:
        // a region over a line of text and the picture over it now names both.
        let objects = [
            text([0.0, 0.0, 100.0, 20.0]),
            image([0.0, 0.0, 100.0, 20.0]),
        ];
        let plan = covered(&objects, &[], [10.0, 5.0, 20.0, 15.0]);
        assert_eq!(plan.shows, vec![0]);
        assert_eq!(plan.images, vec![0]);
        assert!(plan.is_complete());
    }

    /// Touching is not overlapping, in both directions.
    #[test]
    fn a_region_flush_against_a_line_does_not_eat_it() {
        let line = [0.0, 0.0, 100.0, 20.0];
        assert!(
            !overlaps(line, [100.0, 0.0, 200.0, 20.0]),
            "sharing the right edge"
        );
        assert!(!overlaps(line, [0.0, 20.0, 100.0, 40.0]), "sharing the top");
        // The control, one unit in: without it the two above are satisfied by an
        // `overlaps` that always answers no.
        assert!(
            overlaps(line, [99.0, 0.0, 200.0, 20.0]),
            "one unit of overlap"
        );
    }

    /// A region handed over upside down still covers what it looks like it covers.
    ///
    /// **Each axis reversed on its own**, which the first version of this did
    /// not do: reversing both at once left either normalisation able to rescue
    /// the other, and a mutation dropping one of them survived. The rectangles
    /// are narrower than the region on the reversed axis, because that is the
    /// only shape where an un-normalised comparison answers *no* --- a wide
    /// object overlaps either way and cannot tell the two apart.
    #[test]
    fn a_region_with_its_corners_the_other_way_round_still_overlaps() {
        // x reversed: region spans 20..80, written 80 then 20.
        let narrow_x = [text([50.0, 0.0, 60.0, 100.0])];
        assert_eq!(
            covered(&narrow_x, &[], [80.0, 0.0, 20.0, 100.0]).shows,
            vec![0]
        );

        // y reversed: region spans 20..80, written 80 then 20.
        let narrow_y = [text([0.0, 50.0, 100.0, 60.0])];
        assert_eq!(
            covered(&narrow_y, &[], [0.0, 80.0, 100.0, 20.0]).shows,
            vec![0]
        );

        // Both, which is the shape a reader's upward-left drag produces.
        assert_eq!(
            covered(
                &[text([50.0, 50.0, 60.0, 60.0])],
                &[],
                [80.0, 80.0, 20.0, 20.0]
            )
            .shows,
            vec![0]
        );
    }

    /// The same for an *object* whose bounds arrive reversed.
    ///
    /// `PageObject::bounds` is a public field, so this is the caller's to get
    /// wrong as much as the region is, and both are normalised by one function.
    #[test]
    fn an_object_with_its_corners_the_other_way_round_is_still_found() {
        let reversed = [PageObject {
            bounds: [60.0, 100.0, 50.0, 0.0],
            kind: "text".to_string(),
        }];
        assert_eq!(
            covered(&reversed, &[], [20.0, 0.0, 80.0, 100.0]).shows,
            vec![0]
        );
    }

    /// What a test reads back as "the lines this stream still shows".
    fn is_show(operator: &str) -> bool {
        matches!(operator, "Tj" | "TJ" | "'" | "\"")
    }

    /// Whether the one show operator in `content` counts as a text object.
    fn counted(content: &str) -> bool {
        let operations = Content::decode(content.as_bytes())
            .expect("decode")
            .operations;
        let shows: Vec<_> = operations
            .iter()
            .filter(|operation| is_show(&operation.operator))
            .collect();
        assert_eq!(shows.len(), 1, "one show operator in {content}");
        makes_text_object(shows[0])
    }

    #[test]
    fn the_two_quote_operators_are_show_operators() {
        for content in ["(a) Tj", "[(a)] TJ", "(a) '", "0 0 (a) \""] {
            assert!(counted(content), "{content}");
        }
        let moved = Content::decode(b"1 2 Td").expect("decode").operations;
        assert!(
            !makes_text_object(&moved[0]),
            "moving the cursor draws nothing"
        );
    }

    /// Each shape PDFium was measured making no object of, and beside each
    /// the nearest shape it does make one of.
    #[test]
    fn a_show_without_text_is_not_a_text_object() {
        for content in [
            "() Tj",
            "<> Tj",
            "() '",
            "0 0 () \"",
            "[] TJ",
            "[-200] TJ",
            "[()] TJ",
            "[() -200 ()] TJ",
            "[/N] TJ",
            "(a) TJ",
            "5 Tj",
            "[(a)] Tj",
            "Tj",
            "(a) () Tj",
        ] {
            assert!(!counted(content), "{content} makes no object");
        }
        for content in [
            "( ) Tj",
            "/N Tj",
            "() (a) Tj",
            "[() -200 (a)] TJ",
            "[( )] TJ",
        ] {
            assert!(counted(content), "{content} makes an object");
        }
    }

    /// **The empty shows come first, and that is what makes this a test.**
    ///
    /// Counting every show operator would refuse here, 5 against 2. Counting
    /// them and addressing by position anyway would take an empty show and
    /// leave `one`. With the empty ones after the words both mistakes would
    /// still remove the right line.
    #[test]
    fn empty_shows_are_passed_over_and_left_where_they_are() {
        let (mut doc, page) = one_page("BT 14 TL () Tj [-200] TJ (one) Tj () ' (two) Tj ET");
        let removed = remove_shows(&mut doc, page, &[0], 2).expect("remove");
        assert_eq!((removed.shows_before, removed.removed), (2, 1));
        assert_eq!(
            shown(&doc, page),
            vec![String::new(), String::new(), "two".to_string()],
            "`one` went; the empty `Tj` and `'` and `two` stayed"
        );
        assert_eq!(
            operators(&doc, page),
            ["BT", "TL", "Tj", "TJ", "'", "Tj", "ET"],
            "the empty `'` still moves `two` to the next line"
        );
    }

    /// **`'` and `"` do more than show.** A removed one still moves to the
    /// next line, and `"` still sets its two spacings: until 2026-10-09 the
    /// operator was deleted, and the line after it was drawn where the
    /// removed line had been.
    #[test]
    fn a_removed_quote_operator_still_moves_to_its_line() {
        let (mut doc, page) = one_page("BT 14 TL (one) ' (two) ' (three) ' ET");
        remove_shows(&mut doc, page, &[1], 3).expect("remove");
        assert_eq!(shown(&doc, page), vec!["one".to_string(), "three".into()]);
        assert_eq!(
            operators(&doc, page),
            ["BT", "TL", "'", "T*", "'", "ET"],
            "`three` is still two lines under `one`"
        );

        let (mut doc, page) = one_page("BT 14 TL (one) Tj 3 1 (two) \" (three) Tj ET");
        remove_shows(&mut doc, page, &[1], 3).expect("remove");
        assert_eq!(
            operators(&doc, page),
            ["BT", "TL", "Tj", "Tw", "Tc", "T*", "Tj", "ET"],
            "and is drawn with the spacing the `\"` set"
        );
        let data = doc.get_page_content(page);
        let spaced = String::from_utf8_lossy(&data);
        assert!(
            spaced.contains("3 Tw") && spaced.contains("1 Tc"),
            "{spaced}"
        );
    }

    /// The same inside a form.
    #[test]
    fn a_removed_quote_operator_in_a_form_still_moves_to_its_line() {
        let (mut doc, page, ids) = page_with_forms(1, 2);
        doc.get_object_mut(ids[0])
            .and_then(|object| object.as_stream_mut())
            .expect("the form")
            .set_plain_content(b"BT 14 TL (f0L0) ' (f0L1) ' ET".to_vec());
        remove_form_shows(&mut doc, page, &[(0, 2)], 0, &[0]).expect("removed");
        let stream = doc
            .get_object(ids[0])
            .and_then(|object| object.as_stream())
            .expect("the form");
        let body = stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone());
        let operators: Vec<String> = Content::decode(&body)
            .expect("decodes")
            .operations
            .into_iter()
            .map(|operation| operation.operator)
            .collect();
        assert_eq!(operators, ["BT", "TL", "T*", "'", "ET"]);
    }

    #[test]
    fn removing_a_show_operator_leaves_every_other_operator_alone() {
        let (mut doc, page) = one_page("BT /F1 12 Tf (one) Tj 0 -14 Td (two) Tj ET");
        let before = operators(&doc, page);
        let removed = remove_shows(&mut doc, page, &[0], 2).expect("remove");
        assert_eq!(removed.shows_before, 2);
        assert_eq!(removed.removed, 1);
        assert_eq!(shown(&doc, page), vec!["two".to_string()]);
        assert_eq!(
            operators(&doc, page).len(),
            before.len() - 1,
            "exactly one operator went"
        );
        assert!(
            operators(&doc, page).contains(&"Tf".to_string()),
            "the font is still selected, so the surviving line still draws"
        );
    }

    /// **Removal walks backwards, and three lines is what proves it.**
    ///
    /// Removing two operators front-first shifts everything after the first
    /// removal down by one, so the second deletion lands on the wrong operator.
    /// With two lines the wrong answer and the right one are the same; with
    /// three, deleting 0 and 1 ascending would leave `two` and remove `three`.
    #[test]
    fn removing_two_operators_removes_the_two_that_were_named() {
        let (mut doc, page) = one_page("BT (one) Tj 0 -14 Td (two) Tj 0 -14 Td (three) Tj ET");
        remove_shows(&mut doc, page, &[0, 1], 3).expect("remove");
        assert_eq!(shown(&doc, page), vec!["three".to_string()]);
    }

    /// The correspondence guard, and nothing may change when it fires.
    #[test]
    fn a_count_that_disagrees_with_pdfium_refuses_and_removes_nothing() {
        let (mut doc, page) = one_page("BT (one) Tj 0 -14 Td (two) Tj ET");
        let before = shown(&doc, page);
        let why = remove_shows(&mut doc, page, &[0], 5).expect_err("must refuse");
        assert!(
            why.contains("2 text-showing operator(s)") && why.contains("reported 5"),
            "the message says both numbers: {why}"
        );
        assert!(why.contains("nothing was removed"), "{why}");
        assert_eq!(shown(&doc, page), before, "and nothing was");
    }

    #[test]
    fn an_ordinal_past_the_end_refuses_and_removes_nothing() {
        let (mut doc, page) = one_page("BT (one) Tj 0 -14 Td (two) Tj ET");
        let before = shown(&doc, page);
        let why = remove_shows(&mut doc, page, &[7], 2).expect_err("must refuse");
        assert!(why.contains("no show operator 7"), "{why}");
        assert_eq!(shown(&doc, page), before);
    }

    /// A repeated ordinal removes one operator, not two.
    ///
    /// `covered` cannot produce one, so this is about the function's own
    /// contract rather than about that path --- and without the dedup the second
    /// pass deletes whatever moved into the slot.
    #[test]
    fn the_same_ordinal_twice_removes_one_operator() {
        let (mut doc, page) = one_page("BT (one) Tj 0 -14 Td (two) Tj 0 -14 Td (three) Tj ET");
        let removed = remove_shows(&mut doc, page, &[1, 1], 3).expect("remove");
        assert_eq!(removed.removed, 1);
        assert_eq!(
            shown(&doc, page),
            vec!["one".to_string(), "three".to_string()]
        );
    }
    /// The carrier the whole increment is about, with its own control.
    ///
    /// `/ActualText` is a second copy of the line, written beside the glyphs by
    /// every tagged producer. Removing the show operator takes the drawing; the
    /// words stay unless the property list goes too. The first assertion is the
    /// control --- without it the check passes on a fixture that never had one.
    #[test]
    fn a_span_the_removal_touched_loses_its_copy_of_the_words() {
        let (mut doc, page) = one_page(
            "/Span << /ActualText (account 4711-0815) >> BDC\nBT (account 4711-0815) Tj ET\nEMC",
        );
        assert!(
            stream(&doc, page).contains("4711-0815"),
            "the fixture must carry the words twice, or this cannot fail"
        );
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 1);
        assert!(
            !stream(&doc, page).contains("4711-0815"),
            "the words are gone from the property list as well: {}",
            stream(&doc, page)
        );
        assert!(
            !stream(&doc, page).contains("ActualText"),
            "and so is the key that held them"
        );
    }

    /// The over-removal control, and the reason the span is *touched* not *any*.
    ///
    /// A page with two tagged lines, one of them redacted. Clearing every span
    /// on the page would pass the test above perfectly and destroy the
    /// accessibility text of every line the reader did not mark.
    #[test]
    fn a_span_no_removal_touched_keeps_its_shadow_text() {
        let (mut doc, page) = one_page(
            "/Span << /ActualText (secret) >> BDC\nBT (secret) Tj ET\nEMC\n             /Span << /ActualText (public) >> BDC\nBT (public) Tj ET\nEMC",
        );
        let removed = remove_shows(&mut doc, page, &[0], 2).expect("remove");
        assert_eq!(removed.carriers, 1, "one span was touched, not both");
        let after = stream(&doc, page);
        assert!(!after.contains("(secret)"), "{after}");
        assert!(
            after.contains("ActualText") && after.contains("(public)"),
            "the untouched span keeps its alternate text: {after}"
        );
    }

    /// Both spans, which is what makes the ordering in [`remove_shows`] bite.
    ///
    /// `clear_shadow_text` addresses a span by where its `BDC` sits among the
    /// operations, so it has to run **before** the deletion renumbers them. With
    /// one span the two orders agree and nothing can tell them apart; with two,
    /// the second span's `EMC` has moved down by the time the walk reaches it,
    /// the frame is popped before the removal inside it is seen, and its copy of
    /// the words survives.
    #[test]
    fn two_spans_each_holding_a_removed_line_both_lose_their_shadow_text() {
        let (mut doc, page) = one_page(
            "/Span << /ActualText (first) >> BDC\nBT (first) Tj ET\nEMC\n\
             /Span << /ActualText (second) >> BDC\nBT (second) Tj ET\nEMC",
        );
        let removed = remove_shows(&mut doc, page, &[0, 1], 2).expect("remove");
        assert_eq!(removed.carriers, 2);
        let after = stream(&doc, page);
        assert!(
            !after.contains("first") && !after.contains("second"),
            "neither span kept its copy: {after}"
        );
    }

    /// An outer span restates everything inside it, so it is touched too.
    #[test]
    fn an_enclosing_span_loses_its_shadow_text_as_well() {
        let (mut doc, page) = one_page(
            "/Part << /ActualText (outer secret) >> BDC\n             /Span << /ActualText (inner secret) >> BDC\nBT (inner secret) Tj ET\nEMC\nEMC",
        );
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 2, "both spans held a copy");
        assert!(
            !stream(&doc, page).contains("secret"),
            "{}",
            stream(&doc, page)
        );
    }

    /// All three keys, because they are three spellings of the same carrier.
    #[test]
    fn every_shadow_text_key_goes_not_just_the_famous_one() {
        let (mut doc, page) =
            one_page("/Span << /ActualText (a) /Alt (b) /E (c) /MCID 0 >> BDC\nBT (a) Tj ET\nEMC");
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 3);
        let after = stream(&doc, page);
        // **By value, not by key name.** `lopdf` writes a dictionary entry with
        // no space --- `/E(c)` --- so an assertion looking for `"/E "` is
        // satisfied whether the key went or stayed, which is an assertion that
        // cannot fail. The values are distinct on purpose.
        for gone in ["(a)", "(b)", "(c)"] {
            assert!(!after.contains(gone), "{gone} is still there: {after}");
        }
        assert!(
            after.contains("MCID"),
            "and the rest of the property list is left alone: {after}"
        );
    }

    /// A span the stream never closed still marks the removal inside it.
    ///
    /// Malformed, and the file least likely to be looked at twice. Dropping the
    /// unclosed frame would leave the carrier exactly there.
    #[test]
    fn a_span_that_was_never_closed_still_loses_its_shadow_text() {
        let (mut doc, page) = one_page("/Span << /ActualText (secret) >> BDC\nBT (secret) Tj ET");
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 1);
        assert!(
            !stream(&doc, page).contains("secret"),
            "{}",
            stream(&doc, page)
        );
    }

    /// `BMC` takes a tag and no property list, so there is nothing to clear.
    #[test]
    fn a_bmc_span_has_no_property_list_and_is_not_an_error() {
        let (mut doc, page) = one_page("/Span BMC\nBT (secret) Tj ET\nEMC");
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 0);
        assert!(shown(&doc, page).is_empty());
    }

    /// The refusal, and it must leave the document exactly as it found it.
    ///
    /// A named property list may be shared with any number of other pages, so
    /// stripping it in place would silently alter them --- `docs/PLAN.md` §6's
    /// clone-on-write rule. Writing the file with the words still in it is the
    /// other option and is the confident lie the module exists to prevent.
    #[test]
    fn a_shared_property_list_carrying_the_words_refuses_and_removes_nothing() {
        let (mut doc, page) = one_page_named(
            "/Span /MC0 BDC\nBT (secret) Tj ET\nEMC",
            "MC0",
            dictionary! { "ActualText" => Object::string_literal("secret") },
        );
        let before = shown(&doc, page);
        let why = remove_shows(&mut doc, page, &[0], 1).expect_err("must refuse");
        assert!(why.contains("/MC0") && why.contains("/ActualText"), "{why}");
        assert!(why.contains("nothing was removed"), "{why}");
        assert_eq!(shown(&doc, page), before, "and nothing was");
    }

    /// The over-refusal control, and it is the common case rather than a corner.
    ///
    /// `/OC /MC0 BDC` is optional content --- a named property list on nearly
    /// every layered drawing --- and it carries no text at all. A refusal keyed
    /// on the *name* rather than on the key would make those pages unredactable.
    #[test]
    fn a_shared_property_list_with_no_shadow_text_does_not_refuse() {
        let (mut doc, page) = one_page_named(
            "/OC /MC0 BDC\nBT (secret) Tj ET\nEMC",
            "MC0",
            dictionary! { "Type" => "OCG", "Name" => Object::string_literal("Layer 1") },
        );
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 0);
        assert!(shown(&doc, page).is_empty(), "and the words went");
    }

    /// A name that resolves to nothing is not a carrier, so it is not refused.
    #[test]
    fn a_property_list_name_that_resolves_to_nothing_does_not_refuse() {
        let (mut doc, page) = one_page("/Span /MC0 BDC\nBT (secret) Tj ET\nEMC");
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 0);
        assert!(shown(&doc, page).is_empty());
    }
    /// An annotation written inline in `/Annots`, in the array itself and in an
    /// array held as its own object: the one over the region goes, the one away
    /// from it stays, and so does a referenced one the other rule decides.
    #[test]
    fn an_annotation_written_inline_in_annots_over_a_region_is_taken() {
        for held in [false, true] {
            let (mut doc, page, ids) =
                one_page_annots("BT (x) Tj ET", vec![note([400.0, 400.0, 500.0, 420.0])]);
            let entries = vec![
                Object::Dictionary(note([100.0, 100.0, 200.0, 120.0])),
                Object::Dictionary(note([400.0, 400.0, 500.0, 420.0])),
                Object::Reference(ids[0]),
            ];
            let annots: Object = if held {
                doc.add_object(entries).into()
            } else {
                entries.into()
            };
            doc.get_object_mut(page)
                .and_then(Object::as_dict_mut)
                .expect("the page")
                .set("Annots", annots);
            let areas = [[90.0, 90.0, 210.0, 130.0]];
            assert_eq!(
                take_inline_annots(
                    &mut doc,
                    page,
                    &areas,
                    &mut std::collections::HashSet::new()
                ),
                1,
                "held {held}"
            );
            let left = doc
                .get_dictionary(page)
                .and_then(|page| page.get(b"Annots"))
                .and_then(|object| doc.dereference(object).map(|(_, object)| object))
                .and_then(Object::as_array)
                .expect("the annotations")
                .clone();
            assert_eq!(
                left.len(),
                2,
                "the inline one away from it and the referenced one"
            );
            assert!(
                left.iter().all(|entry| match entry {
                    Object::Dictionary(annot) =>
                        rect_of(&doc, annot).is_some_and(|rect| !overlaps(rect, areas[0])),
                    _ => true,
                }),
                "and the one over the region is not among them"
            );
        }
    }

    /// An inline reply or popup to a taken annotation goes, wherever its own
    /// rectangle lies; and the popup an inline annotation taken here names
    /// joins what is forgotten.
    #[test]
    fn inline_dependents_of_a_taken_annotation_go_with_it() {
        let (mut doc, page, ids) =
            one_page_annots("BT (x) Tj ET", vec![note([100.0, 100.0, 200.0, 120.0])]);
        let popup = doc.add_object(note([600.0, 600.0, 700.0, 650.0]));
        let mut reply = note([400.0, 400.0, 500.0, 420.0]);
        reply.set("IRT", ids[0]);
        let mut window = note([400.0, 500.0, 500.0, 520.0]);
        window.set("Parent", ids[0]);
        let mut taken_here = note([110.0, 100.0, 190.0, 120.0]);
        taken_here.set("Popup", popup);
        let away = note([400.0, 300.0, 500.0, 320.0]);
        doc.get_object_mut(page)
            .and_then(Object::as_dict_mut)
            .expect("the page")
            .set(
                "Annots",
                vec![
                    Object::Reference(ids[0]),
                    Object::Dictionary(reply),
                    Object::Dictionary(window),
                    Object::Dictionary(taken_here),
                    Object::Dictionary(away),
                    Object::Reference(popup),
                ],
            );
        let areas = [[90.0, 90.0, 210.0, 130.0]];
        let mut taken: std::collections::HashSet<lopdf::ObjectId> =
            covered_annots(&doc, page, &areas).into_iter().collect();
        assert_eq!(
            taken,
            std::collections::HashSet::from([ids[0]]),
            "the control"
        );

        let gone = take_inline_annots(&mut doc, page, &areas, &mut taken);

        assert_eq!(
            gone, 3,
            "the reply, the popup window and the one over the region"
        );
        assert!(taken.contains(&popup), "the popup the inline one named");
        let left = doc
            .get_dictionary(page)
            .and_then(|page| page.get(b"Annots"))
            .and_then(Object::as_array)
            .expect("the annotations")
            .clone();
        assert_eq!(
            left,
            vec![
                Object::Reference(ids[0]),
                Object::Dictionary(note([400.0, 300.0, 500.0, 320.0])),
                Object::Reference(popup),
            ],
            "the one away from the region, answering nothing, stays"
        );
    }

    /// The carrier: an annotation over the region goes with the words.
    #[test]
    fn an_annotation_over_the_region_is_taken() {
        let (doc, page, ids) =
            one_page_annots("BT (x) Tj ET", vec![note([100.0, 100.0, 200.0, 120.0])]);
        assert_eq!(
            covered_annots(&doc, page, &[[90.0, 90.0, 210.0, 130.0]]),
            vec![ids[0]]
        );
    }

    /// The over-removal control, and it is the half that keeps the rest honest.
    ///
    /// A page's other comments are not the reader's to lose. A rule that took
    /// every annotation on a page would pass the check above perfectly.
    #[test]
    fn an_annotation_away_from_the_region_is_left() {
        let (doc, page, _) =
            one_page_annots("BT (x) Tj ET", vec![note([400.0, 400.0, 500.0, 420.0])]);
        assert!(covered_annots(&doc, page, &[[90.0, 90.0, 210.0, 130.0]]).is_empty());
    }

    /// Touching is not overlapping, the same rule `covered` uses for objects.
    #[test]
    fn an_annotation_flush_against_the_region_is_left() {
        let (doc, page, _) =
            one_page_annots("BT (x) Tj ET", vec![note([200.0, 100.0, 300.0, 120.0])]);
        assert!(covered_annots(&doc, page, &[[100.0, 100.0, 200.0, 120.0]]).is_empty());
    }

    /// `/Rect` corners either way round, which §12.5.2 permits.
    ///
    /// Without the normalisation an upside-down rectangle overlaps nothing, so
    /// an annotation sitting squarely on the region reads as one nowhere near
    /// it --- the quiet direction, which leaves the words.
    #[test]
    fn an_annotation_whose_corners_are_the_other_way_round_is_still_found() {
        let (doc, page, ids) =
            one_page_annots("BT (x) Tj ET", vec![note([200.0, 120.0, 100.0, 100.0])]);
        assert_eq!(
            covered_annots(&doc, page, &[[90.0, 90.0, 210.0, 130.0]]),
            vec![ids[0]]
        );
    }

    /// An annotation this cannot place is taken, not kept.
    ///
    /// Deny by default in the only direction that cannot leave the words. The
    /// three shapes are one rule, and each is a real malformation.
    #[test]
    fn an_annotation_with_no_readable_rectangle_is_taken() {
        for broken in [
            dictionary! { "Type" => "Annot", "Subtype" => "Text" },
            dictionary! { "Type" => "Annot", "Rect" => vec![Object::Real(1.0), Object::Real(2.0)] },
            dictionary! { "Type" => "Annot", "Rect" => vec![
                Object::string_literal("no"), Object::Real(2.0),
                Object::Real(3.0), Object::Real(4.0),
            ] },
        ] {
            let (doc, page, ids) = one_page_annots("BT (x) Tj ET", vec![broken]);
            assert_eq!(
                covered_annots(&doc, page, &[[0.0, 0.0, 1.0, 1.0]]),
                vec![ids[0]],
                "an annotation with no readable rectangle is taken"
            );
        }
    }

    /// A popup carries its own `/Contents`, so it goes with its note.
    #[test]
    fn a_popup_goes_with_the_annotation_that_owns_it() {
        let (mut doc, page, ids) = one_page_annots(
            "BT (x) Tj ET",
            vec![
                note([100.0, 100.0, 200.0, 120.0]),
                note([400.0, 400.0, 500.0, 420.0]),
            ],
        );
        let popup = ids[1];
        let Ok(Object::Dictionary(parent)) = doc.get_object_mut(ids[0]) else {
            panic!("annotation")
        };
        parent.set("Popup", Object::Reference(popup));
        let taken = covered_annots(&doc, page, &[[90.0, 90.0, 210.0, 130.0]]);
        assert!(
            taken.contains(&ids[0]) && taken.contains(&popup),
            "{taken:?}"
        );
    }

    /// A reply is a copy of the conversation, and a chain of them goes whole.
    ///
    /// **The replies come first on `/Annots`, and that ordering is the test.**
    /// Two links written the other way round --- note, reply, reply --- are
    /// picked up by a single pass, because each reply's parent was added to the
    /// set earlier in the same walk. So the fixture that reads most naturally is
    /// exactly the one a single pass handles, and the mutation collapsing the
    /// fixed point to one pass SURVIVED against it. Written parent-last, one
    /// pass sees a reply whose parent is not in the set yet and leaves it.
    ///
    /// `/Annots` has no required order and a producer that appends replies as
    /// they are written gives this one, so it is the ordinary case rather than a
    /// contrived one.
    #[test]
    fn a_chain_of_replies_goes_with_the_note_it_answers() {
        let (mut doc, page, ids) = one_page_annots(
            "BT (x) Tj ET",
            vec![
                note([420.0, 420.0, 520.0, 440.0]),
                note([400.0, 400.0, 500.0, 420.0]),
                note([100.0, 100.0, 200.0, 120.0]),
            ],
        );
        let (note_id, reply, further) = (ids[2], ids[1], ids[0]);
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(reply) else {
            panic!("annotation")
        };
        dictionary.set("IRT", Object::Reference(note_id));
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(further) else {
            panic!("annotation")
        };
        dictionary.set("IRT", Object::Reference(reply));
        let taken = covered_annots(&doc, page, &[[90.0, 90.0, 210.0, 130.0]]);
        assert_eq!(taken.len(), 3, "the note and both replies: {taken:?}");
    }

    /// A reply to an annotation that stays, stays. The control for the loop.
    #[test]
    fn a_reply_to_an_annotation_nobody_touched_is_left() {
        let (mut doc, page, ids) = one_page_annots(
            "BT (x) Tj ET",
            vec![
                note([400.0, 400.0, 500.0, 420.0]),
                note([420.0, 420.0, 520.0, 440.0]),
            ],
        );
        let first = ids[0];
        let Ok(Object::Dictionary(reply)) = doc.get_object_mut(ids[1]) else {
            panic!("annotation")
        };
        reply.set("IRT", Object::Reference(first));
        assert!(covered_annots(&doc, page, &[[90.0, 90.0, 210.0, 130.0]]).is_empty());
    }

    /// `/Annots 12 0 R` is as common as the inline array and is not the same shape.
    #[test]
    fn an_annots_array_that_is_its_own_object_is_read() {
        let (mut doc, page, ids) =
            one_page_annots("BT (x) Tj ET", vec![note([100.0, 100.0, 200.0, 120.0])]);
        let array = doc.add_object(Object::Array(vec![Object::Reference(ids[0])]));
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(page) else {
            panic!("page")
        };
        dictionary.set("Annots", Object::Reference(array));
        assert_eq!(
            covered_annots(&doc, page, &[[90.0, 90.0, 210.0, 130.0]]),
            vec![ids[0]]
        );
    }

    /// A page with no annotations at all, which is most pages.
    #[test]
    fn a_page_with_no_annots_gives_up_nothing() {
        let (doc, page) = one_page("BT (x) Tj ET");
        assert!(covered_annots(&doc, page, &[[0.0, 0.0, 1000.0, 1000.0]]).is_empty());
    }

    /// No regions is no removal, the emptiness control for the whole walk.
    #[test]
    fn an_annotation_is_left_when_there_are_no_regions() {
        let (doc, page, _) =
            one_page_annots("BT (x) Tj ET", vec![note([100.0, 100.0, 200.0, 120.0])]);
        assert!(covered_annots(&doc, page, &[]).is_empty());
    }
    /// The second home of the shadow-text row, and the reason it needs its own
    /// pass: nothing in the content stream leads to it.
    #[test]
    fn the_structure_element_a_removed_span_belongs_to_loses_its_shadow_text() {
        let (mut doc, page, ids, _) =
            one_page_tagged("/Span << /MCID 0 >> BDC\nBT (secret) Tj ET\nEMC", 1, false);
        assert!(
            has_shadow_text(&doc, ids[0]),
            "the control: it starts there"
        );
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.struct_carriers, 1);
        assert!(!has_shadow_text(&doc, ids[0]));
    }

    /// An ancestor restates everything beneath it, so it goes too.
    #[test]
    fn an_ancestor_of_that_element_loses_its_shadow_text_as_well() {
        let (mut doc, page, ids, ancestor) =
            one_page_tagged("/Span << /MCID 0 >> BDC\nBT (secret) Tj ET\nEMC", 1, true);
        let ancestor = ancestor.expect("built with one");
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.struct_carriers, 2, "the leaf and the one above it");
        assert!(!has_shadow_text(&doc, ids[0]));
        assert!(!has_shadow_text(&doc, ancestor));
    }

    /// The over-removal control, and it is the half that keeps the rest honest.
    ///
    /// Two tagged lines, one redacted. A rule that stripped the whole tree would
    /// pass both checks above perfectly and take the alternate text of every
    /// line the reader did not mark.
    #[test]
    fn the_element_for_a_line_nobody_redacted_keeps_its_shadow_text() {
        let (mut doc, page, ids, _) = one_page_tagged(
            "/Span << /MCID 0 >> BDC\nBT (secret) Tj ET\nEMC\n\
             /Span << /MCID 1 >> BDC\nBT (public) Tj ET\nEMC",
            2,
            false,
        );
        let removed = remove_shows(&mut doc, page, &[0], 2).expect("remove");
        assert_eq!(removed.struct_carriers, 1, "one element, not both");
        assert!(!has_shadow_text(&doc, ids[0]));
        assert!(
            has_shadow_text(&doc, ids[1]),
            "the untouched line keeps its own"
        );
    }

    /// A span with no `/MCID` names no element, so nothing in the tree moves.
    ///
    /// The ordinary shape of `/ActualText` used for a ligature or an
    /// abbreviation, which a producer writes without tagging anything.
    #[test]
    fn a_span_with_no_mcid_reaches_no_structure_element() {
        let (mut doc, page, ids, _) = one_page_tagged(
            "/Span << /ActualText (secret) >> BDC\nBT (secret) Tj ET\nEMC",
            1,
            false,
        );
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.carriers, 1, "the span's own copy still goes");
        assert_eq!(removed.struct_carriers, 0);
        assert!(has_shadow_text(&doc, ids[0]));
    }

    /// An untagged page, which is most pages, and no error either.
    #[test]
    fn a_page_with_no_struct_parents_is_left_alone() {
        let (mut doc, page) = one_page("/Span << /MCID 0 >> BDC\nBT (secret) Tj ET\nEMC");
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.struct_carriers, 0);
    }

    /// A parent tree written as `/Kids` rather than one flat `/Nums`.
    ///
    /// **The shape every large document uses**, and the one no fixture here has:
    /// a producer with many pages writes a balanced tree with `/Limits`. Reading
    /// only `/Nums` would find nothing on all of them, silently, because a miss
    /// and an untagged page are the same answer.
    #[test]
    fn a_parent_tree_written_as_kids_is_followed() {
        let (mut doc, page, ids, _) =
            one_page_tagged("/Span << /MCID 0 >> BDC\nBT (secret) Tj ET\nEMC", 1, false);
        // Re-shape the flat tree into a root with two kids, the key in the
        // second -- so a walk that stops at the first kid fails too.
        let entry: Vec<Object> = ids.iter().map(|id| Object::Reference(*id)).collect();
        let far = doc.add_object(dictionary! {
            "Limits" => vec![Object::Integer(9), Object::Integer(9)],
            "Nums" => vec![Object::Integer(9), Object::Array(Vec::new())],
        });
        let near = doc.add_object(dictionary! {
            "Limits" => vec![Object::Integer(0), Object::Integer(0)],
            "Nums" => vec![Object::Integer(0), Object::Array(entry)],
        });
        let root = doc.add_object(dictionary! {
            "Kids" => vec![Object::Reference(far), Object::Reference(near)],
        });
        let tree_root = doc
            .catalog()
            .expect("catalog")
            .get(b"StructTreeRoot")
            .and_then(Object::as_reference)
            .expect("tree");
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(tree_root) else {
            panic!("the structure root is a dictionary")
        };
        dictionary.set("ParentTree", root);

        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.struct_carriers, 1);
        assert!(!has_shadow_text(&doc, ids[0]));
    }

    /// An `/MCID` past the end of the page's entry names no element.
    #[test]
    fn an_mcid_past_the_end_of_the_entry_names_no_element() {
        let (mut doc, page, ids, _) =
            one_page_tagged("/Span << /MCID 7 >> BDC\nBT (secret) Tj ET\nEMC", 1, false);
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.struct_carriers, 0);
        assert!(has_shadow_text(&doc, ids[0]));
    }

    /// A `/P` chain that loops terminates, and takes what it reached.
    ///
    /// The tree is the document's to shape and a cycle in it is one dictionary
    /// away. What stops the walk is `MAX_ANCESTORS`, and this is the test that
    /// says so on the input that needs it.
    ///
    /// **Its failure mode is a hang rather than a red line**, which
    /// `docs/TRAPS.md` records as the weakest shape a check can have: remove the
    /// bound and this does not fail, it stops answering, and a run that never
    /// finishes reads as a broken harness. It is kept because the property is
    /// worth stating and because the bound's *other* consequence --- clearing
    /// nothing past it --- is what the `0..1` mutation reddens outright.
    #[test]
    fn a_parent_chain_that_loops_terminates() {
        let (mut doc, page, ids, ancestor) =
            one_page_tagged("/Span << /MCID 0 >> BDC\nBT (secret) Tj ET\nEMC", 1, true);
        let ancestor = ancestor.expect("built with one");
        let Ok(Object::Dictionary(dictionary)) = doc.get_object_mut(ancestor) else {
            panic!("the ancestor is a dictionary")
        };
        dictionary.set("P", Object::Reference(ids[0]));
        let removed = remove_shows(&mut doc, page, &[0], 1).expect("remove");
        assert_eq!(removed.struct_carriers, 2);
    }

    /// The parent tree is walked through `/Kids`, on a file a parser produced.
    ///
    /// Every other test here builds its structure tree in Rust, so
    /// [`number_tree_lookup`]'s `/Kids` descent --- the branch its own doc
    /// comment says every document large enough to matter needs --- had never
    /// once been reached through the loader. Both fixtures in the tree carrying
    /// a `/ParentTree` held **zero** occurrences of `/Limits` until 2026-09-02.
    ///
    /// `text-marked.pdf` now writes the balanced shape, and its first kid is a
    /// trap: `/Limits [5 9]` while its `/Nums` claims key 0 and maps it to the
    /// element for the line nobody redacts. A reader that scanned every kid
    /// instead of honouring `/Limits` therefore gets a *different, wrong* answer
    /// rather than no answer, which is what makes this assertion able to fail.
    ///
    /// **Where its falsifier lives, stated because the answer is not CI.**
    /// `scripts/ci_fixtures.py` deliberately builds nothing from
    /// `make_text_pdf.py` --- it needs fonttools and embeds a *system* font ---
    /// so on a hosted runner this prints `[SKIP]` and passes. What proves it can
    /// go red is `scripts/mutate_rust.py`, which carries two mutations aimed
    /// here and catches both. That is the same footing as every other assertion
    /// resting on this fixture; it is written down rather than assumed, because
    /// a test that skips reports success in exactly the voice of one that ran.
    #[test]
    fn a_balanced_parent_tree_is_walked_through_its_kids() {
        let path = std::path::Path::new("../testdata/text-marked.pdf");
        let Ok(doc) = Document::load(path) else {
            crate::fixtures::missing("[SKIP] text-marked.pdf: not generated");
            return;
        };
        let page = *doc.get_pages().get(&1).expect("the fixture has a page 1");

        // The fixture's shape, asserted rather than assumed. Without this the
        // test passes exactly as well on the flat `/Nums` tree the file used to
        // carry, so it would not notice the very shape it exists to exercise
        // being removed --- and the `/Kids` branch would go back to being
        // reached by nothing.
        let root = doc
            .catalog()
            .and_then(|catalog| catalog.get(b"StructTreeRoot"))
            .and_then(|object| doc.dereference(object).map(|(_, object)| object))
            .and_then(Object::as_dict)
            .and_then(|tree| tree.get(b"ParentTree"))
            .and_then(|object| doc.dereference(object).map(|(_, object)| object))
            .and_then(Object::as_dict)
            .expect("the fixture has a parent tree")
            .clone();
        assert!(
            root.get(b"Kids").is_ok(),
            "the fixture's parent tree must be balanced, or this tests nothing"
        );
        assert!(
            root.get(b"Nums").is_err(),
            "and it must hold no shortcut at its root, for the same reason"
        );

        let entries = parent_tree_entry(&doc, page).expect("the tree resolves through /Kids");
        assert_eq!(entries.len(), 2, "one element per marked span on the page");

        // Which element came back is the whole check. The decoy's array holds
        // one entry and names the untouched line's element, so a walk that read
        // it would answer with a length of 1 and the wrong dictionary at 0.
        let shadow = |at: usize| -> String {
            let (_, object) = doc.dereference(&entries[at]).expect("a live reference");
            let dictionary = object.as_dict().expect("a structure element");
            String::from_utf8_lossy(
                dictionary
                    .get(b"ActualText")
                    .and_then(Object::as_str)
                    .expect("every element in this fixture carries one"),
            )
            .into_owned()
        };
        assert!(
            shadow(0).contains("STRUCT-CARRIER"),
            "MCID 0 is the redacted line's element, not the decoy's"
        );
        assert!(
            shadow(1).contains("STRUCT-OTHER"),
            "and MCID 1 is the untouched line's"
        );
    }

    /// The one page view these tests build, so a mismatch is the slot and never
    /// the rest of the record.
    fn view(id: u64, source: crate::docmodel::PageSource) -> crate::edits::PageView {
        crate::edits::PageView {
            id,
            source,
            turns: 0,
            crop: None,
        }
    }

    /// The one gate page they hand in, named by its number in the source file.
    fn gate(page: u32) -> crate::ocr_gate::GatePage {
        crate::ocr_gate::GatePage {
            unit: 1.0,
            page,
            regions: vec![[1.0, 2.0, 3.0, 4.0]],
            words: Vec::new(),
            taking: String::new(),
            width_pt: 612.0,
            height_pt: 792.0,
        }
    }

    /// **The identity case is the control**, and without it every assertion
    /// below is satisfied by a function that renumbers everything to zero.
    #[test]
    fn an_unchanged_page_order_leaves_every_gate_page_where_it_was() {
        use crate::docmodel::PageSource::Baseline;
        let pages: Vec<_> = (0..4).map(|n| view(u64::from(n), Baseline(n))).collect();
        let moved = super::gate_at_output_slots(&pages, vec![gate(0), gate(3)]);
        assert_eq!(
            moved.iter().map(|one| one.page).collect::<Vec<_>>(),
            vec![0, 3]
        );
    }

    /// The defect this function was written for, in the two shapes that reach
    /// it: a page deleted in front of the marked one, and pages inserted from
    /// another file in front of it.
    ///
    /// **The deletion is the older half and predates inserting anything**, which
    /// is what says this is not an imports fix wearing a general name.
    #[test]
    fn a_gate_page_follows_its_page_to_where_the_written_file_puts_it() {
        use crate::docmodel::PageSource::{Baseline, Imported};
        use crate::docmodel::SourceId;

        // Baseline pages 1, 2, 3 with page 0 deleted: the marked page 3 is at
        // slot 2 of the output, and the gate used to render slot 3.
        let dropped: Vec<_> = (1..4).map(|n| view(u64::from(n), Baseline(n))).collect();
        let moved = super::gate_at_output_slots(&dropped, vec![gate(3)]);
        assert_eq!(moved.len(), 1);
        assert_eq!(
            moved[0].page, 2,
            "page 3 of the file is slot 2 of the output"
        );
        assert_eq!(moved[0].regions, gate(3).regions, "and nothing else moved");

        // Two pages of another file in front of the marked one.
        let inserted = vec![
            view(
                9,
                Imported {
                    source: SourceId::from_raw(1),
                    page: 0,
                },
            ),
            view(
                8,
                Imported {
                    source: SourceId::from_raw(1),
                    page: 1,
                },
            ),
            view(0, Baseline(0)),
            view(1, Baseline(1)),
        ];
        let moved = super::gate_at_output_slots(&inserted, vec![gate(1)]);
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].page, 3);
    }

    /// A page the plan does not place has nothing to render, so it is dropped
    /// rather than pointed at slot zero.
    #[test]
    fn a_gate_page_the_plan_does_not_place_is_dropped() {
        use crate::docmodel::PageSource::Baseline;
        let pages = vec![view(0, Baseline(0))];
        assert!(super::gate_at_output_slots(&pages, vec![gate(7)]).is_empty());
        // And the page that *is* placed still comes through, so the filter is
        // discriminating rather than empty.
        assert_eq!(super::gate_at_output_slots(&pages, vec![gate(0)]).len(), 1);
    }

    /// One page object shown at two positions is judged once.
    #[test]
    fn a_page_the_document_shows_twice_is_gated_at_its_first_slot() {
        use crate::docmodel::PageSource::Baseline;
        let pages = vec![view(0, Baseline(0)), view(1, Baseline(0))];
        let moved = super::gate_at_output_slots(&pages, vec![gate(0)]);
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].page, 0);
    }

    /// The note is added when the scan found something it could not place and
    /// the document holds inserted pages, and in **no** other combination.
    ///
    /// All of them, because the ones that matter are the pairs that must stay
    /// quiet: a sentence on every redaction in such a document would make
    /// `redact::Applied::verified` false for every one of them, which is the
    /// document-wide refusal back again under another name. The `placed` arm is
    /// the 2026-09-21 half and has the same shape --- a note whose first clause
    /// is *the scan could not say which page* must not appear beside a report
    /// in which it did.
    #[test]
    fn the_inserted_pages_note_is_added_only_when_the_scan_found_something() {
        use std::collections::BTreeSet;
        let nothing: BTreeSet<String> = BTreeSet::new();
        let found: BTreeSet<String> = ["4711-0815".to_string()].into_iter().collect();

        assert_eq!(super::inserted_pages_note(0, &nothing, false), None);
        assert_eq!(
            super::inserted_pages_note(2, &nothing, false),
            None,
            "the one that matters"
        );
        assert_eq!(super::inserted_pages_note(0, &found, false), None);
        assert_eq!(
            super::inserted_pages_note(2, &found, true),
            None,
            "and the other one: the walk placed every word, so there is nothing to disclaim"
        );
        let said = super::inserted_pages_note(2, &found, false).expect("every half is true");
        assert!(said.contains("2 page(s) inserted"), "{said:?}");
        assert!(
            said.contains("could not say which page"),
            "the sentence is about what the scan could not say: {said:?}"
        );
        // And it claims nothing about the removal having worked, which the scan
        // has just said it cannot show.
        assert!(!said.contains("was removed"), "{said:?}");
    }

    /// A piece of one or two characters gets the sentence, and names itself;
    /// a longer one does not, alone or beside a short one.
    #[test]
    fn a_found_piece_of_one_or_two_characters_is_explained_and_a_longer_one_is_not() {
        let mut report = crate::verify::Report::default();
        report.found.insert("4711-0815".to_string());
        report.found.insert("250".to_string());
        assert_eq!(super::short_needle_note(&report), None);
        report.found.insert(",".to_string());
        report.found.insert("45".to_string());
        let said = super::short_needle_note(&report).expect("two short pieces were found");
        assert!(said.starts_with("\",\", \"45\" is too short"), "{said:?}");
        assert!(!said.contains("4711") && !said.contains("250"), "{said:?}");
        // Never reassurance: nothing established that the piece is gone.
        assert!(
            !said.contains("was removed.") && !said.contains("clean"),
            "{said:?}"
        );
        assert_eq!(
            super::short_needle_note(&crate::verify::Report::default()),
            None
        );
    }

    /// A short piece found on a marked page is not called a removal that did
    /// not take, and a long one beside it still is.
    #[test]
    fn only_short_pieces_on_a_marked_page_are_not_called_a_failed_removal() {
        let place = |report: &mut crate::verify::Report, needle: &str, page| {
            report.found.insert(needle.to_string());
            report.located.insert(
                needle.to_string(),
                crate::verify::Located::Pages(crate::verify::Placed {
                    pages: vec![page],
                    more: 0,
                }),
            );
        };
        let mut report = crate::verify::Report::default();
        place(&mut report, "4", 2);
        place(&mut report, ",", 2);
        assert_eq!(super::marked_pages_note(&report, &[2]), None);
        assert_eq!(super::marked_pages_note(&report, &[3]), None);
        place(&mut report, "4711-0815", 3);
        assert_eq!(super::marked_pages_note(&report, &[2]), None);
        place(&mut report, "4711-0815", 2);
        let said = super::marked_pages_note(&report, &[2]).expect("a whole word is still there");
        assert!(said.contains("where regions were marked"), "{said:?}");
    }

    /// A report whose findings the walk placed, read against the marked pages.
    fn placed_on(slots: &[u32]) -> crate::verify::Report {
        let mut report = crate::verify::Report::default();
        report.found.insert("4711-0815".to_string());
        report.located.insert(
            "4711-0815".to_string(),
            crate::verify::Located::Pages(crate::verify::Placed {
                pages: slots.to_vec(),
                more: 0,
            }),
        );
        report
    }

    /// The word is on a page the reader marked: a removal that did not take.
    ///
    /// **Two subjects, and the second is about the sentence rather than the
    /// logic.** One marked page and two marked pages have to read as English,
    /// and the phrasing that comes first --- the pages as the subject of *was
    /// marked* --- agrees with nothing in the plural. A test of one page only
    /// cannot see that.
    #[test]
    fn a_surviving_word_is_located_only_to_the_marked_page() {
        let said = super::marked_pages_note(&placed_on(&[2]), &[2]).expect("placed and marked");
        assert_eq!(
            said,
            "a word reported above is still on page 3, where regions were marked for removal"
        );

        let two = super::marked_pages_note(&placed_on(&[2, 4]), &[2, 4]).expect("both marked");
        assert_eq!(
            two,
            "a word reported above is still on pages 3 and 5, where regions were marked for \
             removal"
        );
    }

    /// The word is only where nothing was marked, which is the case that was
    /// unreadable before the walk existed.
    ///
    /// **The sentence must not read as a clean verdict.** `Applied::verified`
    /// is `why.is_empty()` and the scan's own *still in the file* reason is
    /// still in that list, so the file is still *not verified* --- this only
    /// says which half of the finding is the reader's to act on. The assertion
    /// pins the absence of any claim about the file being clean.
    #[test]
    fn a_word_only_on_unmarked_pages_says_so_and_claims_nothing_more() {
        let said = super::marked_pages_note(&placed_on(&[0]), &[2]).expect("placed and marked");
        assert_eq!(
            said,
            "every word reported above is on a page no region was marked on --- page 3 carried \
             the regions, and none of them carries any of those words"
        );
        assert!(
            !said.contains("verified") && !said.contains("clean"),
            "the note says what was proved about the marked pages and nothing about the file"
        );
    }

    /// Nothing is said while any finding went unplaced, however few.
    ///
    /// **The control the whole function rests on**, and it is `all` rather than
    /// `any` because an unplaced word could be the one on the marked page. Two
    /// needles, one placed off the marked page and one placed nowhere: reading
    /// only the first would produce *the pages you marked are clean* about a
    /// file nobody has accounted for.
    #[test]
    fn a_single_unplaced_finding_silences_the_comparison() {
        let mut report = placed_on(&[0]);
        report.found.insert("SECOND".to_string());
        report
            .located
            .insert("SECOND".to_string(), crate::verify::Located::Unplaced);
        assert!(!report.placed());
        assert_eq!(super::marked_pages_note(&report, &[2]), None);

        // And the control: with that one placed too, the sentence comes back.
        report.located.insert(
            "SECOND".to_string(),
            crate::verify::Located::Pages(crate::verify::Placed {
                pages: vec![0],
                more: 0,
            }),
        );
        assert!(super::marked_pages_note(&report, &[2]).is_some());
    }

    /// A report that found nothing says nothing, rather than saying it is clean.
    #[test]
    fn a_report_with_no_findings_draws_no_comparison() {
        assert_eq!(
            super::marked_pages_note(&crate::verify::Report::default(), &[2]),
            None,
            "there is nothing to place, so there is nothing to compare"
        );
    }

    /// Replaces the bytes of the stream `id` names, uncompressed.
    fn set_stream(doc: &mut Document, id: lopdf::ObjectId, body: &str) {
        doc.get_object_mut(id)
            .and_then(Object::as_stream_mut)
            .expect("a stream")
            .set_plain_content(body.as_bytes().to_vec());
    }

    /// What the stream `id` names holds now, decoded.
    fn stream_says(doc: &Document, id: lopdf::ObjectId) -> String {
        let stream = doc.get_object(id).and_then(Object::as_stream).unwrap();
        let body = stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone());
        String::from_utf8_lossy(&body).into_owned()
    }

    /// A content stream `lopdf` cannot read to its end is refused by every
    /// function that would write it back.
    ///
    /// **`Content::decode` answers with the operations before the first token
    /// it cannot read and says nothing about the rest.** A removal built on
    /// that re-encodes the part it was given, so everything after the token
    /// leaves the page with the redaction: here a rule or a line of text
    /// nobody marked, in a document a table or a whole column. The count the
    /// correspondence guard compares can still agree, which is why that guard
    /// is not the one that catches it.
    ///
    /// One case per stream that is re-encoded: the page's for text, pictures
    /// and drawings, and a form's for the same three, of which pictures and
    /// drawings share one reader. Each runs twice. Without the token the
    /// removal succeeds, which is what makes the refusal a fact about the token
    /// and not about a fixture the function would have refused anyway; with it
    /// the removal is refused and the stream is byte for byte what it was.
    #[test]
    fn a_content_stream_that_does_not_parse_to_its_end_is_refused() {
        // Neither an operand nor an operator, so the parse stops in front of it.
        const UNREADABLE: &str = "}\n";
        const AFTER: &str = "0 0 m 987.5 10 l S\n";
        // The premise, measured rather than assumed: the lenient decode gives
        // back the part before the token and reports no error.
        let lenient = Content::decode(format!("BT (name) Tj ET\n{UNREADABLE}{AFTER}").as_bytes())
            .expect("the lenient decode does not complain");
        assert_eq!(
            lenient.operations.len(),
            3,
            "and what it returns ends where the token stands"
        );

        // A fixture is the document, its page and the stream that is rewritten,
        // made with `token` between what is removed and what follows it.
        type Fixture = fn(&str) -> (Document, lopdf::ObjectId, lopdf::ObjectId);
        type Removal = fn(&mut Document, lopdf::ObjectId) -> Result<(), String>;
        let cases: [(&str, Fixture, Removal); 5] = [
            (
                "text on the page",
                |token| {
                    let (doc, page) = one_page(&format!("BT (name) Tj ET\n{token}{AFTER}"));
                    let content = doc.get_page_contents(page)[0];
                    (doc, page, content)
                },
                |doc, page| remove_shows(doc, page, &[0], 1).map(|_| ()),
            ),
            (
                "a picture on the page",
                |token| {
                    let (mut doc, page, _) = page_with_images(1);
                    let content = doc.get_page_contents(page)[0];
                    set_stream(&mut doc, content, &format!("/Im0 Do\n{token}{AFTER}"));
                    (doc, page, content)
                },
                |doc, page| remove_images(doc, page, &[0], 1).map(|_| ()),
            ),
            (
                "a drawing on the page",
                |token| {
                    let (doc, page) = one_page(&format!("0 0 m 5 5 l S\n{token}{AFTER}"));
                    let content = doc.get_page_contents(page)[0];
                    (doc, page, content)
                },
                // Two paths without the token and one with it, so the count is
                // the one a lenient read would have agreed with either way.
                |doc, page| {
                    let paths = painted_path_count(doc, page)?;
                    take_paths(doc, page, &[0], &[], paths).map(|_| ())
                },
            ),
            (
                "text in a form",
                |token| {
                    let (mut doc, page, forms) = page_with_forms(1, 1);
                    set_stream(
                        &mut doc,
                        forms[0],
                        &format!("BT (f0L0) Tj ET\n{token}{AFTER}"),
                    );
                    (doc, page, forms[0])
                },
                |doc, page| remove_form_shows(doc, page, &[(0, 1)], 0, &[0]).map(|_| ()),
            ),
            (
                "a drawing in a form",
                |token| {
                    let (mut doc, page, forms) = page_with_forms(1, 0);
                    set_stream(
                        &mut doc,
                        forms[0],
                        &format!("0 0 m 5 5 l S\n{token}BT (after) Tj ET\n"),
                    );
                    (doc, page, forms[0])
                },
                |doc, page| super::take_form_paths(doc, page, &[(0, 1)], 0, &[0], &[]).map(|_| ()),
            ),
        ];

        for (what, fixture, removal) in cases {
            let (mut doc, page, _) = fixture("");
            removal(&mut doc, page)
                .unwrap_or_else(|why| panic!("{what}: the control has to be removable: {why}"));

            let (mut doc, page, stream) = fixture(UNREADABLE);
            let before = stream_says(&doc, stream);
            let why = removal(&mut doc, page).expect_err(&format!(
                "{what}: a stream read in part must not be written back"
            ));
            assert!(
                why.contains("does not parse to its end"),
                "{what}: refused for another reason: {why}"
            );
            assert_eq!(
                stream_says(&doc, stream),
                before,
                "{what}: and a refusal leaves the stream as it was"
            );
        }
    }

    /// A page whose content is not a stream is refused, not reported rewritten.
    ///
    /// `Document::change_page_content` answers `Ok` here having changed
    /// nothing, which is the answer a removal then reports its counts under.
    #[test]
    fn a_page_whose_content_is_not_a_stream_is_refused_rather_than_reported_rewritten() {
        let (mut doc, page) = one_page("BT (name) Tj ET\n");
        let not_a_stream = doc.add_object(dictionary! { "Type" => "Nothing" });
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Contents", vec![Object::Reference(not_a_stream)]);
        let why = super::replace_page_content(&mut doc, page, b"BT ET".to_vec())
            .expect_err("nothing was replaced, so nothing may be claimed");
        assert!(why.contains("could not be replaced"), "{why}");

        // And a page that names no content at all.
        doc.get_dictionary_mut(page).unwrap().remove(b"Contents");
        let why = super::replace_page_content(&mut doc, page, b"BT ET".to_vec())
            .expect_err("there is nothing to replace");
        assert!(why.contains("names no content stream"), "{why}");

        // The control: the same call on a page of one stream succeeds.
        let (mut doc, page) = one_page("BT (name) Tj ET\n");
        super::replace_page_content(&mut doc, page, b"BT ET".to_vec()).expect("replaced");
        assert_eq!(doc.get_page_content(page), b"BT ET\n");
    }

    /// Two pages that name one content stream, as a repeated page is written:
    /// what is removed from the first stays on the second, which nobody
    /// marked.
    #[test]
    fn a_redaction_on_one_of_two_pages_sharing_a_stream_leaves_the_other_page_as_it_was() {
        const BEFORE: &str = "BT (SYNTHETIC SECRET) Tj ET\nBT (kept) Tj ET\n";
        let shared = || {
            let (mut doc, first) = one_page(BEFORE);
            let stream = doc.get_page_contents(first)[0];
            let parent = doc
                .get_dictionary(first)
                .and_then(|page| page.get(b"Parent"))
                .and_then(Object::as_reference)
                .expect("the page tree");
            let second = doc.add_object(dictionary! {
                "Type" => "Page", "Parent" => parent, "Contents" => stream,
            });
            let tree = doc.get_dictionary_mut(parent).expect("the page tree");
            tree.set("Kids", vec![first.into(), second.into()]);
            tree.set("Count", 2);
            assert_eq!(doc.get_pages().len(), 2, "two pages");
            (doc, first, second, stream)
        };

        let (mut doc, first, second, stream) = shared();
        let removed = remove_shows(&mut doc, first, &[0], 2).expect("removed");
        assert_eq!(removed.removed, 1);
        let says = |doc: &Document, page| {
            String::from_utf8_lossy(&doc.get_page_content(page)).into_owned()
        };
        assert!(
            !says(&doc, first).contains("SECRET"),
            "{}",
            says(&doc, first)
        );
        assert!(
            says(&doc, first).contains("(kept)"),
            "{}",
            says(&doc, first)
        );
        assert_eq!(says(&doc, second), format!("{BEFORE}\n"), "the second page");
        assert_eq!(doc.get_page_contents(second), [stream]);
        assert_ne!(
            doc.get_page_contents(first),
            [stream],
            "a stream of its own"
        );

        // The control: the same page alone is rewritten where it stands, so
        // the new stream above is for the sharing and not for every page.
        let (mut doc, page) = one_page(BEFORE);
        let stream = doc.get_page_contents(page)[0];
        remove_shows(&mut doc, page, &[0], 2).expect("removed");
        assert_eq!(doc.get_page_contents(page), [stream]);
        assert!(!says(&doc, page).contains("SECRET"), "{}", says(&doc, page));
    }
}
