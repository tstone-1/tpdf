//! The open documents' edit models, and the shapes the frontend sees.
//!
//! [`docmodel`](crate::docmodel) is deliberately a pure module: it holds no
//! file, no bytes and no `lopdf` object, which is what lets its tests drive it
//! directly. This is the layer that gives it a home --- one [`Doc`] per open
//! document, keyed by the same `doc` handle every other command takes --- and
//! the layer that translates between the two vocabularies at the boundary.
//!
//! **The two vocabularies, and why the translation is here.** The frontend
//! addresses pages by *position*: slot 0 is the first page in the scroller, and
//! every array it holds --- sizes, boxes, tile epochs --- is indexed that way. The
//! model addresses pages by *identity*, for the reason `docmodel`'s own note
//! gives: a command that names a position is wrong the moment an earlier command
//! moves one. So a state reply carries both --- the order, and each page's id ---
//! and a command carries the id.
//!
//! That is not ceremony over an identity mapping. It is the one property that
//! makes a stale frontend safe: a reader who presses rotate on a page that a
//! command in flight has just deleted gets [`Refusal::PageDeleted`], which is a
//! diagnosis, where a position would have silently rotated whichever page moved
//! into that slot.
//!
//! **Slot `i` is no longer baseline page `i`, as of the increment that wired
//! [`Command::Delete`].** Every consumer that addresses a page --- the tile
//! request, `page_text`, `search_page`, the outline's destinations, links,
//! comments, the thumbnails, the accessibility tree --- goes through the
//! translation in `src/lib/pages.ts`, which is built from the `pages` of a state
//! reply and is the frontend's only copy of it.
//!
//! The translation is the frontend's rather than this layer's, and that is a
//! decision rather than an accident: the frontend has to hold the order anyway in
//! order to lay the document out, so a second translation here would be a second
//! reader of the same rule, able to disagree with the first about which page is
//! where. What crosses the boundary is one answer.
//!
//! **A plan can be out of document order**, since [`Command::Move`]. `save.rs`
//! and `print.rs` rebuild the page tree for one rather than refusing it, and
//! both check first: rebuilding it costs every page its ancestry, so a document
//! nobody rearranged must not go through that path.
//!
//! **A plan can hold pages no file of the reader's has yet**: a blank page the
//! model made, or a page of a second file, each a [`PageSource`] other than the
//! baseline. The file a page comes from is one of [`Plan::sources`], and the
//! writer is what creates the page; `docmodel`'s note says where each kind's
//! content comes from.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::docmodel::{
    Command, Doc, FieldChange, Mark, MarkId, MarkKind, ObjectId, PageId, PageSource, Point, Quad,
    Rect, Redaction, RedactionId, Refusal, Size, StampName, Stroke, SweepId, INK_WIDTH, NIB_MAX,
    NIB_MIN,
};
use crate::fingerprint::{Fingerprint, Opened};
use std::num::NonZeroU64;
// The modules the body reaches by path rather than by item, named so this block
// is the whole of this file's coupling rather than the half imported by item.
use crate::{annots, diag, failure, forms, imports, signature, textbox, textedit};

/// One open document: the edit model, and what its file looked like at open.
///
/// One value rather than two maps, and that is the whole reason it exists. The
/// fingerprint answers the same question `Doc`'s baseline does --- *what was
/// this file when the reader started editing it* --- so a document that has one
/// and not the other is a state nothing should be able to reach. Two maps keyed
/// the same way can drift; a struct cannot.
struct Open {
    model: Doc,
    /// What the file looked like at open, once the hash has been computed.
    ///
    /// **Behind a `OnceLock` because hashing is not free on the documents this
    /// project exists for.** Measured on this machine: 452 ms cold and 156 ms
    /// warm for the 337 MB scan fixture, against 3.8 ms for a 3 MB drawing and
    /// 0.1 ms for a small text page. Priority 1 is a cold start under 300 ms, so
    /// putting a full read in front of every open would spend more than the whole
    /// budget on exactly the files a reader most needs opened promptly.
    ///
    /// So it is computed on a thread and the open returns without it. Everything
    /// that needs it waits --- `Edits::plan`, which is only reached by a save or a
    /// print, both of which are about to read the whole file anyway. The inner
    /// `Option` is `None` when the fingerprint could not be taken at all; the
    /// `OnceLock` being unset means it is still being computed, and those are
    /// different states that must not be collapsed.
    opened_as: Arc<OnceLock<Option<Fingerprint>>>,
    /// The open handle, until the hash it feeds has been started.
    ///
    /// `Some` means the fingerprint has not begun; `None` means it has, or that
    /// there was never a file to hash. Taken rather than flagged, so starting it
    /// twice is not expressible --- see [`Edits::wake`].
    to_hash: Option<Opened>,
    /// The file's length and modification time at open, read through the handle
    /// the document was mapped from. See [`crate::fingerprint::stamp`].
    ///
    /// Beside the fingerprint rather than derived from it, because the
    /// fingerprint is deliberately not computed until the reader edits or saves
    /// and the watch on an open document runs from the first second. This costs
    /// one `fstat`. `None` for a document opened with no file.
    stamp: Option<String>,
    /// Set when the hash found the file changed since it was opened.
    ///
    /// The fingerprint is then `None`, so a save refuses, and this is what
    /// tells the watch the `None` means "changed" rather than "could not
    /// look" (`commands::document::document_differs`). Written before the cell
    /// is set, so whoever waited on the cell reads it. See
    /// [`crate::fingerprint::Opened::moved`].
    moved: Arc<std::sync::atomic::AtomicBool>,
    /// The render handle each other file is open under, by the model's id for it.
    ///
    /// **Held here, beside the journal, because this is the only owner that
    /// outlives the webview's interest in it.** An imported page is drawn by
    /// asking the other file's own worker pool, and that pool is a document of
    /// the render service like any other --- which lives until somebody names its
    /// id. `docs/TRAPS.md` records what happens to a resource whose only owner is
    /// on the far side of a boundary, so the webview is told the handle and never
    /// owns it: [`Edits::close`] hands every one back to be released with the
    /// document, and `release_documents` sweeps them with everything else.
    ///
    /// **Undo does not release one**, and cannot: the redo tail still names the
    /// file, and redo has to draw the same pages without asking the reader to
    /// choose it again. A new edit that discards that redo tail releases the
    /// handle once the model no longer references the source.
    ///
    /// Only files a successful import recorded are here. An entry never changes
    /// once written --- the model reuses a [`crate::docmodel::SourceId`] for the
    /// same bytes, and [`Edits::import`] hands back the second handle rather
    /// than replacing the first, which a page already on screen is using.
    sources: HashMap<crate::docmodel::SourceId, u32>,
    /// A file opened for an insert whose pages the reader has not chosen yet.
    ///
    /// **One per document, and a second prepare hands the first back** rather
    /// than queueing it: the reader is answering one question about one file,
    /// and a file they chose and then chose again over is a pool nobody will
    /// ask about. Owned here for [`sources`](Self::sources)' reason --- the
    /// webview is told an id and never holds the pool --- so [`Edits::close`]
    /// hands it back with the rest, and a document closed while the question
    /// is open cannot leave a worker pool behind it.
    pending: Option<PendingImport>,
}

/// A file opened, checked and fingerprinted for an insert, and not yet placed.
///
/// What [`Edits::prepare_import`] holds and [`Edits::commit_import`] places.
/// The fingerprint is in `source` already, taken at prepare: see
/// `commands::document::page_import_prepare` for why then.
#[derive(Debug)]
struct PendingImport {
    /// The id the webview names it by. Never reused within a session, so an
    /// answer to a question that has since been replaced is refused rather
    /// than applied to the file that replaced it.
    id: u64,
    /// The render service's handle for the file.
    handle: u32,
    source: crate::docmodel::SourceFile,
}

/// What [`Edits::prepare_import`] answers.
#[derive(Debug)]
#[must_use = "a replaced handle is a worker pool nobody else will close"]
pub struct Prepared {
    /// The id a commit or a cancel names this import by.
    pub pending: u64,
    /// The handle of an import this one replaced, which the caller releases.
    pub replaced: Option<u32>,
}

/// What `page_import_prepare` answers: the file is open and waiting for pages.
///
/// Field names are the Rust identifiers, for [`PageView`]'s reason.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PreparedImport {
    /// The id `page_import` and `page_import_cancel` name it by.
    pub pending: u64,
    /// How many pages the file has, which is what a page range is read against.
    pub pages: u32,
    /// The file's name without its directories, for the question the reader is
    /// asked. Never parsed.
    pub name: String,
}

/// One page as the frontend sees it.
///
/// Field names are the Rust identifiers --- there is no `rename_all` here, for
/// the same reason `render.rs` has none: `ipc.ts` mirrors these by hand and a
/// rename that only one side hears about type-checks green on both.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct PageView {
    /// The model's identity for this page, opaque to the frontend.
    ///
    /// Sent back verbatim in a command. Deliberately not a position and not the
    /// baseline page number, even where those three currently coincide.
    pub id: u64,
    /// What supplies the content: a page of the file, or a page tpdf made.
    ///
    /// **The model's own type rather than a mirror of it**, unlike everything
    /// else on this struct, and the reason is that the two would be one field's
    /// worth of drift apart: a wire copy would have to say which variant means
    /// what a second time, and `docs/TRAPS.md` records two copies of one
    /// distinction drifting until a mutation of one survived. It serialises as
    /// `{"baseline": n}` or `{"blank": {"width": w, "height": h}}`.
    ///
    /// A baseline page's number is equal to the slot only in a document nobody
    /// has edited. It is sent because it is what a tile request carries, and
    /// because a page with no baseline number at all is what tells the frontend
    /// there is nothing to ask a worker for.
    pub source: PageSource,
    /// Quarter turns clockwise **on top of the page's own `/Rotate`**, 0 to 3.
    ///
    /// Named for the composition, not the result --- the page may already say
    /// `/Rotate 90`, and PDFium composes the render rotation with it.
    pub turns: u8,
    /// The page's visible box as the reader has set it, or `None` for the
    /// file's own.
    ///
    /// `[llx, lly, urx, ury]` in the page's own space, y upwards --- what
    /// `/CropBox` uses, and the one place in this reply that is *not* in display
    /// space. It has to be: it is the number that decides what display space
    /// even is, so expressing it in that space would be circular.
    ///
    /// **Absolute, never a delta.** A second crop replaces the first, so
    /// clearing one is `None` rather than an inverse to compute, and a reader
    /// who crops twice gets the second answer rather than the composition of two
    /// --- which is what `docmodel::Command::Crop` means by taking an
    /// `Option<Rect>` rather than an adjustment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<[f64; 4]>,
}

/// A picture's width and height in pixels, as [`MarkView::picture`] carries it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PictureSize {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// One mark as the frontend sees it.
///
/// Field names are the Rust identifiers, as [`PageView`]'s are and for the same
/// reason.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct MarkView {
    /// Physical points per native unit of a text box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_unit: Option<f64>,
    /// The model's identity for this mark, sent back verbatim to remove it.
    pub id: u64,
    /// What kind of mark it is, so the reader can be told which one they are
    /// about to remove. The overlay does not draw from it --- PDFium paints
    /// every mark inside the tile --- so this is a label, not geometry.
    pub kind: MarkKind,
    /// A threaded reply cannot be reconstructed by the plain-mark clipboard.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_reply: bool,
    /// The page it is on, by [`PageView::id`] --- never a position.
    pub page: u64,
    /// Four numbers per quad: left, top, right, bottom, in display-space points
    /// from the page's top-left corner.
    ///
    /// Flat rather than a struct per quad, which is what `text.rs` does with
    /// character boxes and for the same reason: this crosses to the webview as
    /// JSON and the overlay wants to iterate rather than to name fields.
    pub quads: Vec<f32>,
    /// One entry per stroke, each `x y x y ...` in the same display space.
    ///
    /// **The overlay needs these or it cannot draw ink at all.** Every other
    /// kind takes its shape from the quads above, so this list is empty for
    /// them --- and for ink the quad is only the rectangle the drawing occupies,
    /// which is a box round the ink rather than the ink.
    pub strokes: Vec<Vec<f32>>,
    /// Which standard stamp this is, for `MarkKind::Stamp` and nothing else.
    ///
    /// **The overlay needs it or it cannot draw a stamp at all**, which is
    /// [`MarkView::strokes`]'s situation exactly: the quads say where the stamp
    /// is and this says what it says. A stamp with no name would be an empty
    /// border, and an empty border is a box.
    pub stamp: Option<StampName>,
    /// Which kind of form field, for [`MarkKind::Field`] and nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<crate::formfields::Placed>,
    /// Normalized signature pixels, shared by journal snapshots. `None` for a
    /// picture, whose pixels are [`MarkView::picture`]'s to fetch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<std::sync::Arc<signature::Image>>,
    /// A picture's size in pixels, for [`MarkKind::Picture`] and nothing else.
    ///
    /// **The size and not the pixels**, which is the difference from a
    /// signature's [`MarkView::image`]. This view goes back to the webview after
    /// every edit, and a picture is up to 16 MiB; the overlay fetches the pixels
    /// once per mark with `annot_picture_pixels`, as bytes rather than JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<PictureSize>,
    /// Red, green and blue in 0..=1.
    pub color: [f32; 3],
    /// How thick this mark's ink is, in points.
    ///
    /// **The overlay needs it or the tile and the overlay disagree.** PDFium
    /// paints every saved mark inside the tile at whatever `w` the appearance
    /// stream sets, and the overlay redraws ink on top from the strokes above;
    /// a constant here would draw every drawing at the default weight over a
    /// tile drawing it at the reader's, which reads as a rendering fault rather
    /// than as a wrong number.
    pub width: f64,
    /// What the reader typed, which may be empty.
    ///
    /// **Attacker-controlled the moment a saved file is reopened**, so it is
    /// treated exactly as `annots.rs` treats a body: it reaches the DOM as text
    /// and nothing here may carry a URL. See `docs/THREAT-MODEL.md` T8.
    pub note: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<crate::comment_text::Style>,
    /// The note broken into the lines a text box will be drawn in, empty for
    /// every other kind.
    ///
    /// **Computed here rather than in the overlay, and that is the whole point
    /// of the field.** The webview can measure text --- `ctx.measureText` --- but
    /// it would be measuring whatever font the system resolved, and the file is
    /// set in Helvetica by `textbox.rs`'s own metrics. Two measurements of two
    /// fonts break lines in different places, so a reader would see three lines
    /// on screen and get four in the saved file, with no way to tell which was
    /// right.
    ///
    /// So there is one layout, in one language, and the overlay draws the lines
    /// it is handed. It is the same argument `OUTLINE_WIDTH` makes for being one
    /// number, applied to an algorithm instead of a constant.
    ///
    /// Attacker-controlled exactly as [`MarkView::note`] is, and it reaches the
    /// DOM the same way: as text, through a canvas, never as markup.
    pub lines: Vec<String>,
}

/// One region a reader has marked for removal, as the backend reports it.
///
/// **Deliberately not a [`MarkView`] with another kind**, and the reason is the
/// one [`crate::docmodel::RedactionId`] states: a mark is written into the saved
/// file and a redaction must never be. Keeping them in two lists means the
/// writer's input --- [`Plan::marks`], built from [`EditState::marks`] --- cannot
/// carry one by accident, rather than not carrying one because somebody
/// remembered to filter.
///
/// It has no colour, no note and no author for [`crate::docmodel::Redaction`]'s
/// reason: nothing here is drawn into a file for anyone to read.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct RedactionView {
    /// The model's identity for this redaction, sent back verbatim to remove it.
    pub id: u64,
    /// The page it is on, by [`PageView::id`] --- never a position.
    pub page: u64,
    /// Four numbers --- left, top, right, bottom --- in display-space points
    /// from the page's top-left corner.
    ///
    /// One rectangle rather than a list, which is where this parts company with
    /// [`MarkView::quads`]. A redaction is a region a reader dragged out; see
    /// [`crate::docmodel::Redaction::area`].
    pub area: [f32; 4],
}

/// One comment out of the file that the reader has rewritten.
///
/// **The only thing in [`EditState`] that is about somebody else's annotation.**
/// Everything else there is something the reader made; this is a body written
/// over something that was already in the document, which is why it is addressed
/// by the *file's* name for it rather than by a model id.
///
/// The panel needs it because the comments it lists come from a scan of the file
/// and the scan does not know what the reader has typed since. Joining the two
/// on `object` is what stops an edited comment reading as unedited until the
/// document is saved and opened again.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct NoteEditView {
    /// The annotation object, as `[number, generation]`.
    ///
    /// A pair rather than a model id, for [`crate::docmodel::ObjectId`]'s
    /// reason: the file numbered this, not us. It is what
    /// `annots::Comment::object` reports, sent back verbatim.
    pub object: (u32, u16),
    /// The page it is on, by [`PageView::id`] --- never a position.
    pub page: u64,
    /// What the comment now says.
    pub body: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<crate::comment_text::Style>,
    /// When the reader typed it, in PDF date form.
    ///
    /// The writer's form, which no panel should show. `shown` beside it is the
    /// reader's.
    pub made: String,
    /// The same moment as `YYYY-MM-DD HH:MM`, or `None` if it would not parse.
    ///
    /// **Built by `annots::parse_date`, which is the same function the scan
    /// uses**, because the panel puts this date in the same byline as the date
    /// of a comment nobody has edited. Two formatters would show one row in a
    /// different shape from the row above it.
    ///
    /// `None` cannot happen for a date this application generated, and it is an
    /// `Option` anyway rather than an `expect`: the alternative to no date is a
    /// wrong one, and `annots.rs` already takes that posture for the file's own.
    pub shown: Option<String>,
}

/// One comment **out of the file** a reader has deleted, as the backend reports
/// it.
///
/// **Two fields where [`NoteEditView`] has five, and every absent one is absent
/// because a deleted comment has no body.** There is nothing to show, nothing to
/// date, and nothing a panel puts in a byline; what the frontend needs is the
/// identity, so a row it read from `annots.rs` can be crossed out or dropped, and
/// the page, so a row on a deleted page goes with it.
///
/// **Deliberately not a [`NoteEditView`] with an empty body**, which was the
/// smaller-looking arrangement. An empty body is a real edit --- a reader can
/// clear a comment's text and keep the comment --- so the two would be
/// indistinguishable in the one place it matters, and a writer told to blank a
/// comment would be told the same thing as a writer told to remove one.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct DiscardView {
    /// The annotation object, as `[number, generation]`.
    pub object: (u32, u16),
    /// The page it was on, by [`PageView::id`] --- never a position.
    pub page: u64,
}

/// What a reader has changed about one form field the file already has.
///
/// The whole of the change so far, so the window can draw the field where it
/// now is and under its new name without replaying anything.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct FieldEditView {
    /// The widget annotation, as `[number, generation]`.
    pub object: (u32, u16),
    /// The page it is on, by [`PageView::id`].
    pub page: u64,
    /// Its new rectangle, `[left, top, right, bottom]` in display space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rect: Option<[f32; 4]>,
    /// The field's new name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The widget is to be taken out of the document.
    pub removed: bool,
    /// The field's properties, each part that is changed.
    #[serde(skip_serializing_if = "crate::formedit::Props::is_empty")]
    pub props: crate::formedit::Props,
    /// The value a radio button now gives its group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// What a reader asks to change about one field of the file. Each part that
/// is absent is left as it is, including as an earlier change left it.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
pub struct FieldPatch {
    /// Baseline pages with widgets of a separately addressed terminal field.
    #[serde(default)]
    pub field_pages: Vec<u32>,
    /// A new rectangle, `[left, top, right, bottom]` in display space.
    #[serde(default)]
    pub rect: Option<[f32; 4]>,
    /// A new name.
    #[serde(default)]
    pub name: Option<String>,
    /// Take the widget out, or with `false` put it back.
    #[serde(default)]
    pub removed: Option<bool>,
    /// The field's properties, each part to change.
    #[serde(default)]
    pub props: crate::formedit::Props,
    /// The value a radio button gives its group.
    #[serde(default)]
    pub value: Option<String>,
}

/// One widget and what to change about it, for a change to several at once.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct FieldTarget {
    /// The widget annotation.
    pub object: (u32, u16),
    /// The page it is on, by [`PageView::id`].
    pub page: u64,
    /// What to change.
    pub patch: FieldPatch,
}

/// What the frontend asks for when a reader makes a mark.
///
/// A struct rather than a parameter list, and not only because clippy counts to
/// seven: **`made` is deliberately not in here.** The timestamp is the
/// application's, taken from its own clock at the moment the command arrives, so
/// a caller cannot choose what a mark claims about when it was made.
#[derive(Clone, Debug, Deserialize)]
pub struct NewMark {
    /// Which kind of mark this is.
    ///
    /// Chosen by the frontend, unlike `made`: a reader picks Highlight or
    /// Underline and there is nothing for the application to decide. The set is
    /// closed by the type, so an unknown name is a deserialisation error at the
    /// boundary rather than a mark written as something else.
    pub kind: MarkKind,
    /// The page, by the identity a state reply gave it.
    pub page: u64,
    /// Four numbers per rectangle --- left, top, right, bottom --- in display
    /// space.
    ///
    /// **Empty for ink**, whose rectangle nobody sends: it is
    /// [`Stroke::bounds`] of the strokes, computed here so that the frontend and
    /// the model cannot disagree about where a drawing is. A sender that
    /// supplied one anyway would be describing the same fact twice, and the
    /// copy that is wrong is the one that never gets looked at.
    pub quads: Vec<f32>,
    /// One entry per stroke, each `x y x y ...` in display space.
    ///
    /// **Flat pairs rather than a list of `{x, y}` objects**, matching `quads`
    /// above and for the same reason: a freehand line is hundreds of points, and
    /// a JSON object per point is an order of magnitude more bytes over the IPC
    /// boundary for a shape that is entirely positional.
    ///
    /// Defaulted so that every existing sender --- which is every mark that is
    /// not ink --- keeps working unchanged, and so that a missing field is an
    /// empty list rather than a deserialisation failure the reader would see as
    /// "the highlight did nothing".
    #[serde(default)]
    pub strokes: Vec<Vec<f32>>,
    /// Which standard stamp this is, for [`MarkKind::Stamp`] and nothing else.
    ///
    /// Defaulted for [`NewMark::strokes`]'s reason: every sender that predates
    /// stamps keeps working, and a missing field is `None` rather than a
    /// deserialisation failure a reader would see as the command doing nothing.
    /// The model refuses the two ways this can disagree with `kind`.
    #[serde(default)]
    pub stamp: Option<StampName>,
    /// Which kind of form field, for [`MarkKind::Field`] and nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<crate::formfields::Placed>,
    /// Normalized signature pixels, shared by journal snapshots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<std::sync::Arc<signature::Image>>,
    /// The comment this one answers, as `[number, generation]`, when it is a
    /// reply.
    ///
    /// **The object rather than a comment id**, for the reason
    /// [`Edits::rewrite`] takes one: a scan position is a place in one reading
    /// of one file and does not survive a save, and the object is the only name
    /// the file and the model agree on.
    ///
    /// Defaulted for [`NewMark::stamp`]'s reason: every existing sender keeps
    /// working, and a missing field is an ordinary note rather than a
    /// deserialisation failure a reader would see as the command doing nothing.
    /// The model refuses the one way this can disagree with `kind`.
    #[serde(default)]
    pub reply_to: Option<(u32, u16)>,
    /// Red, green and blue in 0..=1.
    pub color: [f32; 3],
    /// How thick the ink is, in points.
    ///
    /// Defaulted for [`NewMark::stamp`]'s reason and with one addition: every
    /// sender that predates the nib keeps working, a missing field is
    /// [`INK_WIDTH`] rather than a deserialisation failure --- and, unlike the
    /// fields above, a missing one here is not the absence of a thing but the
    /// presence of the default, so `Option` would make every reader of it write
    /// the same `unwrap_or` twice.
    #[serde(default = "default_nib")]
    pub width: f64,
    pub author: String,
    pub note: crate::comment_text::Body,
}

/// [`INK_WIDTH`], for serde's `default` on [`NewMark::width`].
fn default_nib() -> f64 {
    INK_WIDTH
}

/// A nib width from the wire, brought into the range [`Mark::width`] promises.
///
/// **The fourth door, and it opens onto the same content stream as the other
/// three.** `channel` clamps a colour, [`Edits::displace`] refuses a non-finite
/// offset and the geometry check above refuses a non-finite point, all because
/// `1e40` is valid JSON, is `INFINITY` by the time it is here, and is `inf`
/// when `save.rs` writes it with `format!`. This number reaches
/// `format!("{width} w")` in exactly that way, so it needs exactly that guard.
///
/// Clamped rather than refused, which is `channel`'s choice rather than
/// [`Edits::displace`]'s, and the reason is what the number means. An offset and
/// a point say *where* a mark is, and a mark silently moved is not the mark the
/// reader drew; a width says how heavy it is, and a line a quarter point off
/// what was asked for is still the line, still where it was drawn, and still
/// what the reader will recognise. A non-finite value has no clamped meaning ---
/// `f64::NAN.clamp(a, b)` is `NaN` --- so it becomes [`INK_WIDTH`], which is the
/// only total answer and is also what a caller sending nothing at all gets.
fn nib(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(NIB_MIN, NIB_MAX)
    } else {
        INK_WIDTH
    }
}

/// The gesture a command belongs to, as the frontend sends it.
///
/// **Zero is the wire's way of saying *no gesture***, and every command but the
/// eraser's sends it. One spelling rather than an omitted field with a default:
/// a caller that forgot would then be indistinguishable from one that meant
/// "this stands alone", and the two want different diagnoses the day a gesture
/// stops grouping.
///
/// The fourth door of its kind in this file, and the narrowest: nothing is
/// looked up by this number and no table is keyed by it. What it buys is that
/// the model's [`SweepId`] cannot be zero, so *belongs to a gesture* and *is
/// gesture number nothing* are not the same value.
/// The most marks one arrangement moves. Nothing selects this many by hand; it
/// bounds what a webview can ask of one call.
pub const MAX_ARRANGED: usize = 1000;

/// One mark and the rectangle an arrangement gives it, `[left, top, right,
/// bottom]` in display space as a mark's quads are.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Placement {
    /// The mark's id.
    pub mark: u64,
    /// Its new rectangle.
    pub rect: [f32; 4],
}

fn quad_of(rect: [f32; 4]) -> Quad {
    Quad {
        left: rect[0],
        top: rect[1],
        right: rect[2],
        bottom: rect[3],
    }
}

/// Refuses a rectangle smaller than a form field of this mark's kind may be.
///
/// `formfields::place` would refuse it at the save, and a reader is better
/// told while the field is still in their hand. A mark that is not a field
/// has no such floor.
fn field_fits(model: &Doc, id: MarkId, rect: [f32; 4]) -> Result<(), String> {
    if let Some(placed) = model.field_of(id) {
        check_field_rect(
            placed,
            model.note_of(id),
            quad_of(rect),
            placed.page_unit.unwrap_or(1.0),
        )?;
    }
    Ok(())
}

fn check_field_rect(
    placed: &crate::formfields::Placed,
    name: &str,
    quad: Quad,
    unit: f64,
) -> Result<(), String> {
    let width = f64::from(quad.right - quad.left);
    let height = f64::from(quad.bottom - quad.top);
    placed.check_size(name, width, height, unit)?;
    if let Some(why) = placed.default_problem(name, width * unit, height * unit) {
        return Err(why);
    }
    Ok(())
}

fn gesture(value: u64) -> Option<SweepId> {
    NonZeroU64::new(value)
}

/// One colour channel from the wire, brought into the range `Mark` promises.
///
/// **`Mark::color` is documented as "in 0..=1" and nothing made it so**, which
/// mattered more than it sounds: JSON has no `NaN` or `Infinity` literals, so
/// serde refuses those, but `1e40` is perfectly good JSON and becomes
/// `f32::INFINITY` on the way into an `f32`. `save.rs` writes each channel with
/// `format!`, and `format!("{}", f32::INFINITY)` is `inf` --- three letters in
/// the middle of a content stream, which is a syntax error. tpdf would have
/// written a file no reader can parse and signed its name to it.
///
/// Clamped rather than refused. A colour a fraction outside the range is what a
/// slider produces and is not an error; every PDF reader clamps `/C` anyway, so
/// refusing would be stricter than the format. A non-finite value has no
/// clamped meaning at all --- `f32::NAN.clamp(0.0, 1.0)` is `NaN` --- so it
/// becomes zero, which is the only total answer.
fn channel(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The whole edit state of one document, as one reply.
///
/// Sent whole rather than as a delta on every edit. A delta is smaller and was
/// not taken: the frontend would then hold a state built by applying its own
/// copy of the rules, which is the second implementation `docmodel`'s undo note
/// rejects for exactly the same reason. This way the frontend holds a cache of
/// an answer, and the only way for it to be wrong is to be stale.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct EditState {
    /// Pending text bodies identify which rendered pages and character caches
    /// changed --- each with the file its page number belongs to, since a page
    /// inserted from another document is numbered in *that* file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_edits: Vec<textedit::Edit>,
    /// Pending form answers, shared by all widgets of each field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<forms::Change>,
    /// The live pages, in reading order.
    pub pages: Vec<PageView>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Every mark the reader has made, in page order.
    ///
    /// Whole rather than per page, for the reason the note above this struct
    /// gives: the frontend holds a cache of one answer, and a per-page reply
    /// would have it stitching several together with rules of its own.
    pub marks: Vec<MarkView>,
    /// Every region the reader has marked for removal, in page order.
    ///
    /// **A second list rather than more entries in `marks`**, and the whole of
    /// the reason is where each one goes: `marks` is what a save writes and this
    /// is what an apply destroys. See [`RedactionView`].
    ///
    /// Whole rather than per page, for `marks`' reason.
    pub redactions: Vec<RedactionView>,
    /// Every comment out of the file the reader has rewritten, in page order.
    ///
    /// A third list rather than more entries in `marks`, for `redactions`'
    /// reason applied the other way round: those two are things the reader made,
    /// and this is a change to something that was already in the document. A
    /// writer that walked one list would have to ask of every entry which of the
    /// three it was.
    ///
    /// Empty for every document nobody has edited a foreign comment in, which is
    /// almost all of them.
    pub notes: Vec<NoteEditView>,
    /// Every comment out of the file the reader has deleted, in page order.
    ///
    /// A fourth list rather than a flag on `notes`, for [`DiscardView`]'s
    /// reason: a comment can be rewritten *and* deleted, so the two are not
    /// alternatives, and an empty body already means something else.
    ///
    /// The panel uses it to cross a row out. It cannot simply drop the row,
    /// because the rows come from `annots.rs`'s scan of the file, which is
    /// re-read on every open and knows nothing about what a reader has deleted.
    pub discards: Vec<DiscardView>,
    /// The fields of the file a reader has moved, renamed or removed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldEditView>,
    /// Whether anything differs from the file on disk.
    ///
    /// Read from the journal cursor rather than by comparing the working
    /// document against the baseline: a rotate-and-rotate-back leaves an
    /// identical document and *is* an unsaved change to a reader who did it, and
    /// more to the point a comparison would report "clean" for a journal that a
    /// save has not written.
    pub dirty: bool,
    /// Whether the reader has asked for the form's fields to be tabbed
    /// through in reading order, which the next save writes.
    pub tab_order: bool,
    /// Where each other file's pages are drawn from: the render handle the file
    /// is open under, by the id [`PageSource::Imported`] names it with.
    ///
    /// **A list beside `pages` rather than a field on each [`PageView`]**, because
    /// a `PageView` is also what a save plan carries across the worker boundary,
    /// and a render handle means nothing to a worker. The frontend joins the two
    /// once, on arrival (`withSources` in `pages.ts`), and every tile, text and
    /// search request for an imported page then names this handle and the page
    /// of *that* file.
    ///
    /// Empty --- and absent on the wire --- for every document nobody has
    /// imported into, which is almost all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceView>,
}

/// What [`Edits::import`] answers: the new state, and a handle nothing needs.
#[derive(Debug)]
#[must_use = "a spare handle is a worker pool nobody else will close"]
pub struct Imported {
    /// The state after the import, with the file's handle in `sources`.
    pub state: EditState,
    /// The handle the caller opened, when the document already held one for
    /// the same file. The caller releases it.
    pub spare: Option<u32>,
}

/// One other file, and the render handle its pages are drawn from.
///
/// Field names are the Rust identifiers, for [`PageView`]'s reason.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct SourceView {
    /// The model's id for the file, as [`PageSource::Imported`] carries it.
    pub source: u32,
    /// The render service's handle for the same file: what a tile request for
    /// one of its pages names as `doc`.
    ///
    /// **Not a document the reader opened**, and nothing on the frontend may
    /// close it: it is released with the document that imported it.
    pub doc: u32,
}

type ReleaseSource = Box<dyn Fn(u32) + Send + Sync>;

/// Every open document's edit model.
///
/// A short-lived `Mutex` protects the journal. State reads walk the page model;
/// tiles copy only bounded pending text changes and never wait for a fingerprint.
/// The frontend composes page turns from the state reply it already has.
#[derive(Clone, Default)]
pub struct Edits {
    docs: Arc<Mutex<HashMap<u32, Open>>>,
    webview_generation: Arc<Mutex<u64>>,
    release_source: Arc<OnceLock<ReleaseSource>>,
    /// The last id [`Edits::prepare_import`] issued, across every document.
    ///
    /// Across documents rather than per document so that an id cannot be
    /// right for a document it was not issued to: a per-document counter would
    /// start every document at the same number, so an id alone could not say
    /// which one it was issued for.
    last_pending: Arc<std::sync::atomic::AtomicU64>,
}

/// Runs the fingerprint, and answers `None` rather than unwinding.
///
/// **The cell has exactly one writer, so a panic before it writes is a hang.**
/// `opened_as` is `OnceLock::wait`, and the waiter is every later `plan()` and
/// every save for that document --- so a panic anywhere in the hashing thread
/// does not lose a fingerprint, it blocks the reader's next save for the life of
/// the session, with no message and nothing to see. `Fingerprint::of` handles
/// its own errors and is not expected to panic; the point is that "not expected
/// to" is the whole guarantee, and the cost of not relying on it is one call.
///
/// `None` is the same answer a fingerprint that could not be taken produces, and
/// callers already treat it as a refusal --- *"could not look"*, never *"looked,
/// and it was fine"*. So the failure stays fail-closed rather than becoming a
/// wait.
///
/// Its own function so a test can hand it a closure that panics. Inside the
/// thread there is nothing a test could make go wrong.
fn answered(take: impl FnOnce() -> Option<Fingerprint>) -> Option<Fingerprint> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(take)) {
        Ok(taken) => taken,
        Err(_) => {
            diag::note("[WARN] fingerprinting a document panicked, so Save is refused for it");
            None
        }
    }
}

impl Edits {
    pub(crate) fn release_abandoned_sources_with(
        &self,
        release: impl Fn(u32) + Send + Sync + 'static,
    ) {
        assert!(self.release_source.set(Box::new(release)).is_ok());
    }

    fn after_edit(&self, open: &mut Open) -> EditState {
        if let Some(release) = self.release_source.get() {
            open.sources.retain(|id, handle| {
                let keep = open.model.source(*id).is_some();
                if !keep {
                    release(*handle);
                }
                keep
            });
        }
        reply(open)
    }

    /// Pending text bodies for one open document, each naming the file its
    /// page number belongs to. This never waits for a file fingerprint.
    pub fn text_changes(&self, doc: u32) -> Vec<textedit::Edit> {
        self.docs
            .lock()
            .expect("edits lock")
            .get(&doc)
            .map(|open| open.model.text_changes())
            .unwrap_or_default()
    }

    /// The replacements addressed in the document open under the **render
    /// handle** `handle`, ready to be applied to its own bytes.
    ///
    /// **Two kinds of handle answer here, and that is the point.** One names a
    /// document the reader opened, whose model is in this table; the other
    /// names a file that document imported from, which is a document of the
    /// render service with no model of its own (`Open::sources`). Everything
    /// that renders, extracts or searches an imported page names the second
    /// kind --- `pages.ts`'s `addressOf` is where that is decided --- so a
    /// lookup that only knew the first would draw every inserted page without
    /// the reader's own edit on it, and nothing would say so.
    ///
    /// The answer is bare [`crate::textedit::Change`]s, because the caller has
    /// the document in hand and every page number here is a page of it. A
    /// source handle belongs to at most one open document: a second tab
    /// importing the same file opens it again (`page_import_prepare`), so
    /// there is no second model to ask.
    pub fn render_changes(&self, handle: u32) -> Vec<textedit::Change> {
        let docs = self.docs.lock().expect("edits lock");
        if let Some(open) = docs.get(&handle) {
            return open
                .model
                .text_changes()
                .into_iter()
                .filter(|edit| edit.source.is_none())
                .map(|edit| edit.change)
                .collect();
        }
        for open in docs.values() {
            let Some((&file, _)) = open.sources.iter().find(|(_, &held)| held == handle) else {
                continue;
            };
            return open
                .model
                .text_changes()
                .into_iter()
                .filter(|edit| edit.source == Some(file.get()))
                .map(|edit| edit.change)
                .collect();
        }
        Vec::new()
    }

    /// The pending changes to the fields of the document open under the
    /// render handle `handle`, for drawing its pages before a save.
    ///
    /// Only a document the reader opened answers: a field is changed in the
    /// file it is in, and a file pages were inserted from has no fields that
    /// this model changes. Every change is given, also one on a page that has
    /// been deleted since: the view is the opened file with all its pages, and
    /// which of them are shown is the viewer's business.
    pub fn render_fields(&self, handle: u32) -> Vec<crate::formedit::FieldEdit> {
        let docs = self.docs.lock().expect("edits lock");
        docs.get(&handle)
            .map(|open| field_edits(open.model.field_changes()))
            .unwrap_or_default()
    }

    /// Starts a model for a freshly opened document.
    ///
    /// Replaces any model already under that handle, so that a handle given
    /// out twice could not apply one document's journal to another.
    ///
    /// No handle is given out twice today: both backends number a document by
    /// its place in a list that only grows (`render.rs`'s `docs.len()`, and
    /// the same in `workers.rs`'s `Engine::open`), and a closed document
    /// leaves its place empty. This said the opposite until 2026-10-09. The
    /// frontend's view ids depend on the list growing, since a first view is
    /// numbered by its handle: a backend that reused a number would give two
    /// tabs one id.
    ///
    /// **On Windows the fingerprint starts here**, and the deferral described in
    /// [`Edits::open_deferred`] applies only where the worker maps the file.
    /// There a document is a copy taken at open (`worker_shm::Shm::section`,
    /// issue #7), so other programs can rewrite the file while it is open. A
    /// hash deferred to the first edit would then be of the *new* file while
    /// the reader looks at the old one: the watch would find the file
    /// unchanged and say nothing, and a save would replay the reader's edits
    /// onto a document they never saw. Starting it now leaves milliseconds
    /// between the copy and the hash instead of minutes, and costs no disk
    /// read of its own, since the copy has just read the whole file into the
    /// cache.
    pub fn open(&self, doc: u32, pages: u32, source: Option<Opened>) {
        self.open_deferred(doc, pages, source);
        if crate::worker_shm::DOCUMENTS_ARE_COPIED {
            self.wake(doc);
        }
    }

    /// [`Edits::open`] without starting the fingerprint on any platform.
    ///
    /// What `open` does on unix, and what the tests of the deferral open
    /// through, so they test the wake on every platform rather than only
    /// where `open` defers.
    fn open_deferred(&self, doc: u32, pages: u32, source: Option<Opened>) {
        let opened_as: Arc<OnceLock<Option<Fingerprint>>> = Arc::new(OnceLock::new());
        // **Recorded, not started.** Hashing reads the whole file --- 452 ms cold
        // on the 337 MB scan fixture --- and starting it here put that read on
        // the wire while the first page was still being drawn, competing for the
        // same disk with the render the reader is waiting for. Nothing needs the
        // answer until a save or a print, and both of those are minutes away and
        // about to read the file anyway.
        //
        // So it starts at the first thing that says the reader is present: any
        // edit command, or a read of the fingerprint itself. See [`Edits::wake`],
        // and note that the deferral changes nothing about the *guarantee* --- a
        // save still blocks on the cell, and the handle it hashes is still the
        // one the document was opened through.
        //
        // What the deferral needs in return is the stamp from before anything
        // read the file, which `Opened::new` took. A hash that finds the file
        // moved since then is refused rather than recorded (see `wake`).
        let to_hash = source;
        let stamp = to_hash.as_ref().and_then(|opened| opened.stamp.clone());
        match &to_hash {
            // A handle to hash later, so the cell stays unset until `wake`.
            Some(_) => {}
            // No file to fingerprint: settle immediately rather than leaving a
            // reader of the cell waiting for a hash that will never be started.
            None => {
                let _ = opened_as.set(None);
            }
        }
        self.docs.lock().expect("edits lock").insert(
            doc,
            Open {
                model: Doc::open(pages),
                opened_as,
                to_hash,
                stamp,
                moved: Arc::default(),
                sources: HashMap::new(),
                pending: None,
            },
        );
    }

    /// Starts the fingerprint if it has not been started, and returns at once.
    ///
    /// **Called by every entry point that touches a document rather than by one
    /// of them**, which is the point: a trigger bound to a single caller covers
    /// that caller, and `docs/TRAPS.md` records exactly that shape. `edits.rs`
    /// has no chokepoint --- individual mutators take the lock themselves ---
    /// so the coverage is asserted instead, by a test that drives each of them
    /// against a fresh document and reads [`Edits::hashing_started`].
    ///
    /// Idempotent by construction: the handle is `take`n, so the second call
    /// finds nothing and spawns nothing.
    fn wake(&self, doc: u32) {
        // Taken under the lock and spawned outside it. A thread spawn is
        // microseconds and this lock is held by every edit command, which is the
        // same reason `pending` waits outside it.
        let taken = self
            .docs
            .lock()
            .expect("edits lock")
            .get_mut(&doc)
            .and_then(|open| {
                open.to_hash
                    .take()
                    .map(|opened| (opened, Arc::clone(&open.opened_as), Arc::clone(&open.moved)))
            });
        let Some((opened, cell, moved)) = taken else {
            return;
        };
        // Detached on purpose: nothing joins it, and the only reader blocks on
        // the cell rather than on the thread. A handle would have to be stored,
        // kept alive across a close, and reasoned about when a document is
        // dropped mid-hash.
        std::thread::spawn(move || {
            let taken = answered(|| {
                match Fingerprint::of_open(&opened.file, &opened.what) {
                    // Changed between the open and the end of the hash, so the
                    // hash is of bytes the reader never saw: recording it would
                    // let the watch call the file unchanged and a save replay
                    // the edits onto it. Refused, and marked as a change.
                    Ok(_) if opened.moved() => {
                        moved.store(true, std::sync::atomic::Ordering::SeqCst);
                        diag::note(&format!(
                            "[WARN] {} changed on disk before it was fingerprinted, so Save is \
                             refused for it until it is reopened",
                            opened.what.display()
                        ));
                        None
                    }
                    Ok(print) => Some(print),
                    Err(why) => {
                        // Through `diag` rather than `eprintln!`, which is the
                        // difference between a line the reader can send us and
                        // one that goes nowhere: a process started from Explorer
                        // or the Dock has no stderr, and this is the line that
                        // explains a refusal the reader *does* see --- Save is
                        // off for this document for the rest of the session and
                        // nothing else says why. The sink is a `OnceLock`, so
                        // this is safe from a detached thread.
                        diag::note(&format!(
                            "[WARN] {} could not be fingerprinted, so Save is refused for it: {why}",
                            opened.what.display()
                        ));
                        None
                    }
                }
            });
            // A failed `set` means the document was closed and reopened under
            // the same handle while this ran. The new open has its own cell, so
            // there is nothing to correct.
            let _ = cell.set(taken);
        });
    }

    /// Whether this document's fingerprint has been started.
    ///
    /// **An accounting observable**, and it exists because deferring the hash
    /// has no other symptom: a hash started at open and one started at the first
    /// edit produce the same fingerprint and refuse the same saves, and differ
    /// only by a whole-file read happening while the first page is being drawn.
    /// `None` for a document with no model. Read by this module's own tests.
    #[must_use]
    pub fn hashing_started(&self, doc: u32) -> Option<bool> {
        self.docs
            .lock()
            .expect("edits lock")
            .get(&doc)
            .map(|open| open.to_hash.is_none())
    }

    /// Whether the reopened render handle contains the filled output of an in-place redaction.
    pub(crate) fn matches_output(&self, doc: u32, digest: [u8; 32]) -> bool {
        self.opened_as(doc)
            .flatten()
            .is_some_and(|opened| opened.digest == digest)
    }

    /// The file's length and modification time when this document was opened.
    ///
    /// **Does not start the fingerprint**, which is the reason it exists beside
    /// [`Edits::opened_as`]: the watch asks this every second from the moment a
    /// document opens, and a wake here would put the whole-file read back on the
    /// open path. `None` for a document with no model or no file.
    #[must_use]
    pub fn stamp_at_open(&self, doc: u32) -> Option<String> {
        self.docs
            .lock()
            .expect("edits lock")
            .get(&doc)
            .and_then(|open| open.stamp.clone())
    }

    /// What the file looked like when this document was opened.
    ///
    /// `None` for a document with no model, and `Some(None)` for one whose
    /// fingerprint could not be taken --- which a save must treat as a refusal
    /// rather than as permission. The two are different facts and collapsing
    /// them is how "could not look" becomes "looked, and it was fine".
    #[must_use]
    pub fn opened_as(&self, doc: u32) -> Option<Option<Fingerprint>> {
        let pending = self.pending(doc)?;
        // Waited on with no lock held --- see `pending`.
        Some(pending.wait().clone())
    }

    /// Whether `path` now holds different bytes than the document was opened
    /// with, for the watch (`commands::document::document_differs`).
    ///
    /// Waits for the fingerprint, starting it if nothing has. `None` when it
    /// cannot tell: no document, no fingerprint, or a file that cannot be read
    /// at the moment --- except that a fingerprint refused because the file
    /// changed before it was taken is a change, and answers `Some(true)`.
    #[must_use]
    pub fn file_differs(&self, doc: u32, path: &std::path::Path) -> Option<bool> {
        match self.opened_as(doc)? {
            Some(was) => was.same_bytes_as(path).map(|same| !same),
            None => self.moved_before_fingerprint(doc).then_some(true),
        }
    }

    /// Whether the file changed on disk before its fingerprint was taken.
    ///
    /// The one case where [`Edits::opened_as`]'s `Some(None)` is known to mean
    /// "changed" rather than "could not look". Only meaningful after
    /// `opened_as` has returned, since the hash sets it before the cell.
    #[must_use]
    pub fn moved_before_fingerprint(&self, doc: u32) -> bool {
        self.docs
            .lock()
            .expect("edits lock")
            .get(&doc)
            .is_some_and(|open| open.moved.load(std::sync::atomic::Ordering::SeqCst))
    }

    /// The cell holding a document's fingerprint, without waiting for it.
    ///
    /// Separated so that every caller waits **outside** the `docs` mutex. Waiting
    /// inside it would hold the lock for as long as the hash takes --- 452 ms on
    /// the 337 MB fixture --- and block every other edit command on the file
    /// being read, which is the shape of a hang rather than of a slow save.
    fn pending(&self, doc: u32) -> Option<Arc<OnceLock<Option<Fingerprint>>>> {
        // The last trigger, and the one that cannot be forgotten: whatever else
        // happened to this document, a caller asking for the fingerprint is
        // about to wait for it.
        self.wake(doc);
        self.docs
            .lock()
            .expect("edits lock")
            .get(&doc)
            .map(|open| Arc::clone(&open.opened_as))
    }

    /// Drops a document's model, and answers the render handles it held for
    /// other files. Silent, and empty, if there is none.
    ///
    /// **The handles come back rather than being released here**, because this
    /// layer does not touch the render service --- `close_document` does, and it
    /// closes every one of these before the document itself. A caller that drops
    /// the answer leaks a sandboxed worker pool per file the reader imported,
    /// which is why the result is `#[must_use]`.
    #[must_use = "the handles are the other files' worker pools, and only the caller can close them"]
    pub fn close(&self, doc: u32) -> Vec<u32> {
        let Some(open) = self.docs.lock().expect("edits lock").remove(&doc) else {
            return Vec::new();
        };
        let mut held: Vec<u32> = open.sources.into_values().collect();
        // An import still waiting for its pages is a pool like the others, and
        // this is the only place it would otherwise be forgotten.
        held.extend(open.pending.map(|pending| pending.handle));
        held.sort_unstable();
        held
    }

    pub(crate) fn webview_generation(&self) -> u64 {
        *self.webview_generation.lock().expect("webview generation")
    }

    /// Check and publish under the same lock as the reload sweep. A late open
    /// from an old page drops its guard, closing the worker.
    pub(crate) fn register_webview_open(
        &self,
        generation: u64,
        held: crate::imports::Held<impl FnOnce(u32)>,
        pages: u32,
        source: Option<Opened>,
    ) -> bool {
        let current = self.webview_generation.lock().expect("webview generation");
        if *current != generation {
            return false;
        }
        self.open(held.id(), pages, source);
        let _ = held.keep();
        true
    }

    /// Detach exactly the previous webview's handles, including pending imports.
    /// Closes can finish asynchronously without sweeping a newer view's workers.
    pub(crate) fn release_webview(&self) -> (usize, Vec<u32>) {
        let mut generation = self.webview_generation.lock().expect("webview generation");
        *generation += 1;
        let mut docs = self.docs.lock().expect("edits lock");
        let count = docs.len();
        let mut handles = Vec::new();
        for (doc, open) in docs.drain() {
            handles.push(doc);
            handles.extend(open.sources.into_values());
            handles.extend(open.pending.map(|pending| pending.handle));
        }
        (count, handles)
    }

    /// Clear every open edit model and return the count.
    pub fn release_all(&self) -> usize {
        self.release_webview().0
    }

    /// Whether `doc` names an open document.
    ///
    /// For a command that is about to do something expensive for one --- open a
    /// second file in a worker pool --- and would rather refuse first than start
    /// the pool only to release it.
    pub fn is_open(&self, doc: u32) -> bool {
        self.docs.lock().expect("edits lock").contains_key(&doc)
    }

    /// How many documents have a model, for tests and diagnostics.
    pub fn len(&self) -> usize {
        self.docs.lock().expect("edits lock").len()
    }

    /// Whether no document has a model.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The current state of one document.
    ///
    /// # Errors
    ///
    /// The handle names no open document.
    pub fn state(&self, doc: u32) -> Result<EditState, String> {
        // **Deliberately does not `wake`.** The frontend asks for the state as
        // soon as a document opens, so waking here would put the whole-file read
        // back exactly where the deferral took it from --- and looking at a
        // document is not editing one. Every method that *changes* the model
        // wakes; this one reads.
        let docs = self.docs.lock().expect("edits lock");
        let open = docs.get(&doc).ok_or_else(|| unknown(doc))?;
        Ok(reply(open))
    }

    /// Metafile export reads the saved page, so it must never run while an
    /// unsaved cover, including a pending redaction, is visible on screen.
    #[cfg(any(windows, test))]
    pub(crate) fn require_saved_page_copy(&self, doc: u32) -> Result<(), String> {
        let docs = self.docs.lock().expect("edits lock");
        let open = docs.get(&doc).ok_or_else(|| unknown(doc))?;
        if open.model.depth().0 != 0 {
            return Err(said!(
                "Save your changes before copying this page for PowerPoint."
            ));
        }
        Ok(())
    }

    /// Turns one page, addressed by identity.
    ///
    /// # Errors
    ///
    /// The handle names no open document, or the model refuses --- an id that
    /// never existed and an id that was deleted are different diagnoses and are
    /// reported as such.
    pub fn rotate(&self, doc: u32, page: u64, turns: i8) -> Result<EditState, String> {
        self.command(
            doc,
            Command::Rotate {
                page: PageId::from_raw(page),
                turns,
            },
        )
    }

    /// Sets or clears one page's visible box, addressed by identity.
    ///
    /// `to` is `[llx, lly, urx, ury]` in the page's own space, y upwards, or
    /// `None` to put the file's own box back. Absolute rather than relative for
    /// the reason [`PageView::crop`] gives.
    ///
    /// **Nothing is written to the file here**, and the separation is worth
    /// stating because two different mechanisms carry this number. What the
    /// reader *sees* comes from PDFium being handed the box on every request
    /// (`RawDocument::page_cropped`); what they *save* comes from `save.rs`
    /// writing `/CropBox` out of the plan. Neither reads the other, so a check
    /// that the two agree is a real check rather than a tautology.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the id names no page or a deleted one;
    /// or the rectangle encloses no area, which includes any corner that is not
    /// a number --- see `docmodel::Rect::is_proper`.
    pub fn crop(&self, doc: u32, page: u64, to: Option<[f64; 4]>) -> Result<EditState, String> {
        self.command(
            doc,
            Command::Crop {
                page: PageId::from_raw(page),
                to: to.map(|r| Rect {
                    llx: r[0],
                    lly: r[1],
                    urx: r[2],
                    ury: r[3],
                }),
            },
        )
    }

    /// Removes one page from the working document, addressed by identity.
    ///
    /// The page is gone from the reply's `pages`, and its id is a tombstone: a
    /// later command naming it is [`Refusal::PageDeleted`] rather than
    /// [`Refusal::NoSuchPage`], which is the distinction a stale frontend needs.
    /// Undo puts it back, at its old position and with its own rotation, because
    /// undo is replay --- see `docmodel`'s note on why that is not an inverse.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the id names no page or a deleted one;
    /// or it is the last page, since a document with no pages is not a document.
    pub fn delete(&self, doc: u32, page: u64) -> Result<EditState, String> {
        self.command(
            doc,
            Command::Delete {
                page: PageId::from_raw(page),
            },
        )
    }

    /// Moves one page so that it sits immediately after `after`, or first when
    /// `after` is `None`.
    ///
    /// **A neighbour rather than a destination index**, which is the same
    /// argument as addressing the page by identity: an index names a position in
    /// an order that a command in flight may already have changed, and the page
    /// would land next to whatever moved into it. The frontend does the
    /// arithmetic, because it is the side that holds the order --- see
    /// `pages.ts`.
    ///
    /// # Errors
    ///
    /// The handle names no open document; either id names no page or a deleted
    /// one; or the anchor is the page itself, which describes no move.
    pub fn move_page(&self, doc: u32, page: u64, after: Option<u64>) -> Result<EditState, String> {
        self.command(
            doc,
            Command::Move {
                page: PageId::from_raw(page),
                after: after.map(PageId::from_raw),
            },
        )
    }

    /// Reverses the order of every page in one step, so one undo takes it back.
    ///
    /// Takes no page, unlike [`move_page`](Edits::move_page): the reversal is
    /// of whatever order the model holds when the command arrives, so there is
    /// no frontend order for it to be out of step with.
    ///
    /// # Errors
    ///
    /// The handle names no open document, or the document has one page.
    pub fn reverse(&self, doc: u32) -> Result<EditState, String> {
        self.command(doc, Command::Reverse)
    }

    /// Puts a new blank page immediately after `after`, or first when `after` is
    /// `None`.
    ///
    /// **A neighbour rather than a destination index**, which is
    /// [`move_page`](Edits::move_page)'s argument word for word and holds here
    /// for the same reason. The frontend does the arithmetic, because it is the
    /// side that holds the order.
    ///
    /// `size` is `[width, height]` in points, and it is the caller's rather than
    /// a default of this layer's: a blank page a reader inserts should be the
    /// size of the page they are looking at, and that number is in the render
    /// path, not in the model. A layout constant here would be an A4 that is
    /// wrong for every US document.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the size is not two finite positive
    /// numbers; or the anchor names no page or a deleted one.
    pub fn insert(
        &self,
        doc: u32,
        after: Option<u64>,
        size: [f64; 2],
    ) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        // **Here rather than in the model**, for the reason the mark path checks
        // its coordinates here: a non-finite number is a sender defect, and the
        // model's own refusal is about a size that encloses no area --- which
        // `NaN` also fails, so the two overlap and neither is redundant. This one
        // can say which number was wrong.
        if let Some(bad) = size.iter().find(|v| !v.is_finite()) {
            return Err(said!("a page cannot be {bad} points"));
        }
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .insert(
                after.map(PageId::from_raw),
                Size {
                    width: size[0],
                    height: size[1],
                },
            )
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Puts pages of a second file immediately after `after`, or first when
    /// `after` is `None`, and records the render handle they are drawn from.
    ///
    /// [`insert`](Edits::insert)'s counterpart. The caller has opened the file
    /// in the render service --- `handle` is that document --- and read its
    /// fingerprint and page count, which is what `source` carries; the model
    /// refuses everything about the selection.
    ///
    /// **The answer's `spare` is a handle the caller must release**, and it is
    /// `Some` exactly when the model already had this file: the same path with
    /// the same bytes reuses its [`crate::docmodel::SourceId`], the pages already
    /// on screen are drawn through the handle recorded the first time, and a
    /// second pool for one file would be a leak with a page count. The first
    /// handle is kept rather than replaced because it is in use.
    ///
    /// # Errors
    ///
    /// The handle names no open document, or anything [`Doc::import`] refuses.
    /// Either way nothing is recorded, and `handle` is still the caller's to
    /// release.
    pub fn import(
        &self,
        doc: u32,
        after: Option<u64>,
        source: crate::docmodel::SourceFile,
        pages: Vec<u32>,
        handle: u32,
    ) -> Result<Imported, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let placed = open
            .model
            .import(after.map(PageId::from_raw), source, pages)
            .map_err(describe)?;
        // Read back off the page the model placed rather than looked up by the
        // record, which is the model's answer to "which file is this" --- the
        // same question it answered when it decided to reuse an id.
        let file = placed
            .first()
            .and_then(|&id| open.model.working().page(id))
            .and_then(|page| match page.source {
                PageSource::Imported { source, .. } => Some(source),
                PageSource::Baseline(_) | PageSource::Blank(_) => None,
            })
            .expect("an import that succeeded placed a page of the file");
        let spare = match open.sources.get(&file) {
            Some(_) => Some(handle),
            None => {
                open.sources.insert(file, handle);
                None
            }
        };
        Ok(Imported {
            state: self.after_edit(open),
            spare,
        })
    }

    /// Holds a file the reader chose, opened and checked, until they say which
    /// of its pages to insert.
    ///
    /// **The handle is this layer's from the moment this answers `Ok`**, which
    /// is when the caller stops owning it; before that, and on a refusal, it is
    /// still the caller's to release. The answer's `replaced` is the handle of
    /// an import this document was already waiting on, and the caller releases
    /// that one too --- see [`Open::pending`] for why there is only one.
    ///
    /// # Errors
    ///
    /// The handle names no open document.
    pub fn prepare_import(
        &self,
        doc: u32,
        source: crate::docmodel::SourceFile,
        handle: u32,
    ) -> Result<Prepared, String> {
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let id = self
            .last_pending
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        let replaced = open
            .pending
            .replace(PendingImport { id, handle, source })
            .map(|previous| previous.handle);
        Ok(Prepared {
            pending: id,
            replaced,
        })
    }

    /// Places the pages `pages` of the file `pending` names, after `after`,
    /// and ends the wait for it.
    ///
    /// **The waiting import is taken before the model is asked**, so a refusal
    /// cannot leave it behind: from the take on, the handle is held by an
    /// [`imports::Held`](crate::imports::Held) that releases it through
    /// `release` unless the model records it. So every answer but a stale id
    /// ends the pending import --- placed, or released --- and the webview has
    /// nothing to clean up after a commit.
    ///
    /// `release` is a closure for [`Held`](crate::imports::Held)'s reason: the
    /// rule is testable without a render service. It is also what releases a
    /// `spare`, when the document already held this file.
    ///
    /// # Errors
    ///
    /// The handle names no open document; `pending` is not the import this
    /// document is waiting on, which is left waiting; or anything [`Doc::import`]
    /// refuses, which releases the file.
    pub fn commit_import(
        &self,
        doc: u32,
        pending: u64,
        after: Option<u64>,
        pages: Vec<u32>,
        release: impl FnOnce(u32) + Clone,
    ) -> Result<EditState, String> {
        let taken = {
            let mut docs = self.docs.lock().expect("edits lock");
            let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
            if open.pending.as_ref().map(|waiting| waiting.id) != Some(pending) {
                return Err(said!(
                    "the file chosen for that insert is no longer open ({pending})"
                ));
            }
            open.pending
                .take()
                .expect("the id matched a waiting import")
        };
        let held = imports::Held::new(taken.handle, release.clone());
        let imported = self.import(doc, after, taken.source, pages, held.id())?;
        let kept = held.keep();
        if let Some(spare) = imported.spare {
            debug_assert_eq!(spare, kept);
            release(spare);
        }
        Ok(imported.state)
    }

    /// Ends the wait for `pending` without placing anything, answering the
    /// handle to release.
    ///
    /// `None` when the document is not waiting on that id --- it was placed,
    /// replaced, cancelled or closed already --- so a cancel that arrives late
    /// releases nothing twice and never ends a newer import.
    #[must_use = "the handle is the other file's worker pool, and only the caller can close it"]
    pub fn cancel_import(&self, doc: u32, pending: u64) -> Option<u32> {
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc)?;
        if open.pending.as_ref().map(|waiting| waiting.id) != Some(pending) {
            return None;
        }
        open.pending.take().map(|waiting| waiting.handle)
    }

    /// Puts a highlight on a page, over the rectangles the reader dragged across.
    ///
    /// `quads` are flat --- four numbers per rectangle, `left, top, right,
    /// bottom` --- in the display space the frontend already holds every glyph
    /// box in. **They are stored as given and mapped into the page's own space
    /// only at the moment of writing**, by `save.rs`, which is where the crop
    /// box and `/Rotate` that define the mapping are in hand. Two consequences
    /// worth stating: the overlay draws exactly what the model holds, with no
    /// conversion between the reader's drag and what they see; and a mark made
    /// on a page whose geometry cannot be read is refused by the writer rather
    /// than silently placed.
    ///
    /// `made` is the timestamp in PDF date form. It is passed in rather than
    /// taken from a clock here for the reason `docmodel` gives: a model with a
    /// clock in it needs the clock frozen to be tested.
    ///
    /// # Errors
    ///
    /// The handle names no open document; `quads` is not a multiple of four; a
    /// stroke has an odd number of numbers; any coordinate is not finite; the
    /// note is longer than [`crate::textbox::MAX_NOTE_CHARS`]; the mark covers
    /// no area; or the page does not exist or was deleted.
    pub fn annotate(&self, doc: u32, want: NewMark, made: String) -> Result<EditState, String> {
        self.annotate_in(doc, want, made, 0)
    }

    /// [`annotate`](Edits::annotate) as part of a gesture: the marks made
    /// under one `sweep` that is not nought are one step of undo, which is
    /// what makes several copies of a duplication one edit.
    ///
    /// # Errors
    ///
    /// Whatever [`annotate`](Edits::annotate) refuses.
    pub fn annotate_in(
        &self,
        doc: u32,
        want: NewMark,
        made: String,
        sweep: u64,
    ) -> Result<EditState, String> {
        self.annotate_at_scale(doc, want, made, sweep, 1.0)
    }

    pub(crate) fn annotate_at_scale(
        &self,
        doc: u32,
        want: NewMark,
        made: String,
        sweep: u64,
        unit: f64,
    ) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        Self::add_mark(&mut open.model, want, made, sweep, unit)?;
        Ok(self.after_edit(open))
    }

    /// Validate and place the entire paste before replacing the document's journal.
    pub(crate) fn paste_marks(
        &self,
        doc: u32,
        marks: Vec<NewMark>,
        made: String,
        sweep: u64,
        unit: f64,
    ) -> Result<EditState, String> {
        self.edit_mark_batch(doc, marks.len(), |model| {
            for mark in marks {
                let scale = if mark.kind.has_strokes() || mark.kind == MarkKind::TextBox {
                    unit
                } else {
                    1.0
                };
                Self::add_mark(model, mark, made.clone(), sweep, scale)?;
            }
            Ok(())
        })
    }

    pub(crate) fn cut_marks(
        &self,
        doc: u32,
        marks: Vec<u64>,
        sweep: u64,
    ) -> Result<EditState, String> {
        self.edit_mark_batch(doc, marks.len(), |model| {
            for id in marks {
                model
                    .apply_in(
                        Command::Unannotate {
                            mark: MarkId::from_raw(id),
                        },
                        gesture(sweep),
                    )
                    .map_err(describe)?;
            }
            Ok(())
        })
    }

    fn edit_mark_batch(
        &self,
        doc: u32,
        count: usize,
        edit: impl FnOnce(&mut Doc) -> Result<(), String>,
    ) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        if count > 1 {
            let mut staged = open.model.clone();
            edit(&mut staged)?;
            open.model = staged;
        } else {
            // A single model command already validates before changing the journal.
            edit(&mut open.model)?;
        }
        Ok(self.after_edit(open))
    }

    fn add_mark(
        model: &mut Doc,
        mut want: NewMark,
        made: String,
        sweep: u64,
        unit: f64,
    ) -> Result<(), String> {
        if want.quads.len() % 4 != 0 {
            return Err(said!(
                "a mark is four numbers per rectangle, and this has {count}",
                count = want.quads.len()
            ));
        }
        // Same shape as the quads above and the same reason for checking it
        // here: a ragged list is a sender defect, and chunking it silently would
        // drop the last point of a stroke rather than say so.
        if let Some(ragged) = want.strokes.iter().find(|s| s.len() % 2 != 0) {
            return Err(said!(
                "a stroke is two numbers per point, and one of these has {count}",
                count = ragged.len()
            ));
        }
        // The third door, and it was the one left open. `channel` clamps a
        // colour and [`displace`](Edits::displace) refuses a non-finite offset
        // --- its doc comment is where the reasoning is written out --- while a
        // mark's own geometry, which is the number that actually reaches
        // `/Rect`, `/QuadPoints` and `/InkList`, was taken as sent. `1e40` is
        // valid JSON and is `f32::INFINITY` by the time it is here;
        // `Quad::covers_area` excludes `NaN` and not infinities, so the model
        // accepts it; and `save.rs` writes it with `format!`, which spells it
        // `inf` in the middle of a content stream. On an append the read-back
        // parse fails and the write is cut back, so the reader loses the save
        // and keeps the file; on a rewrite `verify_before_commit` compares
        // fingerprints and cannot see it, so the malformed file is renamed over
        // the document. Refused rather than clamped for `displace`'s reason: a
        // mark silently moved somewhere else is not the mark the reader drew.
        if let Some(bad) = want
            .quads
            .iter()
            .chain(want.strokes.iter().flatten())
            .find(|v| !v.is_finite())
        {
            return Err(said!("a mark cannot have a corner at {bad}"));
        }
        if let Some(image) = &want.image {
            if want.kind == MarkKind::Picture && !image.valid_picture() {
                return Err(said!("The picture is empty, invalid or too large"));
            }
            if want.kind != MarkKind::Picture && !image.valid() {
                return Err(said!("The signature image is empty, invalid or too large"));
            }
        }
        too_long(&want.note)?;
        want.note.validate()?;
        if want.kind == MarkKind::TextBox {
            textbox::check_body(&want.note)?;
        }
        let strokes: Vec<Stroke> = want
            .strokes
            .iter()
            .map(|flat| Stroke {
                points: flat
                    .chunks_exact(2)
                    .map(|p| Point { x: p[0], y: p[1] })
                    .collect(),
            })
            .collect();
        let mut quads: Vec<Quad> = want
            .quads
            .chunks_exact(4)
            .map(|q| Quad {
                left: q[0],
                top: q[1],
                right: q[2],
                bottom: q[3],
            })
            .collect();
        // Derive the annotation rectangle from the stroked path and its chosen nib.
        if !unit.is_finite() || unit <= 0.0 {
            return Err(said!("the page has an invalid user unit"));
        }
        let width = nib(want.width) / unit;
        if want.kind.has_strokes() {
            quads = want
                .kind
                .stroke_bounds(&strokes, width, unit)
                .into_iter()
                .collect();
        }

        // A field's name, and its choices when it is a dropdown: checked
        // while the reader is placing it and not at the save.
        if let (MarkKind::Field, Some(placed)) = (want.kind, &mut want.field) {
            placed.page_unit = (unit != 1.0).then_some(unit);
            if let Some(why) = field_name_problem(model, &want.note, placed, None) {
                return Err(why);
            }
            if let Some(why) = placed.problem(&want.note) {
                return Err(why);
            }
            for &quad in &quads {
                check_field_rect(placed, &want.note, quad, unit)?;
            }
        }
        model
            .annotate_in(
                Mark {
                    text_unit: unit,
                    kind: want.kind,
                    page: PageId::from_raw(want.page),
                    quads,
                    strokes,
                    stamp: want.stamp,
                    field: want.field,
                    image: want.image,
                    reply_to: want
                        .reply_to
                        .map(|(number, generation)| ObjectId::new(number, generation)),
                    color: want.color.map(channel),
                    width,
                    author: want.author,
                    made,
                },
                want.note,
                gesture(sweep),
            )
            .map_err(describe)?;
        Ok(())
    }

    /// Takes one mark off the page it is on, addressed by identity.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the id names no mark, or one that has
    /// already been removed --- two diagnoses, for the reason
    /// [`delete`](Edits::delete) keeps two.
    pub fn unannotate(&self, doc: u32, mark: u64, sweep: u64) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        self.command_in(
            doc,
            Command::Unannotate {
                mark: MarkId::from_raw(mark),
            },
            gesture(sweep),
        )
    }

    /// Marks a region of a page for removal.
    ///
    /// **Nothing is destroyed here.** This is `docs/PLAN.md` §6 step 1: the
    /// region joins the review list and the overlay draws it, and the document
    /// is untouched until step 3 applies it. Undo takes it back off, which is
    /// what makes step 2 a review rather than a formality.
    ///
    /// Not routed through [`command`](Edits::command) --- like
    /// [`annotate`](Edits::annotate), it allocates an id, and an id a caller
    /// chose is an id two redactions can share.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the rectangle holds a corner that is
    /// not finite; or the model refuses --- the page not existing, having been
    /// deleted, or the region covering no area.
    pub fn redact(&self, doc: u32, page: u64, area: [f32; 4]) -> Result<EditState, String> {
        self.redact_many(doc, &[(page, area)])
    }

    /// Validate the whole batch before appending anything to the journal.
    pub fn redact_many(&self, doc: u32, regions: &[(u64, [f32; 4])]) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let mut checked = Vec::with_capacity(regions.len());
        for &(page, area) in regions {
            if let Some(bad) = area.iter().find(|v| !v.is_finite()) {
                return Err(said!("a redaction cannot have a corner at {bad}"));
            }
            let region = Redaction {
                page: PageId::from_raw(page),
                area: Quad {
                    left: area[0],
                    top: area[1],
                    right: area[2],
                    bottom: area[3],
                },
            };
            checked.push(region);
        }
        open.model.redact_batch(checked).map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Takes a pending redaction back off its page, addressed by identity.
    ///
    /// # Errors
    ///
    /// The handle names no open document, or the model refuses --- an id that
    /// never existed and one already removed are different diagnoses and are
    /// reported as such.
    pub fn unredact(&self, doc: u32, redaction: u64) -> Result<EditState, String> {
        self.command(
            doc,
            Command::Unredact {
                redaction: RedactionId::from_raw(redaction),
            },
        )
    }

    /// Rubs strokes out of a drawing, addressed by identity and by position.
    ///
    /// **Positions rather than points**, because the frontend is deciding *which*
    /// strokes the eraser touched and the backend owns *what they are*: sending
    /// the survivors back would let a stale or wrong frontend rewrite a drawing's
    /// geometry through a command whose name says it only removes.
    ///
    /// **One call per drawing, and the gesture is what joins them.** A reader
    /// sweeps an eraser across four strokes of one drawing and lets go; that is
    /// one call. A sweep across four *drawings* is four calls, because the
    /// backend owns what each drawing is made of and a command names one mark.
    /// `sweep` is what makes the four one undo: entries carrying the same
    /// gesture are crossed together.
    ///
    /// ⚠ **This comment said the gesture was one call until 2026-08-30**, and so
    /// did three others in three files. It was true of a sweep that crossed one
    /// drawing, which is the sweep anyone writing a test reaches for, and false
    /// of every wider one --- so a reader who rubbed out five drawings pressed
    /// undo five times. The frontend hides the doomed strokes while the drag is
    /// live and sends the lists on release, exactly as drawing accumulates and
    /// commits on Enter.
    ///
    /// **Erasing everything removes the mark**, rather than leaving a drawing of
    /// nothing behind: `Doc::reink` refuses an empty result and this is the
    /// layer that knows the gesture meant "get rid of it". A reader who rubs out
    /// the last stroke of a drawing and presses undo gets the whole drawing
    /// back, because `Unannotate` is one command too.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the id names no mark, or one already
    /// removed; the mark is not a drawing; a position names no stroke.
    pub fn erase(
        &self,
        doc: u32,
        mark: u64,
        remove: Vec<usize>,
        sweep: u64,
    ) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        let id = MarkId::from_raw(mark);
        let held = model.strokes_of(id).len();
        // Refused rather than ignored: a position past the end means the sender
        // is looking at a drawing this is not, and quietly erasing the strokes
        // it *did* name would act on half a stale gesture.
        if let Some(past) = remove.iter().find(|&&at| at >= held) {
            return Err(said!(
                "stroke {past} of a drawing that has {held}, so this gesture was aimed at something else"
            ));
        }
        let keep: Vec<Stroke> = model
            .strokes_of(id)
            .iter()
            .enumerate()
            .filter(|(at, _)| !remove.contains(at))
            .map(|(_, stroke)| stroke.clone())
            .collect();
        let joins = gesture(sweep);
        if keep.iter().any(Stroke::is_drawable) {
            model.reink_in(id, keep, joins).map_err(describe)?;
        } else {
            model
                .apply_in(Command::Unannotate { mark: id }, joins)
                .map_err(describe)?;
        }
        Ok(self.after_edit(open))
    }

    /// Replaces what one mark says, addressed by identity.
    ///
    /// Not routed through [`command`](Edits::command) like the other four, and
    /// the reason is the same one [`annotate`](Edits::annotate) has: the command
    /// carries an id that only the model may issue --- here the note's --- so
    /// what crosses this boundary is the text, and the [`Command`] is built on
    /// the far side of the lock.
    ///
    /// **A text box refuses text none of its fonts can write**, which no other
    /// kind does, because for every other kind the note is metadata: an unwritable
    /// character in a highlight's note goes into `/Contents` as UTF-16 and is
    /// read back perfectly. A text box's note is drawn on the page, in Helvetica
    /// or in the bundled fonts (`textbox::check_body`), and what a font has no
    /// glyph for it draws as something else.
    ///
    /// Refusing is the unfriendly answer and the honest one. The alternative is
    /// to write what can be encoded and substitute the rest, which looks correct
    /// in tpdf --- the overlay draws with a system font that has the glyphs --- and
    /// is wrong in every reader that opens the file, including this one after a
    /// reopen. A reader told "no" can paste it into a comment instead; a reader
    /// not told loses the words silently.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the id names no mark, or one that has
    /// already been removed; the note is longer than
    /// [`crate::textbox::MAX_NOTE_CHARS`]; the mark is a text box and the note
    /// holds a character neither Helvetica nor the bundled fonts can set.
    pub fn renote(
        &self,
        doc: u32,
        mark: u64,
        note: crate::comment_text::Body,
    ) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        // Before the lock, because it needs nothing from the model and the lock
        // is what a long note makes expensive to hold.
        too_long(&note)?;
        note.validate()?;
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        let id = MarkId::from_raw(mark);
        // Read before the write, and only for the kind it applies to. A mark
        // that does not exist falls through to `model.renote`, which is the one
        // place that answers "that mark has already been removed" -- deciding it
        // here as well would be a second copy of that message.
        if model.mark(id).is_some_and(|m| m.kind == MarkKind::TextBox) {
            textbox::check_body(&note)?;
        }
        // A field's note is its name, so a rename is held to what a name is.
        if let Some(placed) = model.field_of(id).cloned() {
            if let Some(why) = field_name_problem(model, &note, &placed, Some(id)) {
                return Err(why);
            }
        }
        model.renote(id, note).map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Replaces what a comment out of the file says, addressed by its object.
    ///
    /// [`renote`](Edits::renote)'s counterpart for an annotation the reader did
    /// not make. Three things about it are not that method's, and each is a
    /// consequence of the subject belonging to the file:
    ///
    /// - **The object comes in from outside**, as `annots::Comment::object`
    ///   reported it. Nothing on this side can check it names an annotation ---
    ///   the model has never parsed the document --- so the check that matters
    ///   is `save::set_note`'s, in the worker, against the bytes. The one
    ///   thing refused here is object **0**, which is the head of the free list
    ///   and can never be an indirect object at all: a plan naming it is a
    ///   defect on this side rather than a file that changed.
    /// - **The page comes in beside it**, by the identity a state reply gave it,
    ///   and is what a deleted page checks against. See
    ///   [`Command::Rewrite`](crate::docmodel::Command::Rewrite).
    /// - **There is no text-box check.** That one is about a note tpdf *draws*,
    ///   in a font it chose; this body goes into `/Contents` as UTF-16 if it has
    ///   to, and whatever draws it is the file's own appearance stream.
    ///
    /// `made` is the timestamp in PDF date form, taken from the application's
    /// clock at the moment the command arrives --- [`annotate`](Edits::annotate)'s
    /// arrangement, and for its reason.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the object number is zero; the body is
    /// longer than [`crate::textbox::MAX_NOTE_CHARS`]; the page does not exist
    /// or was deleted.
    pub fn rewrite(
        &self,
        doc: u32,
        object: (u32, u16),
        page: u64,
        body: crate::comment_text::Body,
        made: String,
    ) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        if object.0 == 0 {
            return Err(said!("that comment has no object to write over"));
        }
        // Before the lock, for `renote`'s reason.
        too_long(&body)?;
        body.validate()?;
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .rewrite(
                ObjectId::new(object.0, object.1),
                PageId::from_raw(page),
                body,
                made,
            )
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Takes a comment out of the file off the page it is on.
    ///
    /// [`rewrite`](Edits::rewrite)'s counterpart, and it keeps that method's
    /// refusal of object 0 for the same reason: `annots::Comment::object` reports
    /// `(0, 0)` for a comment it could not name, and a plan carrying that would
    /// tell the writer to look for an object no document has.
    ///
    /// **Nothing about the file is checked here**, which is `rewrite`'s note: the
    /// object being an annotation, and being present at all, are the writer's
    /// refusals, because they are the ones a reader can act on.
    ///
    /// ⚠ **This is the one edit command that forces a full rewrite.** An
    /// incremental save only adds objects, so a deletion cannot be an append ---
    /// see [`Plan::is_appendable`]. A reader deleting a comment on a very large
    /// document therefore waits for the rewrite rather than the append, and that
    /// is a property of what they asked for rather than a shortcoming here.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the object is 0; the page does not
    /// exist or was deleted.
    pub fn discard(&self, doc: u32, object: (u32, u16), page: u64) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        if object.0 == 0 {
            return Err(said!("that comment has no object to remove"));
        }
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .discard(ObjectId::new(object.0, object.1), PageId::from_raw(page))
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Replaces what one mark is drawn in, addressed by identity.
    ///
    /// [`renote`](Edits::renote)'s shape exactly, and not routed through
    /// [`command`](Edits::command) for its reason: the [`Command`] carries an id
    /// only the model may issue, so what crosses this boundary is the colour.
    ///
    /// **Clamped here**, by the same [`channel`] a new mark's colour goes
    /// through --- this is the second door into `/C` and it has to be the same
    /// door. Without it a sender could put `1e40` in a content stream through a
    /// command whose name says it only changes an appearance.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the id names no mark, or one that has
    /// already been removed.
    pub fn recolor(&self, doc: u32, mark: u64, color: [f32; 3]) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .recolor(MarkId::from_raw(mark), color.map(channel))
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Asks for every page's form fields to be listed in reading order by the
    /// next save, as one undoable edit.
    ///
    /// # Errors
    ///
    /// The handle names no open document, or the order is already asked for.
    pub fn order_tabs(&self, doc: u32) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        if open.model.tab_order() {
            return Err(said!(
                "the fields are already to be tabbed through in reading order"
            ));
        }
        open.model.apply(Command::TabOrder).map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Changes the properties of a form field placed in this session, as one
    /// undoable edit. Each part of `props` that is absent is left as it is;
    /// an empty tooltip takes the tooltip off and a limit of nought takes the
    /// limit off, as for a field of the file.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the mark is not a live form field;
    /// nothing is changed; or the field would have a property its kind does
    /// not, choices that cannot be a list, or a tooltip or limit out of range.
    pub fn refit(
        &self,
        doc: u32,
        mark: u64,
        props: crate::formedit::Props,
    ) -> Result<EditState, String> {
        self.refit_at_scale(doc, mark, props, 1.0)
    }

    /// Changes a placed field, validating its default against its physical dimensions.
    pub fn refit_at_scale(
        &self,
        doc: u32,
        mark: u64,
        props: crate::formedit::Props,
        unit: f64,
    ) -> Result<EditState, String> {
        if !unit.is_finite() || unit <= 0.0 {
            return Err(said!("the page has an invalid user unit"));
        }
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        let id = MarkId::from_raw(mark);
        let mut placed = model
            .field_of(id)
            .cloned()
            .ok_or_else(|| said!("that is not a form field placed in this document"))?;
        let was = placed.clone();
        if let Some(tooltip) = props.tooltip {
            placed.tooltip = tooltip;
        }
        placed.required = props.required.unwrap_or(placed.required);
        placed.read_only = props.read_only.unwrap_or(placed.read_only);
        if let Some(most) = props.max_length {
            placed.max_length = (most > 0).then_some(most);
        }
        placed.align = props.align.unwrap_or(placed.align);
        if let Some(options) = props.options {
            placed.options = options;
        }
        if let Some(size) = props.text_size {
            placed.text_size = (size != 0.0).then_some(size);
        }
        if let Some(default) = props.default_value {
            placed.default_value = default;
        }
        if placed == was {
            return Err(said!("that changes nothing about the field"));
        }
        if let Some(why) = placed.problem("this field") {
            return Err(why);
        }
        // A default value has to be drawn in the rectangle the field has.
        if let Some(quad) = model.quads_of(id).first() {
            let (width, height) = (
                f64::from(quad.right - quad.left),
                f64::from(quad.bottom - quad.top),
            );
            if let Some(why) = placed.default_problem("this field", width * unit, height * unit) {
                return Err(why);
            }
        }
        // A radio button given a new value must not take a sibling's.
        let name = model.note_of(id).to_string();
        if let Some(why) = field_name_problem(model, &name, &placed, Some(id)) {
            return Err(why);
        }
        model.refit(id, placed).map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Moves one mark by an offset, addressed by identity.
    ///
    /// [`recolor`](Edits::recolor)'s shape, and its caveat too: what crosses the
    /// boundary is the offset, because the [`Command`] carries an id only the
    /// model may issue.
    ///
    /// **Refused rather than substituted when the offset is not finite**, which
    /// is where this parts company with [`channel`] above. JSON has no `NaN`
    /// literal, so serde refuses that --- but `1e40` is perfectly good JSON and
    /// arrives as `f32::INFINITY`, and `save.rs` writes a rectangle with
    /// `format!`, which spells that `inf`: three letters in the middle of a
    /// `/Rect`. A colour has a total answer for the nonsense case, since zero is
    /// a colour; an offset does not, because "do not move" is indistinguishable
    /// to the reader from a drag that silently failed. No pointer can produce
    /// one, so a sender that does is broken and is told so.
    ///
    /// The clamp that keeps a mark on its page is not here, for the reason
    /// [`Doc::displace`] gives: the page's size in points is the renderer's
    /// answer and neither this layer nor the model holds it.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the offset is not finite; the id names
    /// no mark, or one that has already been removed.
    pub fn displace(&self, doc: u32, mark: u64, dx: f32, dy: f32) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        if !dx.is_finite() || !dy.is_finite() {
            return Err(said!("a mark cannot be moved by ({dx}, {dy})"));
        }
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .displace(MarkId::from_raw(mark), dx, dy)
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Changes a signature's width in page points as one undoable edit.
    /// Gives a box, an ellipse, a text box or a form field a new rectangle,
    /// `[left, top, right, bottom]` in display space as a mark's quads are.
    ///
    /// # Errors
    ///
    /// The model's refusals, and a form field made smaller than a field of its
    /// kind may be: `formfields::place` would refuse it at the save, and a
    /// reader is better told while they are still holding the corner.
    pub fn reshape(&self, doc: u32, mark: u64, rect: [f32; 4]) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        let id = MarkId::from_raw(mark);
        field_fits(model, id, rect)?;
        model.reshape(id, quad_of(rect)).map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Gives several placed rectangles new rectangles as one edit: what
    /// aligning, distributing or matching the size of a selection comes to.
    ///
    /// `sweep` names the gesture, as the eraser's does, and must not be zero:
    /// it is what makes one press of undo put every mark back. **All or
    /// none**: every placement is checked before the first is made, so a
    /// refusal leaves the document as it was.
    ///
    /// # Errors
    ///
    /// No placement, more than [`MAX_ARRANGED`], a mark named twice, a zero
    /// `sweep`, and everything [`reshape`](Self::reshape) refuses, for any one
    /// of them.
    pub fn arrange(
        &self,
        doc: u32,
        moves: Vec<Placement>,
        sweep: u64,
    ) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        if moves.is_empty() {
            return Err(said!("nothing was selected to arrange"));
        }
        if moves.len() > MAX_ARRANGED {
            return Err(said!(
                "{count} marks is more than the {MAX_ARRANGED} one arrangement moves",
                count = moves.len()
            ));
        }
        let Some(joins) = gesture(sweep) else {
            return Err(said!(
                "an arrangement is one gesture and this one has no name"
            ));
        };
        let mut seen: Vec<u64> = Vec::with_capacity(moves.len());
        for placement in &moves {
            if seen.contains(&placement.mark) {
                return Err(said!("mark {mark} is placed twice", mark = placement.mark));
            }
            seen.push(placement.mark);
            let id = MarkId::from_raw(placement.mark);
            field_fits(model, id, placement.rect)?;
            model
                .can_reshape(id, quad_of(placement.rect))
                .map_err(describe)?;
        }
        for placement in &moves {
            model
                .reshape_in(
                    MarkId::from_raw(placement.mark),
                    quad_of(placement.rect),
                    Some(joins),
                )
                .map_err(describe)?;
        }
        Ok(self.after_edit(open))
    }

    pub fn resize_signature(&self, doc: u32, mark: u64, width: f32) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .resize_signature(MarkId::from_raw(mark), width)
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// A picture's pixels, which [`MarkView::picture`] leaves out.
    ///
    /// Any picture the model issued, whether or not it is on a page now: the
    /// overlay asks for a mark the moment it sees its id, and an undo can bring
    /// back one whose pixels it has dropped. Shared, not copied, until the
    /// command turns them into the reply's bytes.
    pub fn picture_pixels(
        &self,
        doc: u32,
        mark: u64,
    ) -> Result<std::sync::Arc<signature::Image>, String> {
        let docs = self.docs.lock().expect("edits lock");
        let open = docs.get(&doc).ok_or_else(|| unknown(doc))?;
        open.model
            .mark(MarkId::from_raw(mark))
            .filter(|m| m.kind == MarkKind::Picture)
            .and_then(|m| m.image.clone())
            .ok_or_else(|| said!("mark {mark} is not a picture"))
    }

    /// Applies a command and returns the state it produced.
    fn command(&self, doc: u32, cmd: Command) -> Result<EditState, String> {
        self.command_in(doc, cmd, None)
    }

    /// [`command`](Edits::command)'s twin, for a command that belongs to a gesture.
    fn command_in(
        &self,
        doc: u32,
        cmd: Command,
        sweep: Option<SweepId>,
    ) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        //
        // **The only wake for the five methods that delegate here**, and it was
        // not, until a mutation said so: `rotate`, `crop`, `delete`, `move_page`
        // and `unredact` each carried one of their own as well, so deleting this
        // one changed nothing and the test could not tell which mechanism it was
        // reading. Two mechanisms for one rule make both of them unfalsifiable
        // --- `docs/TRAPS.md` has the entry. The methods that lock for
        // themselves still wake for themselves, because for them there is no
        // chokepoint to put it in.
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model.apply_in(cmd, sweep).map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Record a worker-validated text replacement; no parser runs here.
    pub fn replace_text(
        &self,
        doc: u32,
        page: u64,
        change: textedit::Change,
    ) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .replace_text(PageId::from_raw(page), change)
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Records what one find-and-replace changed, and answers for each change
    /// whether the model took it. `sweep` names the gesture that makes them one
    /// press of undo.
    ///
    /// A change the model refuses leaves the others standing: each is a line of
    /// its own, already checked by a worker, and the reader is told which were
    /// not replaced.
    ///
    /// # Errors
    ///
    /// The document is gone.
    #[allow(clippy::type_complexity)]
    pub fn replace_texts(
        &self,
        doc: u32,
        changes: Vec<(u64, textedit::Change)>,
        sweep: u64,
    ) -> Result<(EditState, Vec<Result<(), String>>), String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        let taken = changes
            .into_iter()
            .map(|(page, change)| {
                model
                    .replace_text_in(PageId::from_raw(page), change, gesture(sweep))
                    .map_err(describe)
            })
            .collect();
        Ok((self.after_edit(open), taken))
    }

    /// Journals an answer already checked against a worker's field description.
    pub fn fill(
        &self,
        doc: u32,
        object: (u32, u16),
        value: forms::Value,
    ) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model
            .fill(ObjectId::new(object.0, object.1), value)
            .map_err(describe)?;
        Ok(self.after_edit(open))
    }

    /// Changes form fields the file already has: moves or resizes a widget,
    /// renames a field, removes a widget or puts one back. One target is one
    /// undoable edit; several are one too, when `sweep` names the gesture.
    ///
    /// **All or none**: every target is checked before the first is recorded.
    /// What is checked here is what can be without reading the file: that a
    /// rectangle covers something and a name is one a field may have. That the
    /// widget exists, fits its page and keeps a name no other field has is the
    /// save's to refuse, in `formedit::apply`, and the window asks the scanned
    /// form first so that a reader is told while the field is in their hand.
    ///
    /// # Errors
    ///
    /// No target, more than [`MAX_ARRANGED`], a widget named twice, several
    /// targets with no gesture, a patch that changes nothing, a rectangle that
    /// is not finite or covers nothing, a name `formfields::name_problem`
    /// refuses, and a page that is gone or is not the opened file's.
    pub fn refield(
        &self,
        doc: u32,
        targets: Vec<FieldTarget>,
        sweep: u64,
    ) -> Result<EditState, String> {
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        if targets.is_empty() {
            return Err(said!("no field was named to change"));
        }
        if targets.len() > MAX_ARRANGED {
            return Err(said!(
                "{count} fields is more than the {MAX_ARRANGED} one change moves",
                count = targets.len()
            ));
        }
        let joins = gesture(sweep);
        if targets.len() > 1 && joins.is_none() {
            return Err(said!(
                "a change to several fields is one gesture and this one has no name"
            ));
        }
        let mut changes: Vec<(ObjectId, PageId, FieldChange)> = Vec::with_capacity(targets.len());
        for target in &targets {
            if target.object.0 == 0 {
                return Err(said!("that field has no object to change"));
            }
            let object = ObjectId::new(target.object.0, target.object.1);
            if changes.iter().any(|(other, _, _)| *other == object) {
                return Err(said!("a form field is changed twice"));
            }
            let patch = &target.patch;
            if patch.rect.is_none()
                && patch.name.is_none()
                && patch.removed.is_none()
                && patch.props.is_empty()
                && patch.value.is_none()
            {
                return Err(said!("that changes nothing about the field"));
            }
            let mut change = model.field_change_of(object).cloned().unwrap_or_default();
            if !patch.field_pages.is_empty() {
                if patch.field_pages.len() > 4096
                    || patch.field_pages.iter().any(|n| *n >= model.baseline())
                    || patch.rect.is_some()
                    || patch.removed.is_some()
                    || patch.value.is_some()
                {
                    return Err(said!("Invalid widget pages for a shared field change"));
                }
                change.field_pages.clone_from(&patch.field_pages);
            }
            if let Some(rect) = patch.rect {
                if !rect.iter().all(|v| v.is_finite()) || rect[2] <= rect[0] || rect[3] <= rect[1] {
                    return Err(said!("that rectangle covers nothing"));
                }
                change.rect = Some(quad_of(rect));
            }
            if let Some(name) = &patch.name {
                if let Some(why) = crate::formfields::name_problem(name) {
                    return Err(why);
                }
                change.name = Some(name.clone());
            }
            if let Some(removed) = patch.removed {
                change.removed = removed;
            }
            if let Some(why) = patch.props.problem("this field") {
                return Err(why);
            }
            change.props.merge(&patch.props);
            if let Some(value) = &patch.value {
                if let Some(why) = crate::formedit::button_problem("this button", value) {
                    return Err(why);
                }
                change.value = Some(value.clone());
            }
            let page = PageId::from_raw(target.page);
            // The page, asked before anything is recorded: the model checks
            // it again on the way in, and by then an earlier target is made.
            model.can_refield(page).map_err(describe)?;
            changes.push((object, page, change));
        }
        for (object, page, change) in changes {
            model
                .refield(object, page, change, joins)
                .map_err(describe)?;
        }
        Ok(self.after_edit(open))
    }

    /// Steps back one command.
    ///
    /// Returns the state either way. A reader pressing undo with nothing to undo
    /// has made no error, so this is not a refusal --- and the reply still says
    /// `can_undo: false`, which is what the frontend needs in order to stop
    /// offering it.
    ///
    /// # Errors
    ///
    /// The handle names no open document.
    pub fn undo(&self, doc: u32) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model.undo();
        Ok(self.after_edit(open))
    }

    /// Steps forward one command. Returns the state either way, as [`undo`](Edits::undo) does.
    ///
    /// # Errors
    ///
    /// The handle names no open document.
    pub fn redo(&self, doc: u32) -> Result<EditState, String> {
        // The reader is here: start the fingerprint if nothing has. See `wake`.
        self.wake(doc);
        let mut docs = self.docs.lock().expect("edits lock");
        let open = docs.get_mut(&doc).ok_or_else(|| unknown(doc))?;
        let model = &mut open.model;
        model.redo();
        Ok(self.after_edit(open))
    }

    /// What to write, or print, for one document.
    ///
    /// Carries the same pages [`state`](Edits::state) reports, so a saved file
    /// and a rendered page cannot disagree about what the reader was looking at
    /// --- two readings of one answer rather than two derivations of one rule ---
    /// and the baseline beside them, which the frontend has no use for and a
    /// writer cannot do without.
    ///
    /// # Errors
    ///
    /// The handle names no open document.
    pub fn plan(&self, doc: u32) -> Result<Plan, String> {
        // Resolved before the lock is taken. Hashing a large document takes
        // hundreds of milliseconds, and holding `docs` across that would block
        // every other edit command on the file being read --- see `Open::opened_as`
        // for the measurement and for why it is not on the open path either.
        let opened_as = self.opened_as(doc).ok_or_else(|| unknown(doc))?;
        let docs = self.docs.lock().expect("edits lock");
        let open = docs.get(&doc).ok_or_else(|| unknown(doc))?;
        let model = &open.model;
        let pages = snapshot(model).pages;
        Ok(Plan {
            text_edits: planned_text(model, &pages),
            forms: model.form_changes(),
            text_layers: Vec::new(),
            added_text: Vec::new(),
            protection: Default::default(),
            compress: Default::default(),
            new_fields: Vec::new(),
            field_edits: planned_field_edits(model, &pages),
            tab_order: model.tab_order(),
            baseline: model.baseline(),
            source_moved: open.moved.load(std::sync::atomic::Ordering::SeqCst),
            opened_as: opened_as.clone(),
            // Before `pages`, which the line below moves. Field order in a
            // struct literal is evaluation order, so this reads the borrow while
            // there is still one to read.
            marks: planned_marks(model, &pages)?,
            // Before `pages` too, and for its reason.
            notes: planned_notes(model, &pages),
            // And this one, for the same reason again.
            discards: planned_discards(model, &pages),
            sources: planned_sources(model, &pages),
            pages,
            // Empty, always. See the field.
            redactions: Vec::new(),
        })
    }

    /// The pending regions, grouped by the **baseline page** they are on.
    ///
    /// What the redact command asks a worker about: the worker addresses a page
    /// by its position in the file it has mapped, and the model addresses one by
    /// identity. This is the one translation between the two, and it is here
    /// rather than in the command because it needs the model's page order --- the
    /// same reason [`Plan::pages`] is built here.
    ///
    /// Ordered by baseline page, and within a page by the order the model
    /// reports its regions, so the ordinals a worker answers with can be zipped
    /// back onto the regions that produced them. A region on a page the reader
    /// has deleted is not here at all: `Working::all_redactions` walks the live
    /// page order, and a redaction on a page nobody is keeping removes nothing
    /// from a file that will not contain it.
    ///
    /// # Errors
    ///
    /// The handle names no open document.
    pub fn redaction_targets(&self, doc: u32) -> Result<Vec<RedactionTarget>, String> {
        let docs = self.docs.lock().expect("edits lock");
        let open = docs.get(&doc).ok_or_else(|| unknown(doc))?;
        let model = &open.model;
        let state = snapshot(model);
        let mut out: Vec<RedactionTarget> = Vec::new();
        for region in &state.redactions {
            // The page's position in the *file*, which is what a worker means by
            // a page number. A region whose page is not in the kept list is
            // skipped rather than defaulted to page 0 --- see the trap about a
            // failure path that acts hardest where it knows least.
            let Some(PageSource::Baseline(source)) = state
                .pages
                .iter()
                .find(|page| page.id == region.page)
                .map(|page| page.source)
            else {
                // A page tpdf made lands here too, and it is the same answer for
                // a second reason: it has no number in the file, and nothing on
                // it to remove. `Doc::redact` refuses a region on one, so this
                // arm is unreachable for that case rather than merely correct
                // --- see `Refusal::RedactionOnMadePage`.
                continue;
            };
            match out.iter_mut().find(|target| target.source == source) {
                Some(target) => target.regions.push(region.area),
                None => out.push(RedactionTarget {
                    source,
                    regions: vec![region.area],
                }),
            }
        }
        out.sort_by_key(|target| target.source);
        Ok(out)
    }

    /// A plan naming only the pages at `slots`, for extracting a subset.
    ///
    /// **This changes nothing.** Extract writes a second file out of the pages a
    /// reader picked; the working document, the journal and undo are untouched,
    /// which is why it is a plan rather than a command. That also settles what
    /// undo does after an extract --- whatever it was going to do before one.
    ///
    /// The slots index the *current* order, so a reader who moved a page and
    /// then extracted "pages 1 to 3" gets the three pages they can see. Taking
    /// positions rather than ids is right here for the same reason
    /// [`Command::Move`](crate::docmodel::Command::Move) takes an id and is not:
    /// this is a selection a reader typed in the vocabulary they typed it in,
    /// resolved in the same lock that reads the order, so there is no window in
    /// which it can go stale.
    ///
    /// The baseline is carried over unchanged, because it describes the *file*
    /// and not the selection. Handing `write_copy` a baseline of three for a
    /// three-page extract from a ten-page document would be a lie of exactly the
    /// shape its external-modification check exists to catch.
    ///
    /// # Errors
    ///
    /// The handle names no open document; the selection is empty; or a slot is
    /// past the end of the current order. An empty selection is refused here
    /// rather than left to `write_copy` --- it refuses an empty plan too, but a
    /// message about a plan is not a message about what the reader typed.
    pub fn plan_subset(&self, doc: u32, slots: &[u32]) -> Result<Plan, String> {
        // Resolved before the lock is taken. Hashing a large document takes
        // hundreds of milliseconds, and holding `docs` across that would block
        // every other edit command on the file being read --- see `Open::opened_as`
        // for the measurement and for why it is not on the open path either.
        let opened_as = self.opened_as(doc).ok_or_else(|| unknown(doc))?;
        let docs = self.docs.lock().expect("edits lock");
        let open = docs.get(&doc).ok_or_else(|| unknown(doc))?;
        let model = &open.model;
        let all = snapshot(model).pages;

        if slots.is_empty() {
            return Err(said!("no pages were named"));
        }
        let mut pages = Vec::with_capacity(slots.len());
        // Walked in the order given rather than sorted here, and the duplicate
        // check is a `contains` over what has been taken. The frontend already
        // sorts and deduplicates, and doing it again would make this agree with
        // its caller by construction --- so instead a slot that arrives twice,
        // or out of order, is a defect this can still report.
        let mut taken: Vec<u32> = Vec::with_capacity(slots.len());
        for &slot in slots {
            let page = all
                .get(slot as usize)
                .ok_or_else(|| said!("this document has {count} pages", count = all.len()))?;
            if taken.contains(&slot) {
                return Err(said!("page {page} was named twice", page = slot + 1));
            }
            taken.push(slot);
            pages.push(*page);
        }
        if taken.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(said!("the pages are not in document order"));
        }

        let marks = planned_marks(model, &pages)?;
        let notes = planned_notes(model, &pages);
        // **Carried into a subset, exactly as `notes` is.** A reader who deletes
        // a comment and then extracts the page it was on gets the page without
        // it; dropping the list here would put the comment back in the extracted
        // file, which reads as the deletion having silently failed.
        let discards = planned_discards(model, &pages);
        // Only the files the picked pages name: an extract that leaves every
        // imported page behind reads no second file at all.
        let sources = planned_sources(model, &pages);
        Ok(Plan {
            text_edits: planned_text(model, &pages),
            forms: model.form_changes(),
            text_layers: Vec::new(),
            added_text: Vec::new(),
            protection: Default::default(),
            compress: Default::default(),
            new_fields: Vec::new(),
            field_edits: planned_field_edits(model, &pages),
            tab_order: model.tab_order(),
            baseline: model.baseline(),
            source_moved: open.moved.load(std::sync::atomic::Ordering::SeqCst),
            opened_as: opened_as.clone(),
            pages,
            marks,
            redactions: Vec::new(),
            notes,
            discards,
            sources,
        })
    }
}

/// The marks that belong to `pages`, in page order, as the writer needs them.
///
/// Driven by `pages` rather than by the model's own order, which is what makes
/// it correct for a subset: a mark whose page was not taken is simply never
/// reached. Doing it the other way --- walking every mark and asking whether its
/// page is in the list --- would give the same answer today and would need its
/// own filter the moment a subset can repeat a page.
/// Why `name` cannot name a form field placed in this document, when it cannot.
///
/// What a name may be is `formfields::name_problem`'s. What this adds is the
/// one thing the journal knows and the file does not: the names of the other
/// fields placed and not yet saved. A name the *file's* form already has is
/// refused at the save, by `formfields::place`, which is the first point the
/// file's form and the placed fields are in one document.
///
/// A radio button is the exception to a name being one field's: the buttons
/// of a group share the group's name. What they may not share is a value.
fn field_name_problem(
    model: &Doc,
    name: &str,
    placed: &crate::formfields::Placed,
    except: Option<MarkId>,
) -> Option<String> {
    use crate::formfields::Kind;
    if let Some(why) = crate::formfields::name_problem(name) {
        return Some(why);
    }
    let others: Vec<&crate::formfields::Placed> = model
        .working()
        .all_marks()
        .into_iter()
        .filter(|(_, id)| Some(*id) != except && model.note_of(*id) == name)
        .filter_map(|(_, id)| model.field_of(id))
        .collect();
    let radio = placed.kind == Kind::Radio;
    if others
        .iter()
        .any(|other| !(radio && other.kind == Kind::Radio))
    {
        return Some(said!("`{name}`: another field placed here has this name"));
    }
    let twice = radio && others.iter().any(|other| other.options == placed.options);
    twice.then(|| {
        said!(
            "`{name}`: another button of this group has the value `{value}`",
            value = placed.options.first().map_or("", String::as_str)
        )
    })
}

fn page_numbers(pages: &[PageView]) -> HashMap<PageId, usize> {
    pages
        .iter()
        .enumerate()
        .map(|(slot, page)| (PageId::from_raw(page.id), slot + 1))
        .collect()
}

fn planned_marks(model: &Doc, pages: &[PageView]) -> Result<Vec<PlannedMark>, String> {
    let working = model.working();
    let numbers = &std::cell::LazyCell::new(|| page_numbers(pages));
    pages
        .iter()
        .enumerate()
        // **Every page, and the filter that used to be here is the reason this
        // is one line.** It dropped the pages tpdf made and carried a
        // `debug_assert` saying that a silent skip would, the day the model
        // stopped refusing a mark on one, drop every such mark while the save
        // reported success. That day is today. The assert was the tripwire for
        // exactly this edit and it is what made the edit safe to make.
        .flat_map(|(at, view)| {
            let id = PageId::from_raw(view.id);
            let at = u32::try_from(at).unwrap_or(u32::MAX);
            working.marks_on(id).iter().map(move |mark| {
                let body = model.mark(*mark).expect("a live mark has a body");
                let mut note = model.note_body(*mark).cloned().unwrap_or_default();
                if body.kind == MarkKind::Link && crate::docmodel::link_page_number(&note).is_some()
                {
                    let number = model
                        .link_page(*mark)
                        .and_then(|target| numbers.get(&target))
                        .ok_or_else(|| {
                            said!(
                                "The link on page {page} points to a page outside this output.",
                                page = at + 1
                            )
                        })?;
                    note = number.to_string().into();
                }
                Ok(PlannedMark {
                    text_size: (body.kind == MarkKind::TextBox)
                        .then_some(textbox::SIZE / body.text_unit),
                    kind: body.kind,
                    at,
                    // `snapshot`'s reason, and the consequence here is the
                    // one that reaches a file: `/Rect` and `/InkList` are
                    // written from these.
                    quads: model.quads_of(*mark).to_vec(),
                    strokes: model.strokes_of(*mark).to_vec(),
                    stamp: body.stamp,
                    field: model.field_of(*mark).cloned(),
                    image: body.image.clone(),
                    reply_to: body
                        .reply_to
                        .map(|object| (object.number(), object.generation())),
                    color: model.color_of(*mark),
                    width: body.width,
                    author: body.author.clone(),
                    note,
                    made: body.made.clone(),
                })
            })
        })
        .collect()
}

/// The rewritten foreign comments that belong to `pages`, in page order.
///
/// [`planned_marks`]' twin, driven by `pages` for its reason --- which matters
/// more here than there. A subset plan writes a file that holds only the pages
/// it names, so an edit to a comment on a page the reader did not take would be
/// written onto an object about to be swept out of that file: work thrown away,
/// or, if the sweep ever stopped running, a comment in a document the reader
/// cannot see the page of.
///
/// **It filters where [`planned_marks`] selects, and that asymmetry is the
/// model's shape rather than a choice here.** Marks are held per page, so
/// walking the pages reaches exactly the ones a subset keeps; rewrites are held
/// per object, because that is the identity a reader edits by, so there is no
/// per-page list to walk and the kept pages are a filter instead. The model
/// keeps a rewrite's page beside it for exactly this --- see
/// [`crate::docmodel::Command::Rewrite`].
///
/// The order is [`Working::all_rewrites`](crate::docmodel::Working::all_rewrites)',
/// which is page order in the *whole* document. A subset is ascending ---
/// `plan_subset` refuses anything else --- so filtering it leaves the subset's
/// own order rather than needing a second sort.
fn planned_notes(model: &Doc, pages: &[PageView]) -> Vec<PlannedNoteEdit> {
    let working = model.working();
    let kept: Vec<PageId> = pages.iter().map(|view| PageId::from_raw(view.id)).collect();
    working
        .all_rewrites()
        .into_iter()
        .filter(|(page, _, _)| kept.contains(page))
        .map(|(_, object, _)| {
            let edit = model
                .rewrite_of(object)
                .expect("a rewrite in the working document has a body");
            PlannedNoteEdit {
                object: (object.number(), object.generation()),
                body: edit.body.clone(),
                made: edit.made.clone(),
            }
        })
        .collect()
}

/// Only replacements on the pages the writer will keep reach its plan.
///
/// **Matched on the file as well as the page number**, which is the whole of
/// what an imported page costs this filter: page 3 of the opened document and
/// page 3 of a file inserted from are two pages, and a filter that compared
/// only the number would put one file's replacement into the other's list.
fn planned_text(model: &Doc, pages: &[PageView]) -> Vec<textedit::Edit> {
    model
        .text_changes()
        .into_iter()
        .filter(|edit| pages.iter().any(|page| shows(page.source, edit)))
        .collect()
}

/// Whether a page draws the document and page number a replacement addresses.
fn shows(source: PageSource, edit: &textedit::Edit) -> bool {
    match (edit.source, source) {
        (None, PageSource::Baseline(number)) => number == edit.change.page,
        (Some(file), PageSource::Imported { source, page }) => {
            source.get() == file && page == edit.change.page
        }
        (None, PageSource::Imported { .. } | PageSource::Blank(_))
        | (Some(_), PageSource::Baseline(_) | PageSource::Blank(_)) => false,
    }
}

/// The files `pages` take pages from, each once, in the order first named.
///
/// Driven by `pages` for [`planned_marks`]' reason: a file whose every page the
/// reader has deleted, or left out of an extract, is not read at save.
///
/// **Panics on a source the model has no record of**, rather than leaving it
/// out: a page naming a file the plan does not list would be refused by the
/// writer with a message about the plan, and the defect would be here. The
/// model keeps a record while any selection naming it is in the journal, so
/// this is a broken model rather than a state a reader can reach.
fn planned_sources(model: &Doc, pages: &[PageView]) -> Vec<PlannedSource> {
    let mut out: Vec<PlannedSource> = Vec::new();
    for view in pages {
        let PageSource::Imported { source, .. } = view.source else {
            continue;
        };
        if out.iter().any(|held| held.id == source.get()) {
            continue;
        }
        let file = model
            .source(source)
            .expect("an imported page names a file the model recorded");
        out.push(PlannedSource {
            id: source.get(),
            path: file.path.clone(),
            opened_as: Some(file.fingerprint.clone()),
        });
    }
    out
}

/// The foreign comments deleted on `pages`, in page order.
///
/// [`planned_notes`]' twin, filtered the same way and for the same reason: a
/// discard is held per object, so the kept pages are a filter rather than a walk.
/// The changes to the file's own fields, for the pages the plan keeps.
///
/// A change that has come back to nothing --- a field removed and put back,
/// with no move and no name --- is left out: it asks the writer for nothing.
fn planned_field_edits(model: &Doc, pages: &[PageView]) -> Vec<crate::formedit::FieldEdit> {
    field_edits(
        model.field_changes_on(
            pages
                .iter()
                .map(|page| (PageId::from_raw(page.id), page.source)),
        ),
    )
}

fn field_edits(changes: Vec<(PageId, ObjectId, FieldChange)>) -> Vec<crate::formedit::FieldEdit> {
    changes
        .into_iter()
        .filter(|(_, _, change)| {
            change.removed
                || change.rect.is_some()
                || change.name.is_some()
                || !change.props.is_empty()
                || change.value.is_some()
        })
        .map(|(_, object, change)| crate::formedit::FieldEdit {
            widget: (object.number(), object.generation()),
            rect: change
                .rect
                .map(|quad| [quad.left, quad.top, quad.right, quad.bottom]),
            name: change.name,
            remove: change.removed,
            props: change.props,
            value: change.value,
        })
        .collect()
}

fn planned_discards(model: &Doc, pages: &[PageView]) -> Vec<PlannedDiscard> {
    let kept: Vec<PageId> = pages.iter().map(|view| PageId::from_raw(view.id)).collect();
    model
        .working()
        .all_discards()
        .into_iter()
        .filter(|(page, _)| kept.contains(page))
        .map(|(_, object)| PlannedDiscard {
            object: (object.number(), object.generation()),
        })
        .collect()
}

/// The working document as something that writes a file needs it.
///
/// Not sent to the frontend. It is what [`save::write_copy`](crate::save::write_copy)
/// and the print path are handed, and it exists rather than a bare `Vec<PageView>`
/// because both of them have to answer a question the page list cannot: *how many
/// pages did the file have*. Without the baseline a save cannot tell three pages
/// kept out of five from a five-page document that lost two under it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Plan {
    /// Replacements validated against the worker's original content scan,
    /// each naming the document its page number is a page of.
    ///
    /// **One list for both, rather than one per document**, because they are
    /// one concept: a replacement, and where it goes. `save::rewrite` splits
    /// them by `Edit::source` against [`Plan::sources`], which is the same
    /// pairing an imported page itself takes. A plan written before an
    /// imported page could be edited reads back with every entry on the
    /// opened document, which is what it meant.
    #[serde(default)]
    pub text_edits: Vec<textedit::Edit>,
    /// Answers to write with explicit appearances in the sandbox.
    #[serde(default)]
    pub forms: Vec<forms::Change>,
    /// Recognised words to write over pages that are pictures of text, by
    /// baseline page.
    ///
    /// **Always empty out of the model**, like [`Plan::redactions`] and for a
    /// related reason: the words come from an OCR engine, and only the command
    /// that ran one has them. An ordinary save, copy, extract or print carries
    /// none.
    #[serde(default)]
    pub text_layers: Vec<crate::textlayer::Layer>,
    /// Lines of text to write on pages of the written file --- page numbers, a
    /// header, a footer, a watermark --- by page of that file, in its order.
    ///
    /// **Always empty out of the model**, as [`Plan::text_layers`] is: only the
    /// two commands that add text set it. See `addedtext.rs`.
    #[serde(default)]
    pub added_text: Vec<crate::addedtext::AddedText>,
    /// What the written file's password is: the source's, none, or a new one.
    ///
    /// **Always [`Protection::Keep`] out of the model**, as [`Plan::text_layers`]
    /// is always empty: only the two commands that change a password set it, so
    /// an ordinary save, copy, extract or print leaves the encryption as it was.
    #[serde(default)]
    pub protection: crate::protect::Protection,
    /// Whether the written file is made smaller, and how.
    ///
    /// **Always [`Compress::No`](crate::compress::Compress) out of the model**,
    /// as [`Plan::protection`] is always `Keep`: only the command that writes a
    /// smaller copy sets it.
    #[serde(default)]
    pub compress: crate::compress::Compress,
    /// Form fields to add, addressed to pages of the file as it is on disk.
    ///
    /// **Always empty out of the model** so far, as [`Plan::compress`] is
    /// always `No`: only the command that adds fields sets it.
    #[serde(default)]
    pub new_fields: Vec<crate::formfields::NewField>,
    /// Changes to form fields the file already has, by widget. Made after the
    /// answers in [`forms`](Self::forms), so a resized field is redrawn with
    /// the answer this plan gives it.
    #[serde(default)]
    pub field_edits: Vec<crate::formedit::FieldEdit>,
    /// Whether every page's form fields are to be listed in reading order,
    /// which is the order a reader's Tab key takes them in. See `taborder.rs`.
    #[serde(default)]
    pub tab_order: bool,
    /// How many pages the file this document was opened from had.
    pub baseline: u32,
    /// What that file looked like, so a writer can tell it has not been replaced.
    ///
    /// Beside `baseline` because it is the same kind of fact and has the same
    /// lifetime: both describe the file the plan was made against, and a plan
    /// carrying one without the other could check the shape of a document while
    /// missing that every byte of it changed. `None` when the fingerprint could
    /// not be taken --- see `fingerprint.rs` on why that is refused for a save in
    /// place and tolerated for a copy.
    ///
    /// **Never crosses the worker boundary**, and the `skip` is the mechanism
    /// rather than a note asking anyone to remember. A `Plan` is sent to the
    /// worker so it can build an update section (`save::append_update`), and a
    /// fingerprint is a fact about a *path* --- something the worker has no
    /// access to and no business asserting. Skipping it means a deserialised
    /// plan always carries `None`, so a worker cannot be handed one and cannot
    /// send one back. `worker_proto.rs` states the same property for `Request`
    /// generally: a request names nothing the worker could act on.
    #[serde(skip)]
    pub opened_as: Option<Fingerprint>,
    /// The open file changed before its first fingerprint completed. Coordinator only.
    #[serde(skip)]
    pub source_moved: bool,
    /// The kept pages, in reading order.
    pub pages: Vec<PageView>,
    /// The marks to write, on the pages that are kept.
    ///
    /// A mark whose page is not in `pages` is **absent rather than carried with
    /// a dangling reference**, which is what makes an extract of pages 1--3
    /// write the highlights on those three pages and nothing else.
    pub marks: Vec<PlannedMark>,
    /// The regions to remove, by baseline page.
    ///
    /// **Always empty out of the model**, and that is the safety property rather
    /// than an omission: the ordinals here address show operators in a content
    /// stream, and nothing in the model has parsed one. They are filled in by
    /// the one command that redacts, out of answers a worker computed against
    /// the file's own objects --- so an ordinary save, copy, extract or print
    /// carries none and destroys nothing.
    ///
    /// `#[serde(default)]` so a plan written before this existed still parses as
    /// the un-redacted one it meant. It crosses the worker boundary with the
    /// rest of the plan for an append, where it is always empty: a plan carrying
    /// a redaction is never an append, which [`Plan::is_appendable`] is what
    /// enforces.
    #[serde(default)]
    pub redactions: Vec<PlannedRedaction>,
    /// Bodies to write over comments that came out of the file.
    ///
    /// Not marks: a mark is an annotation tpdf created and owns, addressed by
    /// [`MarkId`]. These address an annotation **the file already had**, by the
    /// object it is --- which is the only name that survives a save, because
    /// `annots::Comment::id` is a position in one scan.
    ///
    /// `#[serde(default)]` for the reason [`Plan::redactions`] has it: a plan
    /// written before this existed parses as the one it meant.
    #[serde(default)]
    pub notes: Vec<PlannedNoteEdit>,
    /// Comments out of the file to take off their pages.
    ///
    /// `#[serde(default)]` for [`Plan::notes`]' reason. ⚠ **And unlike every
    /// other list here, a non-empty one forbids an append** --- an incremental
    /// save only adds objects, so a deletion has nothing it can write. See
    /// [`Plan::is_appendable`], whose clause for this is what stops *highlight
    /// one line and delete one comment* being written as an append that drops
    /// half of what the reader asked for.
    #[serde(default)]
    pub discards: Vec<PlannedDiscard>,
    /// The other files the kept pages come from, each once, in the order the
    /// pages first name them.
    ///
    /// **The writer pairs this list with the documents it is handed by
    /// position**, and pairs a page with an entry by [`PlannedSource::id`].
    /// Only files a kept page names are here, so an extract of the opened
    /// document's own pages hands the worker nothing.
    ///
    /// `#[serde(default)]` for [`Plan::notes`]' reason. ⚠ **A plan carrying one
    /// is never appendable**, which needs no clause of its own in
    /// [`Plan::is_appendable`]: an imported page is not the file's, so
    /// `pages_are_the_file` already answers no. What the list adds is the
    /// second thing a rewrite needs --- the bytes --- and `save::staged_rewrite`
    /// is the one place that reads them.
    #[serde(default)]
    pub sources: Vec<PlannedSource>,
}

/// One file a plan's imported pages come from.
///
/// **The id crosses the worker boundary and nothing else here does.** The path
/// and the fingerprint are facts about the filesystem, which a worker has no
/// access to and no business asserting --- [`Plan::opened_as`]' argument, and
/// the same mechanism: `#[serde(skip)]`, so a deserialised plan carries an
/// empty path and no fingerprint and cannot be made to name one.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PlannedSource {
    /// The model's [`crate::docmodel::SourceId`], as its number.
    pub id: u32,
    /// Where the file was when the reader chose it. Coordinator only.
    #[serde(skip)]
    pub path: std::path::PathBuf,
    /// What its bytes were then. Coordinator only.
    ///
    /// An `Option` so that the skipped field has a value to deserialise to;
    /// one out of the model is always `Some`, and a save refuses `None` ---
    /// `fingerprint.rs`'s *fail closed*.
    #[serde(skip)]
    pub opened_as: Option<Fingerprint>,
}

/// One edit to a comment that came out of the file.
///
/// The object is `annots::Comment::object`, which is `None` for an annotation
/// written as a direct dictionary inside a page's `/Annots` array --- so a
/// caller with such a comment has nothing to put here, and that is the
/// structural limit rather than a gap. An incremental update overrides an
/// *object*; a dictionary with no object of its own cannot be overridden
/// without rewriting the page that contains it.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct PlannedNoteEdit {
    /// The annotation object, as `[number, generation]`.
    pub object: (u32, u16),
    /// The text to write into `/Contents`.
    pub body: crate::comment_text::Body,
    /// The modification date, as a PDF date string, for `/M`.
    ///
    /// Carried in the plan rather than read from a clock in the worker, exactly
    /// as [`PlannedMark::made`] is: a plan crossing the process boundary is
    /// fully determined, so the same plan writes the same bytes and a test does
    /// not have to freeze time. `/M` moves because the note did --- a reader who
    /// edits a note and sees somebody else's date beside their own words has
    /// been told something false, and every viewer shows that date.
    pub made: String,
}

/// One comment out of the file the writer must take off its page.
///
/// [`PlannedNoteEdit`] without a body, for [`DiscardView`]'s reason: there is
/// nothing to write. What the writer does with it is remove the reference from
/// the page's `/Annots`, after which the sweep collects the object --- see
/// `save::discard_notes`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PlannedDiscard {
    /// The annotation object, as `[number, generation]`.
    pub object: (u32, u16),
}

/// One baseline page and the regions marked on it.
///
/// A named pair rather than a tuple, because a `Vec<(u32, Vec<[f32; 4]>)>` is a
/// type nobody can read twice --- which is also what clippy says about it. The
/// two halves are addressed differently on purpose: `source` is a page of the
/// **file**, which is what a worker means by a page number, and `regions` are in
/// the file's display space, which is what the model holds them in.
#[derive(Clone, PartialEq, Debug)]
pub struct RedactionTarget {
    /// The page's position in the baseline file, zero-based.
    pub source: u32,
    /// Every marked region on it, in the order the model reports them.
    ///
    /// The order matters: a worker answers with one plan per region in the order
    /// it was asked, so this is what the answers are zipped back onto.
    pub regions: Vec<[f32; 4]>,
}

/// One page's worth of removal, as the writer needs it.
///
/// [`PlannedMark`]'s counterpart for the other direction, and it names its page
/// the same way and for the same reason: a writer walking the page tree has
/// baseline positions, and a `PageId` means nothing to `lopdf`.
// `PartialEq` without `Eq`: `areas` is floats, and `RegionPlan` gave up the same
// derive for the same reason. `Eq` on a type holding an `f32` is a promise about
// reflexivity that a `NaN` breaks.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PlannedRedaction {
    /// Which baseline page this removes from, zero-based.
    pub source: u32,
    /// Ordinals among that page's **text objects**, as PDFium enumerated them.
    ///
    /// Every region on the page, merged: two regions covering one line of text
    /// name the same operator, and removing it twice is removing it once.
    pub shows: Vec<usize>,
    /// Text objects the regions take part of, merged the same way.
    /// `redact::cut_shows` takes them.
    #[serde(default)]
    pub show_cuts: Vec<crate::redact::ShowCut>,
    /// How many text objects PDFium found on the page.
    ///
    /// Carried because `redact::remove_shows` refuses when it disagrees with
    /// what `lopdf` finds in the content stream. Nothing connects the two lists
    /// but order, and a mis-addressed removal deletes the wrong words while
    /// reporting success --- see `redact.rs`, which is where that refusal lives.
    pub text_objects: usize,
    /// The regions themselves, in the page's own absolute space.
    ///
    /// `shows` says which drawing instructions go; this says *where*, which is
    /// what the annotation carrier needs --- an annotation is not a page object
    /// and has no ordinal among them, so the only way to ask whether one is over
    /// a region is to compare rectangles. `redact::RegionPlan::area` is where
    /// these come from, and the reason they are carried rather than recomputed
    /// is written there.
    pub areas: Vec<[f32; 4]>,
    /// The words the plan reported it would remove, one string per region.
    ///
    /// **From PDFium, through the font's own encoding**, which is why it is
    /// carried rather than derived where it is used. The operands
    /// `redact::remove_shows` deletes are font-encoded bytes: on a base-14
    /// document they happen to read as text and on a Type0 one they are CIDs,
    /// so a writer that read them would be right on the easy fixture and wrong
    /// on the document that matters. `redact::RegionPlan::taking` is where these
    /// come from.
    ///
    /// What needs them is the outline: a bookmark's title is the heading it
    /// points at, so the only way to ask whether an entry names something that
    /// went is to compare its title against what went. See
    /// `redact::covered_outline`.
    pub taking: Vec<String>,
    /// Every line the removal takes any part of, in full, one string per
    /// region. `redact::RegionPlan::lines`, and what the outline and the form
    /// fields are compared with. Empty in a plan written before a show could
    /// be cut, where [`taking`](Self::taking) is the same strings.
    #[serde(default)]
    pub lines: Vec<String>,
    /// For partially removed lines, the index in `lines` and kept byte intervals.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_spans: Vec<(usize, Vec<(usize, usize)>)>,
    /// Which of the page's images the removal deletes, ascending.
    ///
    /// `redact::RegionPlan::images`, merged across the page's regions the way
    /// [`shows`](Self::shows) is.
    #[serde(default)]
    pub images: Vec<usize>,
    /// How many image objects PDFium found on this page.
    ///
    /// [`text_objects`](Self::text_objects) for pictures, carried for the same
    /// reason: `redact::remove_images` refuses when it disagrees.
    #[serde(default)]
    pub image_objects: usize,
    /// Text inside a Form XObject the removal takes, as `(form, ordinal)`.
    ///
    /// `redact::RegionPlan::form_shows`, merged across the page's regions the way
    /// [`shows`](Self::shows) is. Separate from it because the two name operators
    /// in **different content streams** --- see `redact::remove_form_shows`.
    #[serde(default)]
    pub form_shows: Vec<(usize, usize)>,
    /// How many text objects each Form XObject on this page holds.
    ///
    /// `(position in PDFium's object list, count)`, in that order, for every form
    /// on the page. [`text_objects`](Self::text_objects) one level down, carried
    /// for the same reason: `redact::remove_form_shows` refuses when it disagrees
    /// with what `lopdf` finds, and the writer has no other way to learn it.
    #[serde(default)]
    pub form_text_objects: Vec<(usize, usize)>,
    /// Pictures inside a Form XObject the removal deletes: `(form position,
    /// ordinal among that form's pictures)`, as [`form_shows`](Self::form_shows)
    /// addresses a form's text. `redact::RegionPlan::form_images`, merged.
    #[serde(default)]
    pub form_images: Vec<(usize, usize)>,
    /// How many pictures each Form XObject on this page holds, as
    /// [`form_text_objects`](Self::form_text_objects) counts its text, and for
    /// that field's reason: `redact::remove_form_images` refuses when it
    /// disagrees with what `lopdf` finds.
    #[serde(default)]
    pub form_image_objects: Vec<(usize, usize)>,
    /// The drawings inside the page's Form XObjects the removal deletes or
    /// cuts. `redact::RegionPlan::form_paths`, merged.
    #[serde(default)]
    pub form_paths: crate::redact::FormPathsPlanned,
    /// Which of the page's paths the removal deletes, ascending.
    ///
    /// `redact::RegionPlan::paths`, merged across the page's regions the way
    /// [`shows`](Self::shows) is.
    #[serde(default)]
    pub paths: Vec<usize>,
    /// How many path objects PDFium found on this page.
    ///
    /// [`text_objects`](Self::text_objects) for paths, carried for the same
    /// reason: `redact::remove_paths` refuses when it disagrees.
    #[serde(default)]
    pub path_objects: usize,
    /// The paths cut at a region's edge: a path's ordinal and one region that
    /// crosses it, in the page's own space.
    ///
    /// `redact::RegionPlan::cuts` with each region's `area` beside it. Not
    /// merged the way [`paths`](Self::paths) is: a rule two regions cross is
    /// listed twice, because it is cut twice.
    #[serde(default)]
    pub cuts: Vec<(usize, [f32; 4])>,
}

/// One mark as the writer needs it.
///
/// Distinct from [`MarkView`], which is the same mark as the *frontend* needs
/// it, and the difference is the one that matters here: this names the page by
/// its position in the **baseline file**, because that is what a writer walking
/// the page tree has. A `MarkView`'s page id means nothing to `lopdf`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PlannedMark {
    /// Native font size for a physically sized CLI text box. Window marks and older plans
    /// use the same native metrics as their on-screen editor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_size: Option<f64>,
    pub kind: MarkKind,
    /// Which page of the **plan** this goes on, zero-based --- a position in
    /// [`Plan::pages`], not a page of the file.
    ///
    /// **It was the baseline page number until 2026-08-30, and that is why a
    /// mark on an inserted page was refused by the model.** A page tpdf made has
    /// no number in any file, so there was nothing to put here; the position is
    /// the one address both kinds have. The writer resolves it against the list
    /// it builds anyway --- `save::rewrite` has every page's object id in plan
    /// order by the time marks are written, because `make_blank_pages` runs
    /// first precisely so that the made pages exist to be named.
    ///
    /// One-based when it reaches a reader, and it is now the number they are
    /// looking at rather than the number the page had before they edited.
    pub at: u32,
    /// Display space, as the model holds it. Mapped into the page's own space by
    /// the writer --- see [`Edits::annotate`].
    pub quads: Vec<Quad>,
    /// The strokes, for ink, in the same display space. Empty for every other
    /// kind --- the biconditional is [`Mark::strokes`]'s and is
    /// enforced by the model before a mark can reach a plan.
    pub strokes: Vec<Stroke>,
    /// Which standard stamp this is, for `MarkKind::Stamp` and nothing else.
    ///
    /// Carried to the writer for [`PlannedMark::strokes`]'s reason: it is what
    /// gets drawn, and the model has already refused the two ways it can
    /// disagree with the kind.
    pub stamp: Option<StampName>,
    /// Which kind of form field, for [`MarkKind::Field`] and nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<crate::formfields::Placed>,
    /// Normalized signature pixels, shared by journal snapshots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<std::sync::Arc<signature::Image>>,
    /// The comment this one answers, as `[number, generation]`, for a reply.
    ///
    /// Carried to the writer for [`PlannedMark::stamp`]'s reason, and the model
    /// has already refused the one way it can disagree with the kind. What the
    /// writer still has to check is the thing the model cannot know: that the
    /// object is an annotation in *this* file --- see `save::mark_dictionary`.
    ///
    /// `#[serde(default)]` so a plan written before this existed still parses as
    /// the ordinary note it meant. It crosses the worker boundary with the rest
    /// of the plan.
    #[serde(default)]
    pub reply_to: Option<(u32, u16)>,
    pub color: [f32; 3],
    /// How thick the ink is, in points --- what `save.rs` writes as `w`.
    ///
    /// `#[serde(default = "default_nib")]` for [`PlannedMark::reply_to`]'s
    /// reason, with the addition [`NewMark::width`] states: a plan written
    /// before this existed meant the default rather than meaning nothing, so
    /// the absent value has to *be* the default and not an `Option` every
    /// reader unwraps.
    #[serde(default = "default_nib")]
    pub width: f64,
    pub author: String,
    pub note: crate::comment_text::Body,
    pub made: String,
}

impl Plan {
    /// Whether this describes the file exactly as it is on disk.
    ///
    /// Every baseline page present, in order, unturned and uncropped, with no
    /// mark on any of them. It is what lets the print path hand the file over
    /// byte for byte rather than rewriting it to produce the same document --- a
    /// rewrite drops encryption silently and reflows structure, so "nothing was
    /// edited" is worth recognising rather than approximating with `dirty`,
    /// which is `true` after a turn and a turn back.
    ///
    /// **Every field of [`PageView`] that a reader can change has to appear
    /// here, and the crop did not until 2026-08-22.** A cropped document
    /// answered `true`: the marks were empty, every page was present in order,
    /// and nothing asked about the box. So printing a page a reader had cropped
    /// handed the printer the *uncropped* file, and the panel showed it that way
    /// too. Measured, not deduced --- a plan carrying `crop: Some(...)` reported
    /// `is_identity = true` and `select` answered `Pages::All`.
    ///
    /// Classify every field through the exhaustive graph-change decision below.
    /// Protection and compression change the serialized result after the sweep.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        !self.may_leave_orphans()
            && self.protection == crate::protect::Protection::Keep
            && self.compress == crate::compress::Compress::No
    }

    /// Whether a rewrite from this plan changes the document's graph before
    /// its sweep, and so may leave an object it replaced or unlinked behind.
    ///
    /// **The question a rewrite's sweep asks, and it is answered by every field
    /// rather than by a list of them.** Each such change can leave something
    /// reachable from nothing --- a form answer's earlier appearance stream, a
    /// deleted comment's drawing, a redacted page's old content streams --- and
    /// `lopdf` writes every object it holds. A list of the changes known to do
    /// that misses the next one; the destructuring below names every field with
    /// no `..`, so a field added to [`Plan`] does not compile here until it is
    /// placed.
    ///
    /// Printing additionally considers protection and compression, which are
    /// applied after the sweep.
    #[must_use]
    pub fn may_leave_orphans(&self) -> bool {
        let Plan {
            text_edits,
            forms,
            text_layers,
            added_text,
            // Applied after the sweep, so nothing either leaves could be
            // collected by it; sweeping for them would only take the source's
            // own orphans, which a copy carries forward (§T6.1). The estimate
            // of a smaller copy is made without a sweep for the same reason,
            // and the copy has to come to what it said.
            protection: _,
            compress: _,
            new_fields,
            field_edits,
            tab_order,
            // Facts about the source, not changes to it.
            baseline: _,
            source_moved: _,
            opened_as: _,
            // Read through `pages_are_the_file`, which an imported page fails.
            pages: _,
            sources: _,
            marks,
            redactions,
            notes,
            discards,
        } = self;
        !text_edits.is_empty()
            || !forms.is_empty()
            || !text_layers.is_empty()
            || !added_text.is_empty()
            || !new_fields.is_empty()
            || !field_edits.is_empty()
            || *tab_order
            || !marks.is_empty()
            || !redactions.is_empty()
            || !notes.is_empty()
            || !discards.is_empty()
            || !self.pages_are_the_file()
    }

    /// Whether the only thing this adds to the file is marks.
    ///
    /// **The predicate that decides whether a save can be an append**, and it is
    /// deliberately narrow: every page present, in order, unturned and
    /// uncropped, and at least one mark. Adding an annotation touches the page's
    /// `/Annots` and nothing else, which is the edit `docs/PLAN.md` §5 measured
    /// through four independent parsers --- PDFium, QPDF, poppler and
    /// CoreGraphics. A deletion, a move, a turn or a crop rewrites the page tree
    /// or the page dictionary in ways that spike never put to them, so they
    /// take the rewrite. Where the evidence stops, so does this.
    ///
    /// It shares [`Plan::is_identity`]'s page walk rather than repeating it,
    /// because the two questions differ in exactly one clause --- and two copies
    /// of a page walk is how one of them comes to disagree about the crop, which
    /// is a thing that has already happened here once.
    #[must_use]
    pub fn is_appendable(&self) -> bool {
        if !self.forms.is_empty() || !self.text_edits.is_empty() || !self.text_layers.is_empty() {
            return false;
        }
        // Text written on pages is a rewrite of their content, never the
        // file's own bytes and never an append. See `addedtext.rs`.
        if !self.added_text.is_empty() {
            return false;
        }
        // **Renamed from `only_adds_marks` when note edits landed, and the name
        // is the lesson.** It asked "does this plan only add marks", which was
        // the same question as "can this be an append" for exactly as long as
        // marks were the only thing an append could write. A predicate named
        // after the population it happens to cover is renamed by every kind
        // somebody adds; one named after the answer is not. `docs/TRAPS.md`
        // records the same shape in a test name.
        (!self.marks.is_empty() || !self.notes.is_empty())
            && self.redactions.is_empty()
            // **A removal, and an append only adds.** Without this clause a plan
            // that highlights one line and deletes one comment classifies as an
            // append, writes the highlight, drops the deletion and reports
            // success -- and a fixture holding only the deletion cannot see it,
            // because with no marks and no note edits the first clause makes the
            // answer false either way. `docs/TRAPS.md` has that.
            && self.discards.is_empty()
            && self.pages_are_the_file()
            // An append adds objects under the encryption the file has, so a
            // plan that changes the password is a rewrite.
            && self.protection == crate::protect::Protection::Keep
            // And a smaller copy is every object written again.
            && self.compress == crate::compress::Compress::No
            // A new field changes the catalog's form and a page's annotations,
            // which the appender does not write.
            && self.new_fields.is_empty()
            && self.field_edits.is_empty()
            && !self.tab_order
            // And so does one the reader placed, which travels as a mark.
            && !self.marks.iter().any(|mark| mark.kind == MarkKind::Field)
    }

    /// Whether the pages are the file's, in the file's order and shape.
    ///
    /// The half [`Plan::is_identity`] and [`Plan::is_appendable`] share. It
    /// says nothing about marks, which is all that separates them.
    fn pages_are_the_file(&self) -> bool {
        self.pages.len() == self.baseline as usize
            && self.pages.iter().enumerate().all(|(at, page)| {
                // **Destructured so that a new field cannot be forgotten.** The
                // crop was, for as long as pages could be cropped, and the reason
                // is structural rather than careless: this predicate is a list of
                // the ways a document can differ from its file, and a list like
                // that is wrong the moment somebody adds a way --- silently, and
                // in the direction that reads as "nothing was edited".
                //
                // Written this way round, a tenth field on `PageView` is
                // `error[E0027]` here until whoever added it says which half it
                // is in. `id` is the only one that is deliberately ignored: it is
                // the model's name for the page and says nothing about whether
                // the page differs from the file.
                let PageView {
                    id: _,
                    source,
                    turns,
                    crop,
                } = page;
                // **A page tpdf made is never the file's**, which is the whole
                // of what an insert costs this predicate: it has no baseline
                // number, so it cannot be the page at `at` and no `if let` can
                // make it one. Nor is a page of another file, for the same
                // reason, and that arm is the whole of what keeps a plan
                // carrying one out of the append --- which could not write it.
                //
                // ⚠ **A `match` with an arm per variant, and it was a
                // `matches!` whose comment said a third variant would be an
                // error here.** It was not: `matches!` expands to a `match`
                // with `_ => false`, so `Imported` compiled straight through
                // and was classified by the catch-all. The answer happened to
                // be right; the property the comment claimed did not exist.
                let theirs = match source {
                    PageSource::Baseline(n) => *n as usize == at,
                    PageSource::Blank(_) => false,
                    PageSource::Imported { .. } => false,
                };
                theirs && turns % 4 == 0 && crop.is_none()
            })
    }
}

/// The message a refusal becomes on the wire.
///
/// Spelled out rather than `Debug`-formatted. `Debug` would carry the `PageId`'s
/// raw number into a reader-facing string, and the two refusals that matter here
/// differ in their *diagnosis*, which is the part worth wording.
/// A model refusal, carried rather than flattened.
///
/// [`describe`] turns one into the sentence a reader sees; this
/// keeps the sentence *and* what answers it, so a command that returns a
/// `Failure` hands the window both. Nothing returns one yet --- the edit
/// commands answer `Result<_, String>` --- and the conversion exists so the
/// first one that wants to does not have to invent the mapping under deadline.
///
/// **The split is by who can act, not by what went wrong.** An id the model
/// never issued and a mark shaped in a way the model forbids are both defects on
/// the sending side, and no wording makes them something a reader does. What is
/// left --- the last page, a mark covering nothing, a comment somebody's own
/// reply answers --- is a thing they can change and try again.
impl From<Refusal> for failure::Failure {
    fn from(why: Refusal) -> Self {
        let action = match why {
            // Nothing a reader did: an id the model never issued, an id it has
            // retired, or a mark whose fields disagree with its kind.
            Refusal::NoSuchPage(_)
            | Refusal::PageDeleted(_)
            | Refusal::AnchorIsTarget(_)
            | Refusal::NoSuchMark(_)
            | Refusal::MarkRemoved(_)
            | Refusal::NoSuchRedaction(_)
            | Refusal::RedactionRemoved(_)
            | Refusal::ShapeMismatch(_)
            | Refusal::StampMismatch(_)
            | Refusal::FieldMismatch(_)
            | Refusal::ReplyMismatch(_)
            // A selection id nobody issued, and a foreign comment paired with a
            // page that cannot hold it: both are the sender's.
            | Refusal::NoSuchSelection(_)
            | Refusal::ForeignCommentOnImportedPage(_) => failure::Action::Report,
            // Something the reader can change: keep a page, drag a box with area
            // in it, take their own reply off first.
            Refusal::TextEdit(_)
            | Refusal::LastPage(_)
            | Refusal::OnePage
            | Refusal::DegenerateCrop(_)
            | Refusal::DegeneratePage(_)
            | Refusal::CropOnMadePage(_)
            | Refusal::RedactionOnMadePage(_)
            | Refusal::EmptyMark
            | Refusal::EmptyRedaction
            | Refusal::ReplyAnswersIt(_)
            // Pick pages that exist, each once; save before redacting.
            | Refusal::EmptyImport
            | Refusal::NoSuchSourcePage { .. }
            | Refusal::ImportedTwice(_)
            | Refusal::TextOnRepeatedImport(_)
            | Refusal::ImportOfEditedPage(_)
            | Refusal::RedactionOnImportedPage(_) => failure::Action::Amend,
        };
        Self {
            message: describe(why),
            action,
        }
    }
}

pub(crate) fn describe(why: Refusal) -> String {
    match why {
        // The model's sentences are `&'static str`, which `said!` cannot
        // write; each is written again here so the window can translate it.
        // One that is not listed is shown in English, as it was.
        Refusal::TextEdit(message) => match message {
            "save or undo redactions before editing text" => {
                said!("save or undo redactions before editing text")
            }
            "save or undo text edits before redacting" => {
                said!("save or undo text edits before redacting")
            }
            "text changed since it was selected" => said!("text changed since it was selected"),
            "text edit history is full" => said!("text edit history is full"),
            "text edit history is full; save and reopen before continuing" => {
                said!("text edit history is full; save and reopen before continuing")
            }
            "text no longer belongs to this page" => said!("text no longer belongs to this page"),
            "text replacement exceeds its limit" => said!("text replacement exceeds its limit"),
            "too many text replacements" => said!("too many text replacements"),
            other => other.into(),
        },
        Refusal::NoSuchPage(_) => said!("no such page"),
        Refusal::PageDeleted(_) => said!("that page has been deleted"),
        Refusal::AnchorIsTarget(_) => said!("a page cannot be moved after itself"),
        Refusal::LastPage(_) => said!("a document must keep at least one page"),
        Refusal::OnePage => said!("a document of one page has no order to reverse"),
        Refusal::DegenerateCrop(_) => said!("that crop encloses no area"),
        Refusal::DegeneratePage(_) => said!("a page must have a width and a height"),
        // **Two variants because they are two sentences.** They were one, and
        // its string was "tpdf cannot mark a page it made yet" --- shown, among
        // other things, to a reader who had dragged a redaction on a blank page,
        // which is a true fact about a different operation. Each says what is
        // true of the page and lets the reader draw the conclusion, rather than
        // naming a limit of tpdf's: there is nothing to crop to, and nothing to
        // remove. See `Refusal::CropOnMadePage`.
        Refusal::CropOnMadePage(_) => said!("a blank page has nothing to crop to"),
        Refusal::RedactionOnMadePage(_) => said!("a blank page has nothing to remove"),
        Refusal::EmptyImport => said!("choose at least one page to insert"),
        // One-based in the sentence, as a reader counts pages; the model holds
        // them zero-based, as every other page number in it is.
        Refusal::NoSuchSourcePage { page, pages } => {
            said!(
                "that document has {pages} pages, so there is no page {number}",
                number = page + 1
            )
        }
        Refusal::ImportedTwice(page) => said!(
            "page {number} was chosen twice --- insert it once, then insert it again",
            number = page + 1
        ),
        Refusal::NoSuchSelection(_) => said!("no such inserted pages"),
        // Named for what the reader has to change rather than for the limit:
        // the page is in the document twice, and taking one of them out is
        // what makes it editable. See `Refusal::TextOnRepeatedImport`.
        Refusal::TextOnRepeatedImport(_) => {
            said!(
                "that page of the other document is in this one twice, and an edit would appear in \
                 both --- delete one of them, then edit the other"
            )
        }
        Refusal::ImportOfEditedPage(page) => said!(
            "page {number} of that document already has edited text in this one, and inserting it \
             again would show the edit twice --- undo the edit, or insert a different page",
            number = page + 1
        ),
        Refusal::ForeignCommentOnImportedPage(_) => {
            said!("Comments from an inserted document cannot be edited here. Save and reopen the combined document first.")
        }
        // Named for the page rather than for the document, which is the whole
        // of the 2026-09-20 narrowing: a region on the opened document's own
        // page is no longer refused because some other page was inserted. The
        // sentence says what is true of *this* page and names the one step that
        // cannot reach it --- see `Refusal::RedactionOnImportedPage`.
        // ⚠ **Narrowed 2026-09-21 to what is actually missing.** It said *"tpdf
        // cannot yet prove a removal from it clean"*, which named the
        // verification --- and since `verify::scan` walks the written file per
        // page, a removal from such a page *could* be proved clean. What is
        // missing is the removal: the ask is addressed to the worker holding
        // the opened document, and the apply looks its target up in that
        // document's own page list. `Refusal::RedactionOnImportedPage` has
        // both, and the sentence now says the thing a reader can act on rather
        // than the one that has been fixed underneath it.
        Refusal::RedactionOnImportedPage(_) => {
            said!(
                "that page came from another document, and tpdf can only remove content from the \
                 pages of the file you opened --- save this document, reopen it, and redact there"
            )
        }
        Refusal::NoSuchMark(_) => said!("no such mark"),
        Refusal::MarkRemoved(_) => said!("that mark has already been removed"),
        Refusal::EmptyMark => said!("that mark covers nothing"),
        // Not worded for a reader, because no reader can cause it: it means the
        // wire and the model disagree about what a mark is --- strokes on a kind
        // that is not ink, or ink with none. Naming the kind is what makes the
        // report actionable for whoever sent it.
        Refusal::ShapeMismatch(kind) => {
            said!("a {kind:?} mark cannot carry the strokes it was sent with")
        }
        // The stamp half of the same situation, and worded so the two cannot be
        // confused in a report: a stamp needs a name and nothing else may have
        // one.
        Refusal::StampMismatch(kind) => {
            said!("a {kind:?} mark cannot carry the stamp name it was sent with")
        }
        // The field half, and the same audience: no reader can cause it.
        Refusal::FieldMismatch(kind) => {
            said!("a {kind:?} mark cannot carry the form field kind it was sent with")
        }
        // The reply half, and the third of the family. Same audience as the two
        // above --- no reader can cause it, because the only door into a reply
        // is a comment's own popup, which cannot offer a highlight.
        Refusal::ReplyMismatch(kind) => {
            said!("a {kind:?} mark cannot answer a comment")
        }
        // **The one in this family a reader causes on purpose**, unlike the
        // three above, so it is worded as a next step rather than as a
        // diagnosis: the reader wrote the reply, knows where it is, and can act
        // on being told which order to do the two in. The object number is left
        // out for that reason --- it names nothing a reader has seen.
        Refusal::ReplyAnswersIt(_) => {
            said!("delete your reply to that comment first, then the comment")
        }
        // The three redaction refusals, worded for a reader rather than for a
        // sender: unlike the two above, every one of them is reachable from a
        // panel row that has gone stale under a reader's own undo.
        Refusal::NoSuchRedaction(_) => said!("no such redaction"),
        Refusal::RedactionRemoved(_) => said!("that redaction has already been removed"),
        Refusal::EmptyRedaction => said!("that region covers nothing"),
    }
}

/// Refuses a note past [`crate::textbox::MAX_NOTE_CHARS`].
///
/// One function rather than the check written at each of the two doors a note
/// arrives through, so that the bound and its wording cannot differ between
/// them --- `docs/TRAPS.md` records a distinction kept in two copies drifting
/// until a mutation of one survived.
///
/// Counted in characters rather than bytes, because that is what the reader
/// typed and what [`crate::textbox::wrap`] walks; a byte bound would refuse a
/// German note a third shorter than an English one.
///
/// # Errors
///
/// The note is longer than the bound.
fn too_long(note: &str) -> Result<(), String> {
    let chars = note.chars().count();
    if chars > textbox::MAX_NOTE_CHARS {
        return Err(said!(
            "that note is {chars} characters, and a note holds at most {most}",
            most = textbox::MAX_NOTE_CHARS
        ));
    }
    Ok(())
}

/// The lines a text box would draw `note` in, for words still being typed.
///
/// What the page shows while the box beside a text box is open. Nothing is
/// stored and no document is named: the journal hears the note when that box
/// closes, through [`Edits::renote`], as it always has. The lines are
/// [`crate::textbox::box_lines`]'s, which is what the model itself calls when
/// it builds [`MarkView::lines`], so a draft and the note it becomes break in
/// the same places.
///
/// `left` and `right` are the mark's own edges as the last state carried them.
///
/// **Not refused for what no font here can write**, unlike `renote`: a reader
/// who types a character the file cannot hold is told when the box closes, and
/// until then the page shows what they typed.
///
/// # Errors
///
/// The note is longer than [`crate::textbox::MAX_NOTE_CHARS`], the bound
/// `renote` applies and for its reason.
pub fn draft_lines(note: &str, left: f32, right: f32) -> Result<Vec<String>, String> {
    too_long(note)?;
    Ok(textbox::box_lines(note, left, right))
}

fn unknown(doc: u32) -> String {
    said!("no open document {doc}")
}

/// Reads a model into the reply shape.
/// The state a command answers with: the model's, and the handles its other
/// files are drawn from.
///
/// [`snapshot`] with the one thing the model cannot say, because the model holds
/// no render handle and should not --- see [`Open::sources`]. Every command that
/// answers the frontend goes through here; a save plan goes through `snapshot`
/// alone, which is what keeps the handles out of anything a worker is sent.
fn reply(open: &Open) -> EditState {
    let mut state = snapshot(&open.model);
    let mut sources: Vec<SourceView> = open
        .sources
        .iter()
        .map(|(source, &doc)| SourceView {
            source: source.get(),
            doc,
        })
        .collect();
    // In id order, so two replies about one document are equal when nothing
    // changed. A `HashMap` iterates in whatever order it likes.
    sources.sort_unstable_by_key(|view| view.source);
    state.sources = sources;
    state
}

fn snapshot(model: &Doc) -> EditState {
    let working = model.working();
    let pages: Vec<_> = working
        .order()
        .iter()
        .map(|&id| {
            let page = working.page(id).expect("a page in the order is live");
            PageView {
                id: id.get(),
                source: page.source,
                turns: page.extra_turns,
                crop: page.crop.map(|r| [r.llx, r.lly, r.urx, r.ury]),
            }
        })
        .collect();
    let numbers = std::cell::LazyCell::new(|| page_numbers(&pages));
    let marks = working
        .all_marks()
        .into_iter()
        .map(|(page, id)| {
            let mark = model.mark(id).expect("a live mark has a body");
            MarkView {
                id: id.get(),
                kind: mark.kind,
                is_reply: mark.reply_to.is_some(),
                // Off the body rather than through an accessor, unlike the
                // geometry below: a stamp's name is fixed at the moment it is
                // made, so there is no "what it is now" for the model to answer.
                stamp: mark.stamp,
                field: model.field_of(id).cloned(),
                image: mark
                    .image
                    .clone()
                    .filter(|_| mark.kind != MarkKind::Picture),
                picture: mark
                    .image
                    .as_ref()
                    .filter(|_| mark.kind == MarkKind::Picture)
                    .map(|image| PictureSize {
                        width: image.width,
                        height: image.height,
                    }),
                page: page.get(),
                // **Through the model's accessors, not off the body**, because
                // an eraser moves both: `Doc::quads_of` and `Doc::strokes_of`
                // answer what is drawn *now*, and the body still holds what was
                // drawn first. Taking `mark.quads` here would put the popup and
                // the hit test around a stroke that has gone.
                quads: model
                    .quads_of(id)
                    .iter()
                    .flat_map(|q| [q.left, q.top, q.right, q.bottom])
                    .collect(),
                strokes: model
                    .strokes_of(id)
                    .iter()
                    .map(|stroke| stroke.points.iter().flat_map(|p| [p.x, p.y]).collect())
                    .collect(),
                // The accessor for the reason above it: `Doc::color_of` answers
                // what the mark is drawn in *now*, and the body still holds what
                // it was made in. Taking `mark.color` here would leave the
                // overlay painting a recoloured mark in its first colour.
                color: model.color_of(id),
                // **The body rather than an accessor, which is the opposite of
                // the line above and for the reason `Mark::width` states.** A
                // colour has a command that replaces it, so the body holds a
                // stale one; a width is fixed when the mark is made, so there
                // is no second version of it and no accessor to answer from.
                // The day a `Rewidth` exists this becomes an accessor in the
                // same breath, and that is what its doc comment is for.
                width: mark.width,
                text_unit: (mark.kind == MarkKind::TextBox && mark.text_unit != 1.0)
                    .then_some(mark.text_unit),
                note: match model.link_page(id) {
                    Some(target) => numbers
                        .get(&target)
                        .map_or_else(String::new, usize::to_string),
                    None => model.note_of(id).to_string(),
                },
                styles: model
                    .note_body(id)
                    .map_or_else(Vec::new, |b| b.styles().to_vec()),
                // Wrapped to the mark's own rectangle, so the overlay's line
                // breaks are the file's. Empty for every kind that is not a text
                // box --- there is nothing to lay out, and sending the note
                // twice for a highlight would be a second copy of a string the
                // frontend already has.
                lines: if mark.kind == MarkKind::TextBox {
                    // `box_lines` and not `wrap`: it is also what wraps words
                    // still being typed, and the two must not differ.
                    let (left, right) = model
                        .quads_of(id)
                        .first()
                        .map_or((0.0, 0.0), |q| (q.left, q.right));
                    textbox::box_lines(
                        model.note_of(id),
                        0.,
                        ((right - left) as f64 * mark.text_unit) as f32,
                    )
                } else {
                    Vec::new()
                },
            }
        })
        .collect();

    let redactions = working
        .all_redactions()
        .into_iter()
        .map(|(page, id)| {
            let redaction = model.redaction(id).expect("a live redaction has a body");
            RedactionView {
                id: id.get(),
                page: page.get(),
                // Off the body, unlike a mark's geometry, and the difference is
                // real rather than an inconsistency: a mark's quads are read
                // through an accessor because an eraser can move them, and
                // nothing moves a redaction. The day one does, this becomes an
                // accessor and the comment on `MarkView::quads` explains why.
                area: [
                    redaction.area.left,
                    redaction.area.top,
                    redaction.area.right,
                    redaction.area.bottom,
                ],
            }
        })
        .collect();

    let notes = working
        .all_rewrites()
        .into_iter()
        .map(|(page, object, _)| {
            // Through the model's accessor rather than the id `all_rewrites`
            // also hands back, for `MarkView::note`'s reason: what the comment
            // says *now* is the working document's answer, and an undo has
            // already changed it by the time this runs.
            let edit = model
                .rewrite_of(object)
                .expect("a rewrite in the working document has a body");
            NoteEditView {
                object: (object.number(), object.generation()),
                page: page.get(),
                body: edit.body.to_string(),
                styles: edit.body.styles().to_vec(),
                shown: annots::parse_date(edit.made.as_bytes()),
                made: edit.made.clone(),
            }
        })
        .collect();

    let discards = working
        .all_discards()
        .into_iter()
        .map(|(page, object)| DiscardView {
            object: (object.number(), object.generation()),
            page: page.get(),
        })
        .collect();

    let (applied, _) = model.depth();
    EditState {
        text_edits: model.text_changes(),
        forms: model.form_changes(),
        pages,
        marks,
        redactions,
        notes,
        discards,
        fields: model
            .field_changes()
            .into_iter()
            .map(|(page, object, change)| FieldEditView {
                object: (object.number(), object.generation()),
                page: page.get(),
                rect: change
                    .rect
                    .map(|quad| [quad.left, quad.top, quad.right, quad.bottom]),
                name: change.name,
                removed: change.removed,
                props: change.props,
                value: change.value,
            })
            .collect(),
        can_undo: model.can_undo(),
        can_redo: model.can_redo(),
        dirty: applied > 0,
        tab_order: model.tab_order(),
        // The model holds no handle. See `reply`, which is what fills this.
        sources: Vec::new(),
    }
}

#[cfg(test)]
mod tests {

    /// A scratch file and an `Edits` with it open as document 1.
    fn with_a_file(name: &str) -> (std::path::PathBuf, Edits) {
        // Named per test as well as per process, because two tests naming their
        // scratch directory the same string delete each other's --- which
        // `docs/TRAPS.md` records having cost a session.
        let dir = std::env::temp_dir().join(format!("tpdf-wake-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("source.bin");
        std::fs::write(&file, b"some bytes").expect("write");
        let edits = Edits::default();
        // Deferred on every platform, so the tests below test the wake itself.
        // What `open` does per platform is `the_hash_starts_at_open_only_where_the_document_is_a_copy`.
        edits.open_deferred(
            1,
            3,
            Some(Opened::new(
                std::fs::File::open(&file).expect("open the subject"),
                file.clone(),
            )),
        );
        (file, edits)
    }

    /// `open` starts the hash on Windows, and defers it on unix.
    ///
    /// On Windows a document is a copy, so another program can rewrite the
    /// file after open, and a hash deferred past that would describe the new
    /// file (issue #7; see `Edits::open`). On unix the deferral stands. One
    /// test on both platforms, so a `--list` diff shows no gap.
    #[test]
    fn the_hash_starts_at_open_only_where_the_document_is_a_copy() {
        let dir = std::env::temp_dir().join(format!("tpdf-wake-at-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("source.bin");
        std::fs::write(&file, b"the bytes the reader sees").expect("write");
        let edits = Edits::default();
        edits.open(
            1,
            3,
            Some(Opened::new(
                std::fs::File::open(&file).expect("open the subject"),
                file.clone(),
            )),
        );
        assert_eq!(
            edits.hashing_started(1),
            Some(crate::worker_shm::DOCUMENTS_ARE_COPIED)
        );
        if crate::worker_shm::DOCUMENTS_ARE_COPIED {
            // Waited for before the rewrite, so this checks the hash is of the
            // opened bytes rather than racing the thread.
            let taken = edits.opened_as(1).flatten().expect("a fingerprint");
            std::fs::write(&file, b"a different file").expect("rewrite");
            assert_eq!(taken.same_bytes_as(&file), Some(false));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A deferred open starts no hash.
    ///
    /// The whole of the deferral: hashing reads the file end to end --- 452 ms
    /// cold on the 337 MB scan fixture --- and doing it here put that read on the
    /// wire while the first page was being drawn. Nothing needs the answer until
    /// a save. `open` defers on unix only; see the test above.
    #[test]
    fn opening_a_document_does_not_start_the_hash() {
        let (_file, edits) = with_a_file("open");
        assert_eq!(
            edits.hashing_started(1),
            Some(false),
            "opening a document must not read it end to end"
        );
    }

    /// Every method that changes the model starts it.
    ///
    /// **Enumerated rather than sampled**, because `edits.rs` has no chokepoint:
    /// individual mutators take the lock themselves, so a trigger written at
    /// one of them covers one of them --- the shape `docs/TRAPS.md` records as *a
    /// check bound to one caller covers only that caller*. Each runs against its
    /// own freshly opened document, so one that woke the hash cannot hide
    /// another that did not.
    ///
    /// The calls are allowed to fail: several refuse on a document with no such
    /// mark or no such page, and refusing is still the reader being present. What
    /// is asserted is the wake, not the outcome.
    #[test]
    fn every_edit_starts_the_hash() {
        type Drive = (&'static str, fn(&Edits) -> ());
        let drives: &[Drive] = &[
            ("order_tabs", |e| drop(e.order_tabs(1))),
            ("refit", |e| {
                drop(e.refit_at_scale(1, 1, Default::default(), 1.))
            }),
            ("reshape", |e| drop(e.reshape(1, 1, [1., 2., 3., 4.]))),
            ("arrange", |e| drop(e.arrange(1, Vec::new(), 1))),
            ("resize_signature", |e| drop(e.resize_signature(1, 1, 40.))),
            ("import", |e| {
                drop(e.import(1, None, other_file(1), vec![0], 40))
            }),
            ("replace_text", |e| {
                drop(e.replace_text(1, 1, a_change(0, "edited")))
            }),
            ("fill", |e| {
                drop(e.fill(1, (1, 0), forms::Value::Text("answer".into())))
            }),
            ("refield", |e| drop(e.refield(1, Vec::new(), 0))),
            ("rotate", |e| drop(e.rotate(1, 1, 1))),
            ("crop", |e| drop(e.crop(1, 1, None))),
            ("delete", |e| drop(e.delete(1, 1))),
            ("move_page", |e| drop(e.move_page(1, 1, None))),
            ("insert", |e| drop(e.insert(1, None, [612.0, 792.0]))),
            ("annotate", |e| {
                drop(e.annotate(
                    1,
                    NewMark {
                        kind: MarkKind::Highlight,
                        page: 1,
                        quads: vec![0.0, 0.0, 1.0, 1.0],
                        strokes: Vec::new(),
                        stamp: None,
                        field: None,
                        image: None,
                        reply_to: None,
                        color: [1.0, 1.0, 0.0],
                        author: String::new(),
                        note: Default::default(),
                        width: 1.0,
                    },
                    String::new(),
                ))
            }),
            ("unannotate", |e| drop(e.unannotate(1, 1, 0))),
            ("redact", |e| drop(e.redact(1, 1, [0.0, 0.0, 1.0, 1.0]))),
            ("unredact", |e| drop(e.unredact(1, 1))),
            ("erase", |e| drop(e.erase(1, 1, Vec::new(), 0))),
            ("renote", |e| drop(e.renote(1, 1, Default::default()))),
            ("rewrite", |e| {
                drop(e.rewrite(1, (1, 0), 1, Default::default(), String::new()))
            }),
            ("discard", |e| drop(e.discard(1, (1, 0), 1))),
            ("recolor", |e| drop(e.recolor(1, 1, [0.0, 0.0, 0.0]))),
            ("displace", |e| drop(e.displace(1, 1, 1.0, 1.0))),
            ("undo", |e| drop(e.undo(1))),
            ("redo", |e| drop(e.redo(1))),
        ];
        for (name, drive) in drives {
            let (_file, edits) = with_a_file(name);
            assert_eq!(edits.hashing_started(1), Some(false), "{name}: before");
            drive(&edits);
            assert_eq!(
                edits.hashing_started(1),
                Some(true),
                "{name} left the fingerprint unstarted, so a save after it pays \
                 the whole read"
            );
        }
    }

    /// The watch's baseline is there from the open, and reading it reads no file.
    ///
    /// Both halves matter. The stamp has to be of the handle the document was
    /// opened through, so it is compared here against a `stat` taken before
    /// anything else touched the file; and asking for it must not start the
    /// hash, because the window asks every second from the moment a document
    /// opens.
    #[test]
    fn the_stamp_is_taken_at_open_and_reading_it_does_not_start_the_hash() {
        let (file, edits) = with_a_file("stamp");
        let expected = crate::fingerprint::stamp(&std::fs::metadata(&file).expect("stat"));
        assert_eq!(edits.stamp_at_open(1), Some(expected));
        assert_eq!(edits.hashing_started(1), Some(false));
        assert_eq!(edits.stamp_at_open(2), None, "no such document");

        edits.open_deferred(3, 1, None);
        assert_eq!(edits.stamp_at_open(3), None, "a document with no file");
    }

    /// Looking at a document is not editing one.
    ///
    /// The control, and the direction that decides whether the deferral is worth
    /// anything: the frontend asks for the state the instant a document opens, so
    /// a wake here would put the read back exactly where it was taken from.
    #[test]
    fn reading_the_state_does_not_start_the_hash() {
        let (_file, edits) = with_a_file("state");
        edits.state(1).expect("the document is open");
        assert_eq!(edits.hashing_started(1), Some(false));
    }

    /// A save starts it and waits for it.
    ///
    /// The half the deferral must not lose: whatever else happened, a caller
    /// asking for the fingerprint gets one rather than `None` --- and `None` is
    /// what a document whose hash was never started would answer, which every
    /// save treats as a refusal.
    #[test]
    fn a_save_starts_the_hash_and_waits_for_it() {
        let (file, edits) = with_a_file("save");
        assert_eq!(edits.hashing_started(1), Some(false));
        let taken = edits.opened_as(1).expect("the document is open");
        assert!(
            taken.is_some(),
            "a save has to be given the fingerprint, not a refusal"
        );
        assert_eq!(edits.hashing_started(1), Some(true));
        assert_eq!(
            taken,
            Fingerprint::of(&file).ok(),
            "and it has to be this file's"
        );
    }

    /// A file rewritten between the open and the hash gets no fingerprint.
    ///
    /// The gap the deferral leaves: the hash reads the file at the first edit,
    /// and a program that rewrote it before then would have its bytes recorded
    /// as what the reader opened. The watch would call the file unchanged and
    /// a save would replay the edits onto it. Two rewrites, because they fail
    /// to different halves of the stamp: a new length, and the same length
    /// with only the modification time moved.
    #[test]
    fn a_file_rewritten_before_the_hash_is_refused_and_reported_as_changed() {
        let (file, edits) = with_a_file("moved-length");
        std::fs::write(&file, b"a longer set of bytes").expect("rewrite");
        assert_eq!(
            edits.opened_as(1),
            Some(None),
            "no fingerprint of the new bytes"
        );
        assert!(edits.moved_before_fingerprint(1));
        assert!(edits.plan(1).unwrap().source_moved);
        assert_eq!(
            edits.file_differs(1, &file),
            Some(true),
            "and the watch is told"
        );

        let (file, edits) = with_a_file("moved-time");
        let later = std::fs::metadata(&file)
            .expect("stat")
            .modified()
            .expect("mtime")
            + std::time::Duration::from_secs(60);
        // Ten bytes, as `with_a_file` writes, so only the time can tell.
        std::fs::write(&file, b"SOME BYTES").expect("same length");
        assert_eq!(std::fs::metadata(&file).expect("stat").len(), 10);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .and_then(|f| f.set_modified(later))
            .expect("move the time");
        assert_eq!(edits.opened_as(1), Some(None));
        assert_eq!(edits.file_differs(1, &file), Some(true));
    }

    /// The control for the test above: a file nobody touched, and one
    /// renamed over the path, keep their fingerprint.
    ///
    /// Without the first, a check that refused every deferred hash would pass
    /// the test above. The second is the common way to replace a file, and the
    /// handle still names the one the reader opened, so its hash is right and
    /// must stand; the watch still sees the new file at the path.
    #[test]
    fn an_untouched_or_renamed_over_file_keeps_its_fingerprint() {
        let (file, edits) = with_a_file("unmoved");
        assert!(edits.opened_as(1).flatten().is_some());
        assert!(!edits.moved_before_fingerprint(1));
        assert_eq!(edits.file_differs(1, &file), Some(false));

        let (file, edits) = with_a_file("renamed-over");
        let staged = file.with_extension("new");
        std::fs::write(&staged, b"a replacement").expect("stage");
        std::fs::rename(&staged, &file).expect("rename over");
        let taken = edits
            .opened_as(1)
            .flatten()
            .expect("the opened file's fingerprint");
        assert!(!edits.moved_before_fingerprint(1));
        // Of the bytes `with_a_file` wrote, which only the handle still reaches.
        let original: [u8; 32] = {
            use sha2::Digest;
            sha2::Sha256::digest(b"some bytes").into()
        };
        assert_eq!(taken.digest, original);
        assert_eq!(
            edits.file_differs(1, &file),
            Some(true),
            "the path is a new file"
        );
    }

    /// Waking twice hashes once.
    #[test]
    fn waking_a_second_time_starts_nothing() {
        let (_file, edits) = with_a_file("twice");
        edits.wake(1);
        let first = edits.opened_as(1).expect("open");
        edits.wake(1);
        assert_eq!(edits.opened_as(1).expect("open"), first);
    }

    /// A panic while fingerprinting must refuse the save, not block it.
    ///
    /// `opened_as` is a `OnceLock` with exactly one writer, and its reader is
    /// `OnceLock::wait` --- so a hashing thread that unwinds before it writes
    /// does not lose a fingerprint, it parks every later `plan()` and every save
    /// for that document until the process ends, with nothing printed and
    /// nothing to see. `None` is the answer an unreadable file already produces
    /// and every caller already treats as a refusal.
    #[test]
    fn a_fingerprint_that_panics_answers_none_rather_than_unwinding() {
        // The panic message would otherwise go to stderr and read as a failing
        // test in a passing run.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let taken = super::answered(|| panic!("the hash gave up"));
        std::panic::set_hook(previous);
        assert!(taken.is_none(), "a panic has to become a refusal");
    }

    /// The control: an answer that arrives is passed through untouched.
    ///
    /// Without it, an `answered` that returned `None` unconditionally would pass
    /// the test above and refuse every save in the application.
    #[test]
    fn a_fingerprint_that_succeeds_is_passed_through() {
        let file = std::env::temp_dir().join(format!("tpdf-answered-{}", std::process::id()));
        std::fs::write(&file, b"some bytes").expect("write");
        let real = Fingerprint::of(&file).expect("fingerprint");
        let taken = super::answered(|| Some(real.clone()));
        let _ = std::fs::remove_file(&file);
        assert_eq!(taken, Some(real), "a successful hash must reach the cell");
    }

    /// A plan waits for the fingerprint the open started, rather than racing it.
    ///
    /// The open deliberately returns before the hash is done --- it costs 452 ms
    /// on the 337 MB fixture and the cold-start budget is 300 ms --- so the whole
    /// design rests on the wait being somewhere. If `plan` did not wait, a save
    /// issued promptly after an open would see no fingerprint and refuse with
    /// "could not record", which reads as a broken file rather than as a race.
    #[test]
    fn a_plan_carries_the_fingerprint_the_open_started() {
        let dir = std::env::temp_dir().join(format!("tpdf-edits-fp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("source.bin");
        std::fs::write(&file, b"some bytes").expect("write");

        let edits = Edits::default();
        edits.open(
            1,
            2,
            Some(Opened::new(
                std::fs::File::open(&file).expect("open the subject"),
                file.clone(),
            )),
        );
        let plan = edits.plan(1).expect("plan");
        assert!(
            plan.opened_as.is_some(),
            "the plan must carry what the file was, not race the thread that read it"
        );
        assert_eq!(plan.opened_as.expect("some").len, 10);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The fingerprint is of the handle the open was given, not of the name.
    ///
    /// The wiring half of `Fingerprint::of_open`'s own test, one layer up, and
    /// the layer where the race actually is: the hash runs on a thread while the
    /// render service maps the document, so a hash taken by name is a second
    /// lookup with a whole open in between. A file replaced in that window by a
    /// revision with the same page count passes every guard a save has --- and
    /// this one arranges the same length as well, so nothing cheap can tell them
    /// apart either.
    #[test]
    fn the_fingerprint_is_of_the_handle_the_open_was_given() {
        let dir = std::env::temp_dir().join(format!("tpdf-edits-handed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("source.bin");
        std::fs::write(&file, b"some bytes").expect("write");
        // A copy kept out of the way, so the expected answer is derived from the
        // original bytes rather than restated as a digest nobody can read.
        let original = dir.join("original.bin");
        std::fs::write(&original, b"some bytes").expect("write");

        let handle = std::fs::File::open(&file).expect("open the document");

        // Something else replaces the name, keeping the length.
        let replacement = dir.join("replacement.bin");
        std::fs::write(&replacement, b"SOME BYTES").expect("write");
        std::fs::rename(&replacement, &file).expect("replace the name");

        let edits = Edits::default();
        edits.open(1, 2, Some(Opened::new(handle, file.clone())));
        let taken = edits
            .plan(1)
            .expect("plan")
            .opened_as
            .expect("a fingerprint was recorded");

        let expected = Fingerprint::of(&original).expect("hash the original bytes");
        assert_eq!(
            taken.digest, expected.digest,
            "the model has to record what the reader is looking at"
        );
        let now = Fingerprint::of(&file).expect("hash what the name reaches");
        assert!(edits.matches_output(1, expected.digest));
        assert!(!edits.matches_output(1, now.digest));
        assert_ne!(
            taken.digest, now.digest,
            "and the name reaches something else --- without this the test passes on a \
             fingerprint taken by name"
        );
        assert_eq!(
            taken.len, now.len,
            "the two are the same length, deliberately"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A document opened with no path settles immediately rather than hanging.
    ///
    /// The control for the test above, and it is the one that would fail as a
    /// **hang** rather than as a red test: nothing starts a thread here, so a cell
    /// nobody sets would leave every later `plan` waiting for ever. `docs/TRAPS.md`
    /// has that shape twice --- a check whose failure mode is a wait cannot fail.
    #[test]
    fn a_document_with_no_path_plans_with_no_fingerprint_and_does_not_wait() {
        let edits = Edits::default();
        edits.open(1, 2, None);
        let plan = edits.plan(1).expect("plan");
        assert!(plan.opened_as.is_none());
    }
    use super::*;
    use std::path::Path;

    #[test]
    fn late_webview_opens_are_discarded_and_new_handles_survive_cleanup() {
        let edits = Edits::default();
        let closed = std::cell::RefCell::new(Vec::new());
        let hold = |id| crate::imports::Held::new(id, |id| closed.borrow_mut().push(id));
        let old = edits.webview_generation();
        let late = hold(2);
        assert!(edits.register_webview_open(old, hold(1), 1, None));
        let imported = edits.import(1, None, other_file(2), vec![0], 40).unwrap();
        assert_eq!(imported.spare, None);
        let prepared = edits.prepare_import(1, another_file(2), 41).unwrap();
        assert_eq!(prepared.replaced, None);
        let (released, mut handles) = edits.release_webview();
        handles.sort_unstable();
        assert_eq!((released, handles), (1, vec![1, 40, 41]));
        assert!(edits.register_webview_open(edits.webview_generation(), hold(3), 1, None));
        assert!(!edits.register_webview_open(old, late, 1, None));
        assert_eq!(closed.into_inner(), [2]);
        assert!(!edits.is_open(1) && !edits.is_open(2) && edits.is_open(3));
    }

    /// A three-page document with a model, and its handle.
    fn opened() -> Edits {
        let edits = Edits::default();
        edits.open(7, 3, None);
        edits
    }

    #[test]
    fn powerpoint_copy_requires_a_saved_document_even_for_a_pending_redaction() {
        let edits = opened();
        let page = edits.state(7).unwrap().pages[0].id;
        edits.require_saved_page_copy(7).unwrap();
        edits.redact(7, page, REGION).unwrap();
        assert!(edits
            .require_saved_page_copy(7)
            .unwrap_err()
            .contains("Save your changes"));
        edits.undo(7).unwrap();
        edits.require_saved_page_copy(7).unwrap();
        assert!(edits.require_saved_page_copy(8).is_err());
    }

    /// An inserted page reaches the reply as a page with no baseline number, and
    /// the pages around it keep theirs.
    ///
    /// **The neighbours are the half a length check cannot make**: a reply of
    /// four pages is what a correct insert and a duplicated slot both produce.
    #[test]
    fn an_inserted_page_arrives_in_the_reply_with_no_baseline_number() {
        let edits = opened();
        let before = edits.state(7).expect("open").pages;
        let state = edits
            .insert(7, Some(before[1].id), [200.0, 400.0])
            .expect("insert");

        assert_eq!(state.pages.len(), 4);
        assert_eq!(
            state.pages[2].source,
            PageSource::Blank(Size {
                width: 200.0,
                height: 400.0
            })
        );
        assert_eq!(
            state
                .pages
                .iter()
                .enumerate()
                .filter(|(at, _)| *at != 2)
                .map(|(_, page)| page.source)
                .collect::<Vec<_>>(),
            vec![
                PageSource::Baseline(0),
                PageSource::Baseline(1),
                PageSource::Baseline(2)
            ],
            "the file's own pages keep their numbers and their order"
        );
        assert!(
            state.pages[2].id > before[2].id,
            "a made page gets an id no baseline page has"
        );
    }

    /// The size is refused by this layer when it is not a number, and by the
    /// model when it encloses no area.
    ///
    /// Two refusals rather than one, and neither is redundant: `NaN` fails both,
    /// and only the one here can say which number was wrong.
    #[test]
    fn a_page_size_that_is_not_two_positive_numbers_is_refused() {
        let edits = opened();
        let why = edits
            .insert(7, None, [f64::INFINITY, 400.0])
            .expect_err("an infinite width");
        assert!(why.contains("inf"), "{why}");

        let why = edits
            .insert(7, None, [0.0, 400.0])
            .expect_err("a width of nothing");
        assert!(why.contains("width and a height"), "{why}");

        assert_eq!(
            edits.state(7).expect("state").pages.len(),
            3,
            "neither refusal inserted anything"
        );
    }

    /// A plan carrying a made page is neither the file nor an append.
    #[test]
    fn a_plan_with_an_inserted_page_is_not_the_file_and_cannot_be_appended() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits
            .annotate(7, a_mark(pages[0].id), "D:20260830120000Z".into())
            .expect("a mark, so the plan would otherwise be appendable");
        assert!(
            edits.plan(7).expect("plan").is_appendable(),
            "the control: marks alone are an append"
        );

        edits.insert(7, None, [200.0, 400.0]).expect("insert");
        let plan = edits.plan(7).expect("plan");
        assert!(!plan.is_appendable(), "an append cannot create a page");
        assert!(!plan.is_identity(), "and this is not the file either");
    }

    /// A document with its last page deleted and a blank one put on the end is
    /// still not the file.
    ///
    /// **Every other clause of `pages_are_the_file` has to hold, or this proves
    /// nothing**, and getting there took two tries. That predicate asks whether
    /// the list is as long as the file and whether each entry is the file's page
    /// at that position. An insert alone never reaches the second question,
    /// because it makes the list longer --- so a mutation teaching that question
    /// to accept a page tpdf made survived, its neighbour having refused the
    /// input first. A deletion *and* an insert fixes the length; but delete the
    /// middle page and every surviving page shifts down one, so they break the
    /// predicate on their own and the mutation survives again.
    ///
    /// Deleting the **last** page and appending the blank one is the one
    /// arrangement where the file's own pages are all still at their own
    /// indices, so the made page is the only thing left that can answer the
    /// question. That is the trap about a fixture where the right rule and the
    /// wrong rule agree, met twice in one increment.
    ///
    /// What it would cost is not academic. `is_identity` decides whether a print
    /// job hands the printer the file on disk byte for byte --- so this reader
    /// would get the original document out of the printer, with neither edit on
    /// it and nothing saying so.
    #[test]
    fn a_deletion_and_an_insert_together_are_still_not_the_file_on_disk() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        let after = edits.delete(7, pages[2].id).expect("delete the last page");
        let last = after.pages[1].id;
        let state = edits
            .insert(7, Some(last), [200.0, 400.0])
            .expect("insert a blank one on the end");
        assert_eq!(
            state.pages.len(),
            3,
            "the premise: as many pages as the file has, so the length check passes"
        );
        assert_eq!(
            sources(&state.pages[..2]),
            vec![0, 1],
            "and the file's own pages are still at their own indices, so nothing \
             but the made page can answer"
        );

        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.baseline, 3);
        assert!(!plan.is_identity(), "a page tpdf made is not the file's");
        assert!(!plan.is_appendable());
    }

    /// A file record for an import, naming a path nothing opens.
    fn other_file(pages: u32) -> crate::docmodel::SourceFile {
        crate::docmodel::SourceFile {
            path: "/nonexistent/other.pdf".into(),
            fingerprint: Fingerprint {
                len: 1000,
                modified_ns: None,
                digest: [7; 32],
            },
            pages,
        }
    }

    /// A plan built from a model holding an imported page names the file once,
    /// with its path and fingerprint, and is neither the file nor an append.
    ///
    /// The shape is the one where only the imported page can answer
    /// `pages_are_the_file`: the last page deleted and one page of the other
    /// file put in its place, so the length agrees and the file's own pages are
    /// at their own indices --- `a_deletion_and_an_insert_together_...`'s
    /// fixture, for the third variant. A mark beside it is what would make the
    /// plan an append if that answer were wrong.
    #[test]
    fn a_plan_holding_a_page_of_another_file_names_the_file_and_is_no_append() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits
            .annotate(7, a_mark(pages[0].id), "D:20260919120000Z".into())
            .expect("a mark");
        let after = edits.delete(7, pages[2].id).expect("delete the last page");
        let state = edits
            .import(7, Some(after.pages[1].id), other_file(4), vec![2, 3], 40)
            .expect("import two pages")
            .state;
        edits
            .delete(7, state.pages[3].id)
            .expect("keep one of them, so the length is the file's");

        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.pages.len(), 3, "the premise: as long as the file");
        assert!(!plan.is_appendable());
        assert!(!plan.is_identity());
        assert_eq!(plan.sources.len(), 1);
        assert_eq!(plan.sources[0].path, Path::new("/nonexistent/other.pdf"));
        assert_eq!(
            plan.sources[0].opened_as.as_ref().map(|f| f.digest),
            Some([7; 32])
        );

        let subset = edits.plan_subset(7, &[0, 1]).expect("the file's own pages");
        assert!(
            subset.sources.is_empty(),
            "an extract of the opened file's pages reads no other file"
        );
    }

    /// A replacement addressed at page `page` of whichever document, with a
    /// replacement long enough to tell two of them apart.
    fn a_change(page: u32, replacement: &str) -> crate::textedit::Change {
        crate::textedit::Change {
            layout: None,
            page,
            revision: vec![1; 32],
            operator: 3,
            original: "SYNTHETIC ORIGINAL TEXT".into(),
            replacement: replacement.into(),
        }
    }

    #[test]
    fn what_one_find_and_replace_changed_is_one_step() {
        let edits = opened();
        let pages: Vec<u64> = edits
            .state(7)
            .expect("open")
            .pages
            .iter()
            .map(|page| page.id)
            .collect();
        let other = |operator| crate::textedit::Change {
            operator,
            ..a_change(0, "SECOND")
        };
        edits
            .replace_text(7, pages[0], a_change(0, "TYPED"))
            .expect("typed");
        let (state, taken) = edits
            .replace_texts(
                7,
                vec![
                    (pages[0], a_change(0, "FIRST")),
                    // Page 1 of the file under the id of page 0: refused, and
                    // the others stand.
                    (pages[0], a_change(1, "ELSEWHERE")),
                    (pages[0], other(9)),
                    (pages[1], a_change(1, "THIRD")),
                ],
                5,
            )
            .expect("taken");
        assert_eq!(state.text_edits.len(), 3);
        assert_eq!(
            taken.iter().map(Result::is_ok).collect::<Vec<_>>(),
            [true, false, true, true]
        );
        // One undo takes all of it back, to what was typed before.
        let state = edits.undo(7).expect("undone");
        assert_eq!(state.text_edits.len(), 1);
        assert_eq!(state.text_edits[0].change.replacement, "TYPED");
        let state = edits.redo(7).expect("redone");
        assert_eq!(state.text_edits.len(), 3);
        let state = edits.undo(7).expect("undone");
        assert!(state.can_undo);
        // Nothing to change is no step at all.
        let (state, taken) = edits.replace_texts(7, Vec::new(), 6).expect("nothing");
        assert!(taken.is_empty());
        assert!(state.can_redo);
    }

    /// The renderer asks by **render handle**, and a handle that is an
    /// imported file's answers with that file's replacements --- addressed by
    /// its own page numbers, and without the opened document's.
    ///
    /// **The premise is the collision**: both edits are page 0, so a lookup
    /// that answered the same list for both handles would draw each file's
    /// page 0 with the other's words and nothing would say so.
    #[test]
    fn a_source_handle_answers_with_that_files_replacements() {
        let edits = opened();
        let own = edits.state(7).expect("open").pages[0].id;
        let placed = edits
            .import(7, Some(own), other_file(2), vec![0], 40)
            .expect("import")
            .state
            .pages[1]
            .id;
        // **A second file, and it is not decoration.** With one imported file
        // every comparison of "which file is this replacement addressed in"
        // has only one answer, so a filter that dropped the file and kept the
        // page number would agree with a correct one on every case. Both
        // files' page 0 is edited here, so the two are told apart or they are
        // not.
        let elsewhere = edits
            .import(7, Some(placed), another_file(2), vec![0], 41)
            .expect("a second file")
            .state
            .pages[2]
            .id;
        edits
            .replace_text(7, own, a_change(0, "OPENED"))
            .expect("the opened file's page 0");
        edits
            .replace_text(7, placed, a_change(0, "IMPORTED"))
            .expect("the other file's page 0");
        edits
            .replace_text(7, elsewhere, a_change(0, "ELSEWHERE"))
            .expect("the second file's page 0");

        let opened_side = edits.render_changes(7);
        assert_eq!(
            opened_side
                .iter()
                .map(|change| change.replacement.as_str())
                .collect::<Vec<_>>(),
            vec!["OPENED"],
            "the opened document's handle answers with its own pages only"
        );
        let other_side = edits.render_changes(40);
        assert_eq!(
            other_side
                .iter()
                .map(|change| (change.page, change.replacement.as_str()))
                .collect::<Vec<_>>(),
            vec![(0, "IMPORTED")],
            "the other file's handle answers with that file's page numbers"
        );
        assert_eq!(
            edits
                .render_changes(41)
                .iter()
                .map(|change| change.replacement.as_str())
                .collect::<Vec<_>>(),
            vec!["ELSEWHERE"],
            "and the second file's handle answers with the second file's"
        );
        // A handle nobody opened and nobody imported from answers nothing,
        // rather than falling through to the document that happens to exist.
        assert!(edits.render_changes(42).is_empty());

        // And the plan carries both, each still naming its own document.
        let plan = edits.plan(7).expect("plan");
        let mut carried: Vec<(Option<u32>, &str)> = plan
            .text_edits
            .iter()
            .map(|edit| (edit.source, edit.change.replacement.as_str()))
            .collect();
        carried.sort();
        assert_eq!(
            carried,
            vec![
                (None, "OPENED"),
                (Some(1), "IMPORTED"),
                (Some(2), "ELSEWHERE")
            ]
        );
        // An extract of the opened document's own pages leaves the other
        // file's replacement behind with the page it belongs to --- the
        // filter is by file as well as by page number, and both entries are
        // page 0.
        let subset = edits.plan_subset(7, &[0]).expect("the opened page alone");
        assert_eq!(
            subset
                .text_edits
                .iter()
                .map(|edit| (edit.source, edit.change.replacement.as_str()))
                .collect::<Vec<_>>(),
            vec![(None, "OPENED")]
        );
        let subset = edits.plan_subset(7, &[1]).expect("the inserted page alone");
        assert_eq!(
            subset
                .text_edits
                .iter()
                .map(|edit| (edit.source, edit.change.replacement.as_str()))
                .collect::<Vec<_>>(),
            vec![(Some(1), "IMPORTED")],
            "one file's page 0, not the other file's page 0 beside it"
        );
        let subset = edits.plan_subset(7, &[2]).expect("the second file's page");
        assert_eq!(
            subset
                .text_edits
                .iter()
                .map(|edit| (edit.source, edit.change.replacement.as_str()))
                .collect::<Vec<_>>(),
            vec![(Some(2), "ELSEWHERE")]
        );
    }

    /// A second file record, with other bytes and another name.
    fn another_file(pages: u32) -> crate::docmodel::SourceFile {
        let mut file = other_file(pages);
        file.path = "/nonexistent/third.pdf".into();
        file.fingerprint.digest = [9; 32];
        file
    }

    /// An import records the handle its pages are drawn from, and the reply
    /// names it beside the pages that need it.
    ///
    /// The join the frontend makes: an imported page names a file by the
    /// model's id, and `sources` is the one place that id meets a handle.
    #[test]
    fn an_import_answers_the_handle_its_pages_are_drawn_from() {
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        let imported = edits
            .import(7, Some(first), other_file(2), vec![1, 0], 40)
            .expect("import");
        assert_eq!(
            imported.spare, None,
            "the first import of a file keeps its handle"
        );
        let state = imported.state;
        let PageSource::Imported { source, page } = state.pages[1].source else {
            panic!("slot 1 is the first imported page: {:?}", state.pages[1]);
        };
        assert_eq!(
            page, 1,
            "the page of the other file, not a page of this one"
        );
        assert_eq!(
            state.sources,
            vec![SourceView {
                source: source.get(),
                doc: 40
            }]
        );
        assert_eq!(
            edits.state(7).expect("state").sources,
            state.sources,
            "every reply carries it, not only the import's"
        );
        assert!(
            edits.state(7).expect("state").pages.len() == 5,
            "the premise: two pages were placed"
        );
    }

    /// Undoing an import keeps its handle, and closing the document releases it.
    ///
    /// **The redo tail still names the file**, so a handle released at undo
    /// would leave redo drawing pages from a pool that is gone. The close is the
    /// one place the handle ends.
    #[test]
    fn editing_an_imported_comment_explains_how_to_make_it_editable() {
        let edits = opened();
        let added = edits.import(7, None, other_file(1), vec![0], 40).unwrap();
        let page = added
            .state
            .pages
            .iter()
            .find(|page| matches!(page.source, PageSource::Imported { .. }))
            .unwrap()
            .id;
        let why = edits
            .rewrite(7, (2, 0), page, "comment".into(), stamped())
            .unwrap_err();
        assert!(why.contains("Comments from an inserted document"));
        assert!(why.contains("Save and reopen"));
    }

    #[test]
    fn branching_after_an_undone_import_releases_just_its_abandoned_handle() {
        let edits = opened();
        let released = Arc::new(Mutex::new(Vec::new()));
        let closed = Arc::clone(&released);
        edits.release_abandoned_sources_with(move |handle| closed.lock().unwrap().push(handle));
        let original = edits.state(7).unwrap().pages[0].id;
        assert!(edits
            .import(7, None, other_file(1), vec![0], 40)
            .unwrap()
            .spare
            .is_none());
        edits.undo(7).unwrap();
        assert!(released.lock().unwrap().is_empty());
        let branched = edits.rotate(7, original, 1).unwrap();
        assert!(!branched.can_redo && branched.sources.is_empty());
        assert_eq!(*released.lock().unwrap(), [40]);
        assert!(edits
            .import(7, None, other_file(1), vec![0], 41)
            .unwrap()
            .spare
            .is_none());
        assert_eq!(edits.close(7), [41]);
        assert_eq!(*released.lock().unwrap(), [40]);
    }

    #[test]
    fn undoing_an_import_keeps_the_handle_and_closing_releases_it() {
        let edits = opened();
        assert_eq!(
            edits
                .import(7, None, other_file(1), vec![0], 40)
                .expect("import")
                .spare,
            None
        );
        let undone = edits.undo(7).expect("undo");
        assert_eq!(undone.pages.len(), 3, "the premise: the page is gone");
        assert_eq!(
            undone
                .sources
                .iter()
                .map(|view| view.doc)
                .collect::<Vec<_>>(),
            vec![40],
            "undo keeps the handle for redo"
        );
        let redone = edits.redo(7).expect("redo");
        assert_eq!(redone.pages.len(), 4);
        assert_eq!(
            redone.sources, undone.sources,
            "redo draws through the same one"
        );

        assert_eq!(
            edits.close(7),
            vec![40],
            "the close hands it back to be released"
        );
        assert!(edits.close(7).is_empty(), "and only once");
    }

    /// Two files are two handles, and a close hands back both.
    #[test]
    fn closing_a_document_hands_back_every_file_it_imported_from() {
        let edits = opened();
        assert_eq!(
            edits
                .import(7, None, other_file(1), vec![0], 41)
                .expect("the first file")
                .spare,
            None
        );
        assert_eq!(
            edits
                .import(7, None, another_file(1), vec![0], 40)
                .expect("the second")
                .spare,
            None
        );
        assert_eq!(edits.state(7).expect("state").sources.len(), 2);
        assert_eq!(edits.close(7), vec![40, 41]);
    }

    /// The same file imported twice reuses its handle and gives the new one back.
    ///
    /// The model reuses its id for the same bytes, so the pages already on
    /// screen are drawn through the first handle; recording the second would
    /// either orphan the first or send those pages somewhere new mid-scroll.
    #[test]
    fn importing_the_same_file_again_hands_back_the_second_handle() {
        let edits = opened();
        assert_eq!(
            edits
                .import(7, None, other_file(2), vec![0], 40)
                .expect("first")
                .spare,
            None
        );
        let again = edits
            .import(7, None, other_file(2), vec![1], 41)
            .expect("again");
        assert_eq!(
            again.spare,
            Some(41),
            "the second handle is the caller's to release"
        );
        assert_eq!(
            again
                .state
                .sources
                .iter()
                .map(|view| view.doc)
                .collect::<Vec<_>>(),
            vec![40],
            "and the first is still the one drawn through"
        );
        assert_eq!(edits.close(7), vec![40]);
    }

    /// A refused import records nothing, so the caller still owns the handle.
    #[test]
    fn a_refused_import_records_no_handle() {
        let edits = opened();
        let why = edits
            .import(7, None, other_file(2), vec![2], 40)
            .expect_err("page 2 of a two-page file");
        assert!(!why.is_empty());
        assert!(edits.state(7).expect("state").sources.is_empty());
        assert!(edits.close(7).is_empty(), "nothing to release twice");
        assert!(
            edits.import(8, None, other_file(2), vec![0], 40).is_err(),
            "a document that is not open refuses too"
        );
    }

    /// A recorder for the handles a commit releases.
    fn releases() -> (
        std::rc::Rc<std::cell::RefCell<Vec<u32>>>,
        impl FnOnce(u32) + Clone,
    ) {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let pushing = std::rc::Rc::clone(&seen);
        (seen, move |id| pushing.borrow_mut().push(id))
    }

    /// A file waiting for its pages is handed back when its document closes.
    ///
    /// The case the pending slot exists for: a reader who closes the tab while
    /// the range question is open has no other route to that pool.
    #[test]
    fn closing_a_document_releases_the_file_waiting_for_its_pages() {
        let edits = opened();
        let prepared = edits.prepare_import(7, other_file(4), 40).expect("prepare");
        assert_eq!(prepared.replaced, None);
        assert_eq!(
            edits.state(7).expect("state").pages.len(),
            3,
            "a prepare places nothing"
        );
        assert_eq!(edits.close(7), vec![40]);
        assert!(edits.close(7).is_empty(), "and only once");
    }

    /// A second prepare hands the first file back, and its id stops working.
    #[test]
    fn a_second_prepare_replaces_the_first_and_hands_it_back() {
        let edits = opened();
        let first = edits.prepare_import(7, other_file(4), 40).expect("first");
        let second = edits
            .prepare_import(7, another_file(2), 41)
            .expect("second");
        assert_eq!(second.replaced, Some(40), "the caller releases the first");
        assert_ne!(first.pending, second.pending);
        let (released, release) = releases();
        assert!(
            edits
                .commit_import(7, first.pending, None, vec![0], release)
                .is_err(),
            "an answer to the replaced question is refused"
        );
        assert!(released.borrow().is_empty(), "and releases nothing");
        assert_eq!(edits.close(7), vec![41], "the second is still waiting");
    }

    /// A cancel hands the file back once, and never a newer one.
    #[test]
    fn a_cancel_hands_back_the_file_it_names_and_only_that_one() {
        let edits = opened();
        let first = edits.prepare_import(7, other_file(4), 40).expect("first");
        assert_eq!(edits.cancel_import(7, first.pending), Some(40));
        assert_eq!(edits.cancel_import(7, first.pending), None, "only once");
        let second = edits.prepare_import(7, other_file(4), 41).expect("second");
        assert_eq!(
            edits.cancel_import(7, first.pending),
            None,
            "a late cancel does not end the import that followed it"
        );
        assert_eq!(
            edits.cancel_import(8, second.pending),
            None,
            "nor another document's"
        );
        assert_eq!(edits.close(7), vec![41]);
    }

    /// A commit places exactly the pages named, in the order named, and ends
    /// the wait by recording the handle rather than releasing it.
    #[test]
    fn a_commit_places_exactly_the_pages_it_names() {
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        let prepared = edits.prepare_import(7, other_file(5), 40).expect("prepare");
        let (released, release) = releases();
        let state = edits
            .commit_import(7, prepared.pending, Some(first), vec![1, 2, 4], release)
            .expect("commit");
        let placed: Vec<u32> = state
            .pages
            .iter()
            .filter_map(|page| match page.source {
                PageSource::Imported { page, .. } => Some(page),
                PageSource::Baseline(_) | PageSource::Blank(_) => None,
            })
            .collect();
        assert_eq!(placed, vec![1, 2, 4], "those pages and no others");
        assert!(
            matches!(state.pages[1].source, PageSource::Imported { page: 1, .. }),
            "after the page named: {:?}",
            state.pages[1]
        );
        assert_eq!(state.pages.len(), 6);
        assert!(released.borrow().is_empty(), "the handle was recorded");
        assert_eq!(
            state
                .sources
                .iter()
                .map(|view| view.doc)
                .collect::<Vec<_>>(),
            vec![40]
        );
        assert_eq!(
            edits.cancel_import(7, prepared.pending),
            None,
            "nothing is waiting after a commit"
        );
        assert_eq!(
            edits.close(7),
            vec![40],
            "and the handle ends with the document"
        );
    }

    /// A commit the model refuses releases the file, so nothing is left waiting.
    #[test]
    fn a_refused_commit_releases_the_file() {
        let edits = opened();
        let prepared = edits.prepare_import(7, other_file(2), 40).expect("prepare");
        let (released, release) = releases();
        assert!(edits
            .commit_import(7, prepared.pending, None, vec![2], release)
            .is_err());
        assert_eq!(*released.borrow(), vec![40]);
        assert!(edits.state(7).expect("state").sources.is_empty());
        assert!(edits.close(7).is_empty(), "nothing to release twice");
    }

    /// An id nobody issued, or one for another document, is refused and leaves
    /// the waiting import alone.
    #[test]
    fn a_commit_naming_an_import_nobody_is_waiting_on_is_refused() {
        let edits = opened();
        edits.open(8, 2, None);
        let prepared = edits.prepare_import(7, other_file(2), 40).expect("prepare");
        let (released, release) = releases();
        assert!(edits
            .commit_import(7, prepared.pending + 1, None, vec![0], release.clone())
            .is_err());
        assert!(edits
            .commit_import(8, prepared.pending, None, vec![0], release.clone())
            .is_err());
        assert!(edits
            .commit_import(9, prepared.pending, None, vec![0], release)
            .is_err());
        assert!(released.borrow().is_empty());
        assert_eq!(edits.state(7).expect("state").pages.len(), 3);
        assert_eq!(edits.close(7), vec![40], "still waiting");
    }

    /// Committing a file the document already holds hands back the new handle.
    #[test]
    fn committing_a_file_already_held_releases_the_second_handle() {
        let edits = opened();
        let (released, release) = releases();
        let first = edits.prepare_import(7, other_file(2), 40).expect("first");
        edits
            .commit_import(7, first.pending, None, vec![0], release.clone())
            .expect("first commit");
        let again = edits.prepare_import(7, other_file(2), 41).expect("again");
        edits
            .commit_import(7, again.pending, None, vec![1], release)
            .expect("second commit");
        assert_eq!(*released.borrow(), vec![41]);
        assert_eq!(edits.close(7), vec![40]);
    }

    /// A prepare for a document that is not open is refused and holds nothing.
    #[test]
    fn a_prepare_for_no_document_is_refused() {
        let edits = opened();
        assert!(edits.prepare_import(8, other_file(2), 40).is_err());
        assert!(edits.close(7).is_empty());
    }

    /// The handles are in the reply and never in the plan a worker is sent.
    #[test]
    fn a_save_plan_carries_no_render_handle() {
        let edits = opened();
        assert_eq!(
            edits
                .import(7, None, other_file(1), vec![0], 40)
                .expect("import")
                .spare,
            None
        );
        let plan = edits.plan(7).expect("plan");
        let sent = serde_json::to_string(&plan).expect("serialise");
        assert!(!sent.contains("\"doc\""), "no handle crosses: {sent}");
        assert_eq!(
            plan.sources.len(),
            1,
            "the premise: the plan does name the file"
        );
    }

    /// The baseline page each slot shows, for the assertions about order.
    ///
    /// **Panics on a page tpdf made rather than skipping it**, which is what
    /// makes it usable in an assertion about an order: a helper that quietly
    /// left one out would let a test about three pages pass over two, and every
    /// test that calls this is about a document nobody has inserted into. The
    /// tests that *are* about an insert say `PageSource::Blank` themselves.
    fn sources(pages: &[PageView]) -> Vec<u32> {
        pages
            .iter()
            .map(|page| match page.source {
                PageSource::Baseline(number) => number,
                PageSource::Blank(size) => {
                    panic!("a page tpdf made has no baseline number: {size:?}")
                }
                PageSource::Imported { source, page } => {
                    panic!("page {page} of file {source:?} has no baseline number")
                }
            })
            .collect()
    }

    #[test]
    fn a_subset_plan_names_the_pages_asked_for_and_keeps_the_file_s_baseline() {
        let edits = opened();
        let plan = edits.plan_subset(7, &[0, 2]).expect("subset");
        assert_eq!(sources(&plan.pages), vec![0, 2]);
        // The baseline describes the FILE, not the selection. A plan of two
        // pages with a baseline of two would tell `write_copy` that the source
        // has two pages, which is the external-modification lie its check
        // exists to catch.
        assert_eq!(plan.baseline, 3);
    }

    #[test]
    fn a_subset_plan_carries_the_turns_the_reader_applied() {
        // Extract writes what the reader is looking at, so a page turned in the
        // working document comes out turned. Nothing else in this file would
        // notice if the subset dropped the turns: every other assertion here is
        // about which pages, not how they sit.
        let edits = opened();
        let middle = edits.state(7).expect("open").pages[1].id;
        edits.rotate(7, middle, 1).expect("rotate");
        let plan = edits.plan_subset(7, &[1]).expect("subset");
        assert_eq!(plan.pages.len(), 1);
        assert_eq!(plan.pages[0].turns, 1);
    }

    #[test]
    fn a_subset_plan_reads_the_current_order_rather_than_the_file_s() {
        // A reader who moved a page and then extracted "the first two" means
        // the two they can see. This is what makes slots the right vocabulary
        // here, and it fails loudly if the subset ever indexes the baseline.
        let edits = opened();
        let last = edits.state(7).expect("open").pages[2].id;
        edits.move_page(7, last, None).expect("move to the front");
        let plan = edits.plan_subset(7, &[0]).expect("subset");
        assert_eq!(sources(&plan.pages)[0], 2, "the moved page is now slot 0");
    }

    #[test]
    fn extracting_changes_nothing_about_the_document() {
        // The property that makes this a plan rather than a command: no journal
        // entry, nothing to undo, and not dirty.
        let edits = opened();
        let before = edits.state(7).expect("open");
        edits.plan_subset(7, &[0, 1]).expect("subset");
        let after = edits.state(7).expect("open");
        assert_eq!(before, after);
        assert!(!after.dirty);
        assert!(!after.can_undo);
    }

    #[test]
    fn an_empty_selection_is_refused_here_rather_than_by_the_writer() {
        let edits = opened();
        assert!(edits.plan_subset(7, &[]).is_err());
    }

    #[test]
    fn a_slot_past_the_end_is_refused_and_the_message_says_how_many_there_are() {
        let edits = opened();
        let why = edits.plan_subset(7, &[3]).expect_err("out of range");
        assert!(why.contains('3'), "names the count: {why}");
    }

    #[test]
    fn a_slot_named_twice_is_refused_rather_than_written_twice() {
        // The frontend deduplicates, so this can only arrive from a defect --
        // and a page written twice produces a valid PDF that nobody asked for,
        // which nothing downstream could report.
        let edits = opened();
        assert!(edits.plan_subset(7, &[0, 0]).is_err());
    }

    #[test]
    fn slots_out_of_order_are_refused_rather_than_silently_reordering() {
        // Extract produces a subset. Reordering is what Move is for, and one
        // operation quietly doing both would make `5,1` mean something no
        // reader could predict.
        let edits = opened();
        assert!(edits.plan_subset(7, &[2, 0]).is_err());
    }

    #[test]
    fn a_subset_of_every_page_in_order_is_the_document_itself() {
        // The identity check is what lets the print path hand a file over byte
        // for byte, so a full-document extract must still be recognised as one.
        let edits = opened();
        let plan = edits.plan_subset(7, &[0, 1, 2]).expect("subset");
        assert!(plan.is_identity());
    }

    #[test]
    fn a_subset_that_drops_a_page_is_not_the_document() {
        let edits = opened();
        let plan = edits.plan_subset(7, &[0, 1]).expect("subset");
        assert!(!plan.is_identity(), "two of three pages is not the file");
    }

    #[test]
    fn a_freshly_opened_document_is_the_file_on_disk() {
        let state = opened().state(7).expect("open");
        assert_eq!(state.pages.len(), 3);
        assert!(state.pages.iter().all(|page| page.turns == 0));
        assert!(!state.dirty, "nothing has been applied");
        assert!(!state.can_undo);
        assert!(!state.can_redo);
    }

    #[test]
    fn every_page_reports_its_own_identity_and_source() {
        let state = opened().state(7).expect("open");
        let ids: Vec<u64> = state.pages.iter().map(|page| page.id).collect();
        let sources: Vec<u32> = sources(&state.pages);
        assert_eq!(sources, vec![0, 1, 2], "slot is baseline page, for now");
        assert_eq!(ids.len(), 3);
        // The ids are distinct, which is the only thing about them this layer
        // may assert --- their values are `docmodel`'s business, and a test that
        // pinned them would fail the first time an allocator changed.
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 3, "ids are distinct: {ids:?}");
    }

    #[test]
    fn a_turn_lands_on_the_page_it_named_and_nowhere_else() {
        let edits = opened();
        let middle = edits.state(7).expect("open").pages[1].id;
        let after = edits.rotate(7, middle, 1).expect("rotate");
        assert_eq!(
            after.pages.iter().map(|p| p.turns).collect::<Vec<_>>(),
            vec![0, 1, 0]
        );
        assert!(after.dirty);
        assert!(after.can_undo);
        assert!(!after.can_redo, "a fresh command has no redo tail");
    }

    #[test]
    fn turns_compose_and_wrap_the_way_a_reader_pressing_twice_expects() {
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        for expected in [1, 2, 3, 0] {
            let after = edits.rotate(7, first, 1).expect("rotate");
            assert_eq!(after.pages[0].turns, expected);
        }
    }

    #[test]
    fn turning_the_other_way_is_the_turn_back() {
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        edits.rotate(7, first, 1).expect("rotate");
        let after = edits.rotate(7, first, -1).expect("rotate back");
        assert_eq!(after.pages[0].turns, 0);
        assert!(
            after.dirty,
            "two commands were applied; the document is not the one on disk merely because \
             it looks like it"
        );
    }

    #[test]
    fn undo_puts_the_page_back_and_redo_brings_it_forward() {
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        edits.rotate(7, first, 1).expect("rotate");

        let undone = edits.undo(7).expect("undo");
        assert_eq!(undone.pages[0].turns, 0);
        assert!(!undone.dirty, "the journal cursor is back at the baseline");
        assert!(!undone.can_undo);
        assert!(undone.can_redo);

        let redone = edits.redo(7).expect("redo");
        assert_eq!(redone.pages[0].turns, 1);
        assert!(redone.dirty);
        assert!(redone.can_undo);
        assert!(!redone.can_redo);
    }

    #[test]
    fn undo_with_nothing_to_undo_is_not_an_error() {
        let edits = opened();
        let state = edits.undo(7).expect("undo is not a refusal");
        assert!(!state.can_undo);
        assert_eq!(state.pages.len(), 3);
    }

    #[test]
    fn redo_with_nothing_to_redo_is_not_an_error() {
        let edits = opened();
        let state = edits.redo(7).expect("redo is not a refusal");
        assert!(!state.can_redo);
    }

    #[test]
    fn a_command_after_an_undo_discards_the_redo_tail() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits.rotate(7, pages[0].id, 1).expect("rotate");
        edits.undo(7).expect("undo");
        let after = edits.rotate(7, pages[2].id, 2).expect("rotate another");
        assert!(!after.can_redo, "the tail is gone");
        assert_eq!(
            after.pages.iter().map(|p| p.turns).collect::<Vec<_>>(),
            vec![0, 0, 2]
        );
    }

    #[test]
    fn a_deleted_page_leaves_the_order_and_the_ones_after_it_move_up() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        let after = edits.delete(7, pages[0].id).expect("delete");

        assert_eq!(after.pages.len(), 2);
        assert_eq!(
            sources(&after.pages),
            vec![1, 2],
            "slot 0 is now baseline page 1 --- the equality between the two is what \
             this command breaks, and every consumer that assumed it has to translate"
        );
        assert_eq!(
            after.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![pages[1].id, pages[2].id],
            "and the survivors kept their identities, which is what makes a command \
             in flight still land on the page it named"
        );
        assert!(after.dirty);
        assert!(after.can_undo);
    }

    #[test]
    fn undo_puts_a_deleted_page_back_where_it_was() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        // Turned first, so the restored page has something of its own to lose.
        edits.rotate(7, pages[1].id, 1).expect("rotate");
        edits.delete(7, pages[1].id).expect("delete");

        let back = edits.undo(7).expect("undo");
        assert_eq!(back.pages.len(), 3);
        assert_eq!(back.pages[1].id, pages[1].id, "at its old position");
        assert_eq!(
            back.pages[1].turns, 1,
            "with its own rotation. Undo is replay from the baseline, so this is \
             free --- an inverse would have to store it"
        );
    }

    #[test]
    fn a_second_command_naming_a_deleted_page_says_it_was_deleted() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits.delete(7, pages[0].id).expect("delete");

        let why = edits.rotate(7, pages[0].id, 1).expect_err("gone");
        assert_eq!(
            why, "that page has been deleted",
            "distinct from 'no such page', which is what a frontend one state \
             behind needs in order to tell a stale command from a wrong one"
        );
        assert_eq!(
            edits.delete(7, pages[0].id).expect_err("still gone"),
            "that page has been deleted"
        );
    }

    #[test]
    fn the_last_page_cannot_be_deleted() {
        let edits = Edits::default();
        edits.open(3, 1, None);
        let only = edits.state(3).expect("open").pages[0].id;
        let why = edits.delete(3, only).expect_err("must refuse");
        assert_eq!(why, "a document must keep at least one page");
        assert_eq!(
            edits.state(3).expect("state").pages.len(),
            1,
            "a refusal changes nothing"
        );
        assert!(
            !edits.state(3).expect("state").dirty,
            "and does not enter the journal"
        );
    }

    #[test]
    fn a_moved_page_lands_behind_the_page_it_named_and_keeps_its_identity() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        // The first page to the end: behind the last one.
        let after = edits
            .move_page(7, pages[0].id, Some(pages[2].id))
            .expect("move");

        assert_eq!(
            after.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![pages[1].id, pages[2].id, pages[0].id]
        );
        assert_eq!(
            sources(&after.pages),
            vec![1, 2, 0],
            "and the sources say which page of the FILE is now in each slot --- \
             the equality between the two is what a move breaks without changing \
             the page count, which is how it differs from a deletion"
        );
        assert!(after.dirty);
        assert!(after.can_undo);
    }

    #[test]
    fn a_reversal_reverses_every_page_as_one_undo_and_the_plan_follows() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        // A turn on the first page, so the test can see that each page's own
        // state travels with it rather than staying in its slot.
        edits.rotate(7, pages[0].id, 1).expect("rotate");
        let after = edits.reverse(7).expect("reverse");
        assert_eq!(
            after.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![pages[2].id, pages[1].id, pages[0].id]
        );
        assert_eq!(sources(&after.pages), vec![2, 1, 0]);
        assert_eq!(
            after.pages.iter().map(|p| p.turns).collect::<Vec<_>>(),
            vec![0, 0, 1],
            "the turn went with the first page to the end"
        );
        // What a save writes, and not only what the window shows.
        let plan = edits.plan(7).expect("a plan");
        assert_eq!(sources(&plan.pages), vec![2, 1, 0]);
        // One press takes the whole reversal back, leaving the turn.
        let back = edits.undo(7).expect("undo");
        assert_eq!(sources(&back.pages), vec![0, 1, 2]);
        assert_eq!(
            back.pages.iter().map(|p| p.turns).collect::<Vec<_>>(),
            vec![1, 0, 0]
        );
        assert_eq!(sources(&edits.redo(7).expect("redo").pages), vec![2, 1, 0]);
    }

    #[test]
    fn a_document_of_one_page_is_not_reversed() {
        let edits = Edits::default();
        edits.open(7, 1, None);
        let why = edits.reverse(7).expect_err("one page");
        assert_eq!(why, "a document of one page has no order to reverse");
        let state = edits.state(7).expect("state");
        assert!(!state.dirty && !state.can_undo);
    }

    #[test]
    fn a_move_to_the_front_names_no_anchor() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        let after = edits.move_page(7, pages[2].id, None).expect("move");
        assert_eq!(
            after.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![pages[2].id, pages[0].id, pages[1].id]
        );
    }

    #[test]
    fn a_moved_page_keeps_the_turn_it_had() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits.rotate(7, pages[0].id, 1).expect("rotate");
        let after = edits
            .move_page(7, pages[0].id, Some(pages[2].id))
            .expect("move");
        assert_eq!(
            after.pages.iter().map(|p| p.turns).collect::<Vec<_>>(),
            vec![0, 0, 1],
            "the turn travelled with the page rather than staying in slot 0"
        );
    }

    #[test]
    fn undo_puts_a_moved_page_back_where_it_came_from() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits
            .move_page(7, pages[0].id, Some(pages[2].id))
            .expect("move");
        let back = edits.undo(7).expect("undo");
        assert_eq!(
            back.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![pages[0].id, pages[1].id, pages[2].id]
        );
        assert!(!back.dirty);
    }

    #[test]
    fn a_page_cannot_be_moved_behind_itself() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        let why = edits
            .move_page(7, pages[1].id, Some(pages[1].id))
            .expect_err("must refuse");
        assert_eq!(why, "a page cannot be moved after itself");
        assert!(
            !edits.state(7).expect("state").dirty,
            "a refusal does not enter the journal"
        );
    }

    #[test]
    fn a_move_naming_a_deleted_anchor_says_the_anchor_was_deleted() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits.delete(7, pages[2].id).expect("delete");
        let why = edits
            .move_page(7, pages[0].id, Some(pages[2].id))
            .expect_err("gone");
        assert_eq!(
            why, "that page has been deleted",
            "the anchor is checked as carefully as the subject --- a frontend one \
             state behind is as likely to name a stale neighbour as a stale page"
        );
        assert_eq!(
            edits.state(7).expect("state").pages.len(),
            2,
            "and the move did not half-happen"
        );
    }

    #[test]
    fn a_plan_after_a_move_is_out_of_document_order() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits
            .move_page(7, pages[0].id, Some(pages[2].id))
            .expect("move");

        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.baseline, 3);
        assert_eq!(
            sources(&plan.pages),
            vec![1, 2, 0],
            "which is what `save.rs` and `print.rs` rebuild a page tree for"
        );
        assert!(
            !plan.is_identity(),
            "every page is present and unturned, and this is still not the file \
             on disk --- a length-and-turns check would have said it was"
        );
    }

    #[test]
    fn a_plan_after_a_moved_page_lands_back_where_it_started_is_the_file_again() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits
            .move_page(7, pages[0].id, Some(pages[2].id))
            .expect("move");
        edits.move_page(7, pages[0].id, None).expect("move back");

        let plan = edits.plan(7).expect("plan");
        assert!(
            plan.is_identity(),
            "the control for the check above: `is_identity` is reading the order \
             rather than counting the commands"
        );
        assert!(edits.state(7).expect("state").dirty);
    }

    #[test]
    fn a_plan_after_a_deletion_keeps_the_baseline_it_was_opened_with() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits.delete(7, pages[1].id).expect("delete");

        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.baseline, 3, "the file still has three pages");
        assert_eq!(
            sources(&plan.pages),
            vec![0, 2],
            "and the plan names the two it kept, by the page of the file they are"
        );
        assert!(
            !plan.is_identity(),
            "a save cannot hand this file over unchanged"
        );
    }

    #[test]
    fn a_cropped_document_is_not_the_file_on_disk() {
        // **The clause that was missing, and what it cost.** A cropped page kept
        // its position, its turn and its lack of marks, so `is_identity`
        // answered `true` and the print path handed the printer the file as it
        // is on disk --- uncropped. Measured before the fix: a plan carrying
        // `crop: Some(...)` reported `is_identity = true` and `print::select`
        // answered `Pages::All`.
        //
        // Beside `only_an_unedited_document_is_the_file_on_disk` rather than
        // inside it, because that test walks a sequence of edits and this is
        // about one field being consulted at all --- and a test that grows a
        // fifth `assert!` is a test whose name stops describing it.
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        assert!(edits.plan(7).expect("plan").is_identity(), "the control");

        edits
            .crop(7, first, Some([100.0, 100.0, 400.0, 500.0]))
            .expect("crop");
        assert!(
            !edits.plan(7).expect("plan").is_identity(),
            "a crop is a change to what the page shows, so the file is not this document"
        );

        // And back, which is what says the predicate reads the crop rather than
        // counting commands --- the same control the reorder test above states
        // for the order.
        edits.crop(7, first, None).expect("uncrop");
        assert!(
            edits.plan(7).expect("plan").is_identity(),
            "cleared, so the page shows what the file shows again"
        );
    }

    #[test]
    fn only_an_unedited_document_is_the_file_on_disk() {
        let edits = opened();
        assert!(
            edits.plan(7).expect("plan").is_identity(),
            "nothing has been done to it"
        );

        let first = edits.state(7).expect("open").pages[0].id;
        edits.rotate(7, first, 1).expect("rotate");
        assert!(!edits.plan(7).expect("plan").is_identity());

        // Turned back. The journal is two commands deep and the document is the
        // one on disk again --- which is the case `dirty` deliberately reports
        // the other way, and the reason this is not spelled `!dirty`.
        edits.rotate(7, first, -1).expect("rotate back");
        let plan = edits.plan(7).expect("plan");
        assert!(plan.is_identity(), "every page present, in order, unturned");
        assert!(
            edits.state(7).expect("state").dirty,
            "the control: the reader has unsaved commands, and this still describes \
             the file exactly"
        );
    }

    #[test]
    fn an_id_no_document_ever_had_is_refused_by_name() {
        let edits = opened();
        let why = edits.rotate(7, 9_999, 1).expect_err("unknown id");
        assert_eq!(why, "no such page");
    }

    #[test]
    fn a_command_for_a_document_that_is_not_open_says_so() {
        let edits = opened();
        let why = edits.rotate(8, 1, 1).expect_err("unknown document");
        assert!(why.contains('8'), "the message names the handle: {why}");
        assert!(edits.state(8).is_err());
    }

    #[test]
    fn closing_a_document_drops_its_journal() {
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        edits.rotate(7, first, 1).expect("rotate");
        assert!(edits.close(7).is_empty(), "nothing was imported");
        assert!(edits.is_empty());
        assert!(
            edits.state(7).is_err(),
            "the model is gone, not merely reset"
        );
    }

    #[test]
    fn reopening_under_a_reused_handle_does_not_inherit_the_previous_journal() {
        let edits = opened();
        let first = edits.state(7).expect("open").pages[0].id;
        edits.rotate(7, first, 2).expect("rotate");
        // Neither backend gives a number out twice, so no caller makes this
        // sequence today. It is held because the other outcome is one
        // document's edits applied to another.
        edits.open(7, 5, None);
        let state = edits.state(7).expect("reopened");
        assert_eq!(state.pages.len(), 5, "the new document's page count");
        assert!(state.pages.iter().all(|page| page.turns == 0));
        assert!(!state.dirty);
        assert!(!state.can_undo, "the previous document's journal is gone");
    }

    #[test]
    fn two_documents_keep_their_own_journals() {
        let edits = opened();
        edits.open(8, 2, None);
        let a = edits.state(7).expect("a").pages[0].id;
        edits.rotate(7, a, 1).expect("rotate a");

        let b = edits.state(8).expect("b");
        assert!(!b.dirty, "the other document was not touched");
        assert!(b.pages.iter().all(|page| page.turns == 0));
        assert_eq!(edits.len(), 2);
    }

    #[test]
    fn the_save_plan_is_the_state_the_reader_is_looking_at() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        edits.rotate(7, pages[1].id, 3).expect("rotate");
        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.pages, edits.state(7).expect("state").pages);
        assert_eq!(plan.pages[1].turns, 3);
        assert_eq!(plan.baseline, 3, "the file's pages, not the working ones");
    }

    /// A highlight over one line of the page with `page` as its id.
    fn a_mark(page: u64) -> NewMark {
        of_kind(MarkKind::Highlight, page)
    }

    /// The same, of whichever kind. Separate so that the existing tests read as
    /// they did and the ones about the kind name it.
    fn of_kind(kind: MarkKind, page: u64) -> NewMark {
        NewMark {
            kind,
            stamp: None,
            field: None,
            image: None,
            reply_to: None,
            page,
            quads: vec![72.0, 100.0, 300.0, 118.0],
            strokes: Vec::new(),
            color: [1.0, 0.9, 0.2],
            width: INK_WIDTH,
            author: "a reader".to_string(),
            note: Default::default(),
        }
    }

    fn stamped() -> String {
        "D:20260818120000Z".to_string()
    }

    #[test]
    fn a_refused_clipboard_batch_preserves_undo_and_redo() {
        let edits = opened();
        let page = edits.state(7).unwrap().pages[0].id;
        edits.rotate(7, page, 1).unwrap();
        edits.undo(7).unwrap();
        let good = of_kind(MarkKind::Square, page);
        let mut bad = a_mark(page);
        bad.quads.clear();
        assert!(edits
            .paste_marks(7, vec![good, bad], stamped(), 1, 1.)
            .is_err());
        let state = edits.state(7).unwrap();
        assert!(state.marks.is_empty() && !state.can_undo && state.can_redo);
        assert_eq!(edits.redo(7).unwrap().pages[0].turns, 1);

        let state = edits
            .paste_marks(7, vec![a_mark(page), a_mark(page)], stamped(), 2, 1.)
            .unwrap();
        let ids: Vec<_> = state.marks.iter().map(|mark| mark.id).collect();
        assert!(edits.cut_marks(7, vec![ids[0], ids[0]], 3).is_err());
        assert_eq!(edits.state(7).unwrap().marks.len(), 2);
        assert!(edits.cut_marks(7, ids, 4).unwrap().marks.is_empty());
        assert_eq!(edits.undo(7).unwrap().marks.len(), 2);
        assert!(edits.undo(7).unwrap().marks.is_empty());
    }

    /// Three strokes well apart, the shape the eraser tests need.
    fn three_strokes(page: u64) -> NewMark {
        a_drawing(
            page,
            vec![
                vec![72.0, 90.0, 300.0, 90.0],
                vec![72.0, 150.0, 300.0, 150.0],
                vec![72.0, 210.0, 300.0, 210.0],
            ],
        )
    }

    #[test]
    fn a_sweep_that_crossed_two_drawings_is_still_one_undo() {
        // `one_sweep_is_one_undo` below is about a sweep that stayed inside one
        // drawing, which is the sweep anyone writing a test reaches for --- and
        // the reason this one did not exist until 2026-08-30, while four
        // comments in four files said a gesture was one undo. A sweep across
        // two drawings is two calls, and `sweep` is what joins them.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let first = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn")
            .marks[0]
            .id;
        let second = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn")
            .marks
            .iter()
            .map(|m| m.id)
            .find(|id| *id != first)
            .expect("a second drawing");

        edits.erase(7, first, vec![0], 12).expect("erased");
        let state = edits.erase(7, second, vec![0], 12).expect("erased");
        let strokes = |state: &EditState, id: u64| {
            state
                .marks
                .iter()
                .find(|m| m.id == id)
                .expect("the drawing")
                .strokes
                .len()
        };
        assert_eq!((strokes(&state, first), strokes(&state, second)), (2, 2));

        let state = edits.undo(7).expect("undo");
        assert_eq!(
            (strokes(&state, first), strokes(&state, second)),
            (3, 3),
            "one press put back only half the gesture"
        );
    }

    #[test]
    fn a_sweep_that_took_two_marks_whole_is_one_undo() {
        // The other command a sweep sends, and the only test that reaches
        // `command_in`: a highlight and a note have no parts to lose, so the
        // eraser takes them off the page rather than re-inking them. Two
        // `Unannotate`s, one gesture, one press.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let first = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn")
            .marks[0]
            .id;
        let second = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn")
            .marks
            .iter()
            .map(|m| m.id)
            .find(|id| *id != first)
            .expect("a second mark");

        edits.unannotate(7, first, 8).expect("removed");
        let state = edits.unannotate(7, second, 8).expect("removed");
        assert!(state.marks.is_empty());

        let state = edits.undo(7).expect("undo");
        assert_eq!(
            state.marks.len(),
            2,
            "one press put back only half the gesture"
        );
    }

    #[test]
    fn two_erasures_outside_a_gesture_are_two_undos() {
        // The door's zero, from the other side: a caller that sends no gesture
        // gets a command that stands alone, and two of them do not merge into
        // one press because they both sent the same nothing.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let mark = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn")
            .marks[0]
            .id;

        edits.erase(7, mark, vec![0], 0).expect("erased");
        edits.erase(7, mark, vec![0], 0).expect("erased");

        let state = edits.undo(7).expect("undo");
        assert_eq!(
            state.marks[0].strokes.len(),
            2,
            "two ungrouped erasures went back in one press"
        );
    }

    #[test]
    fn one_sweep_is_one_undo() {
        // The reason `erase` takes a list rather than being called once per
        // stroke: a reader sweeping across two strokes did one thing, so one
        // press of undo puts both back. Per-stroke calls would need two.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn");
        let mark = state.marks[0].id;

        let state = edits.erase(7, mark, vec![0, 2], 0).expect("erased");
        assert_eq!(state.marks.len(), 1, "the drawing is still there");
        assert_eq!(state.marks[0].strokes.len(), 1, "with its middle stroke");
        assert_eq!(state.marks[0].strokes[0], vec![72.0, 150.0, 300.0, 150.0]);

        let state = edits.undo(7).expect("undo");
        assert_eq!(
            state.marks[0].strokes.len(),
            3,
            "one undo, not two -- the sweep was one command"
        );
    }

    #[test]
    fn erasing_the_last_stroke_takes_the_drawing_with_it() {
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn");
        let mark = state.marks[0].id;

        let state = edits.erase(7, mark, vec![0, 1, 2], 0).expect("erased");
        assert!(
            state.marks.is_empty(),
            "a drawing of nothing was left behind: {:?}",
            state.marks
        );

        let state = edits.undo(7).expect("undo");
        assert_eq!(
            state.marks.len(),
            1,
            "and one undo brings the whole drawing back, not an empty one"
        );
        assert_eq!(state.marks[0].strokes.len(), 3);
    }

    #[test]
    fn a_gesture_aimed_at_a_stroke_that_is_not_there_is_refused_whole() {
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn");
        let mark = state.marks[0].id;

        // Position 0 is real and position 9 is not. The refusal has to take the
        // whole gesture: acting on the half it understood would erase a stroke
        // on the strength of a sweep aimed at a drawing this is not.
        let why = edits.erase(7, mark, vec![0, 9], 0).expect_err("refused");
        assert!(why.contains("stroke 9"), "{why}");
        assert!(why.contains("has 3"), "{why}");
        assert_eq!(
            edits.state(7).expect("state").marks[0].strokes.len(),
            3,
            "the stroke it did understand was erased anyway"
        );
    }

    #[test]
    fn erasing_the_same_stroke_twice_in_one_sweep_is_not_an_error() {
        // A sweep reports what it touched, and a slow drag touches one stroke
        // many times. Deduplicating in the frontend would be a rule two layers
        // have to agree on; tolerating it here is one.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn");
        let mark = state.marks[0].id;
        let state = edits.erase(7, mark, vec![1, 1, 1], 0).expect("erased");
        assert_eq!(state.marks[0].strokes.len(), 2);
    }

    #[test]
    fn the_reply_carries_the_rectangle_the_drawing_has_now() {
        // `snapshot`'s half, and it needs a test of its own: the model's
        // `quads_of` is proved in `docmodel.rs` against the accessor directly,
        // which says nothing about whether the reply asks it. Aiming a mutation
        // of this line at that test left it SURVIVED -- the trap about unit
        // tests that build their fixtures below the layer under test.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn");
        let mark = state.marks[0].id;
        let before = state.marks[0].quads.clone();

        let state = edits.erase(7, mark, vec![2], 0).expect("erased");
        let after = &state.marks[0].quads;
        assert_eq!(after.len(), 4, "a drawing is one rectangle");
        assert!(
            after[3] < before[3],
            "the reply's rectangle still reaches the erased stroke: {after:?} against {before:?}"
        );
    }

    /// The green in the swatch row, and not any mark's default.
    const GREEN: [f32; 3] = [0.35, 0.8, 0.35];

    fn a_field(page: u64, name: &str, kind: crate::formfields::Kind) -> NewMark {
        NewMark {
            field: Some(kind.into()),
            note: name.into(),
            ..of_kind(MarkKind::Field, page)
        }
    }

    #[test]
    fn a_placed_dropdown_carries_its_choices_and_is_held_to_having_some() {
        use crate::formfields::{Kind, Placed};
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let dropdown = |options: &[&str]| NewMark {
            field: Some(Placed {
                kind: Kind::Dropdown,
                border: true,
                options: options.iter().map(|o| (*o).to_string()).collect(),
                ..Kind::Dropdown.into()
            }),
            ..a_field(page, "Country", Kind::Dropdown)
        };
        let state = edits
            .annotate(7, dropdown(&["Germany", "France"]), stamped())
            .expect("placed");
        let placed = state.marks[0].field.clone().expect("a field");
        assert_eq!(placed.options, ["Germany", "France"]);
        assert_eq!(edits.plan(7).expect("a plan").marks[0].field, Some(placed));
        // The choices travel in the reply when there are some and not otherwise.
        let json = serde_json::to_value(&state.marks[0]).expect("json");
        assert_eq!(
            json["field"]["options"],
            serde_json::json!(["Germany", "France"])
        );
        // One with none, or with the same one twice, is refused and not placed.
        for (bad, why) in [
            (dropdown(&[]), "needs at least one choice"),
            (dropdown(&["a", "a"]), "there twice"),
        ] {
            let refused = edits
                .annotate(
                    7,
                    NewMark {
                        note: "Other".into(),
                        ..bad
                    },
                    stamped(),
                )
                .expect_err("refused");
            assert!(refused.contains(why), "{refused}");
        }
        // And a text field given choices.
        let text = NewMark {
            field: Some(Placed {
                kind: Kind::Text,
                border: false,
                options: vec!["a".into()],
                ..Kind::Text.into()
            }),
            ..a_field(page, "Other", Kind::Text)
        };
        assert!(edits
            .annotate(7, text, stamped())
            .expect_err("refused")
            .contains("only a dropdown has choices"));
        assert_eq!(edits.state(7).expect("open").marks.len(), 1);
    }

    #[test]
    fn a_placed_field_carries_its_name_and_kind_to_the_reply_and_the_plan() {
        use crate::formfields::Kind;
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, a_field(page, "Agree", Kind::Checkbox), stamped())
            .expect("placed");
        assert_eq!(state.marks.len(), 1);
        assert_eq!(state.marks[0].kind, MarkKind::Field);
        assert_eq!(state.marks[0].field, Some(Kind::Checkbox.into()));
        assert_eq!(state.marks[0].note.as_str(), "Agree");

        let plan = edits.plan(7).expect("a plan");
        assert_eq!(plan.marks[0].field, Some(Kind::Checkbox.into()));
        assert_eq!(plan.marks[0].note.as_str(), "Agree");
        // The control for the line below: a highlight alone is an append.
        let other = opened();
        let first = other.state(7).expect("open").pages[0].id;
        other.annotate(7, a_mark(first), stamped()).expect("marked");
        assert!(other.plan(7).expect("a plan").is_appendable());
        assert!(
            !plan.is_appendable(),
            "a field changes the form, which an append does not write"
        );
        // The kind travels in the reply only when there is one.
        let json = serde_json::to_value(&other.state(7).expect("open").marks[0]).expect("json");
        assert!(json.get("field").is_none(), "{json}");
        let json = serde_json::to_value(&state.marks[0]).expect("json");
        assert_eq!(
            json["field"],
            serde_json::json!({
                "kind": "checkbox", "border": false,
                "required": false, "read_only": false, "align": "left"
            })
        );
    }

    #[test]
    fn a_placed_rectangle_takes_a_new_one_and_gives_it_back_on_undo() {
        use crate::formfields::Kind;
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let quads = |state: &EditState, id: u64| {
            state
                .marks
                .iter()
                .find(|m| m.id == id)
                .expect("the mark")
                .quads
                .clone()
        };
        for kind in [MarkKind::Square, MarkKind::Ellipse, MarkKind::TextBox] {
            let state = edits
                .annotate(7, of_kind(kind, page), stamped())
                .expect("placed");
            let id = state.marks.last().expect("it").id;
            let state = edits
                .reshape(7, id, [10.0, 20.0, 60.0, 50.0])
                .expect("resized");
            assert_eq!(quads(&state, id), [10.0, 20.0, 60.0, 50.0], "{kind:?}");
            let state = edits.undo(7).expect("undone");
            assert_eq!(quads(&state, id), [72.0, 100.0, 300.0, 118.0], "{kind:?}");
            let state = edits.redo(7).expect("redone");
            assert_eq!(quads(&state, id), [10.0, 20.0, 60.0, 50.0], "{kind:?}");
        }
        // A field too, down to the least a field of its kind may be and no further.
        let state = edits
            .annotate(7, a_field(page, "Name", Kind::Text), stamped())
            .expect("placed");
        let field = state.marks.last().expect("it").id;
        assert!(edits.reshape(7, field, [10.0, 20.0, 18.0, 28.0]).is_ok());
        for small in [[10.0, 20.0, 17.9, 28.0], [10.0, 20.0, 18.0, 27.9]] {
            assert!(edits
                .reshape(7, field, small)
                .expect_err("under the least")
                .contains("at least 8 by 8"));
        }
        let state = edits
            .annotate(7, a_field(page, "Agree", Kind::Checkbox), stamped())
            .expect("placed");
        let checkbox = state.marks.last().expect("it").id;
        assert!(edits.reshape(7, checkbox, [10.0, 20.0, 16.0, 26.0]).is_ok());
        assert!(edits
            .reshape(7, checkbox, [10.0, 20.0, 15.9, 26.0])
            .expect_err("under the least")
            .contains("at least 6 by 6"));
        // A box has no least beyond covering something.
        let state = edits
            .annotate(7, of_kind(MarkKind::Square, page), stamped())
            .expect("placed");
        let square = state.marks.last().expect("it").id;
        assert!(edits.reshape(7, square, [10.0, 20.0, 11.0, 21.0]).is_ok());
    }

    #[test]
    fn a_change_to_a_field_of_the_file_builds_on_the_one_before_and_undo_takes_it_back() {
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let target = |object: (u32, u16), patch: FieldPatch| FieldTarget {
            object,
            page,
            patch,
        };
        let moved = FieldPatch {
            rect: Some([10.0, 20.0, 110.0, 40.0]),
            ..FieldPatch::default()
        };
        let named = FieldPatch {
            name: Some("Full name".into()),
            ..FieldPatch::default()
        };
        let removed = |to: bool| FieldPatch {
            removed: Some(to),
            ..FieldPatch::default()
        };
        // A mark first, so the plan is one an append could write: what then
        // stops it being appended is the change to the field and nothing else.
        edits.annotate(7, a_mark(page), stamped()).expect("marked");
        assert!(edits.plan(7).expect("a plan").is_appendable());
        let state = edits
            .refield(7, vec![target((12, 0), moved)], 0)
            .expect("moved");
        assert!(state.dirty);
        assert_eq!(
            state.fields,
            vec![FieldEditView {
                value: None,
                object: (12, 0),
                page,
                rect: Some([10.0, 20.0, 110.0, 40.0]),
                name: None,
                removed: false,
                props: Default::default(),
            }]
        );
        // A rename keeps the move, and a removal keeps both.
        let state = edits
            .refield(7, vec![target((12, 0), named)], 0)
            .expect("renamed");
        assert_eq!(state.fields[0].rect, Some([10.0, 20.0, 110.0, 40.0]));
        assert_eq!(state.fields[0].name.as_deref(), Some("Full name"));
        let state = edits
            .refield(7, vec![target((12, 0), removed(true))], 0)
            .expect("removed");
        assert!(state.fields[0].removed && state.fields[0].name.is_some());
        // The plan carries the whole of it, and is a rewrite.
        let plan = edits.plan(7).expect("a plan");
        assert_eq!(
            plan.field_edits,
            vec![crate::formedit::FieldEdit {
                value: None,
                widget: (12, 0),
                rect: Some([10.0, 20.0, 110.0, 40.0]),
                name: Some("Full name".into()),
                remove: true,
                props: Default::default(),
            }]
        );
        assert!(!plan.is_appendable());
        // The pages are drawn with the same changes, and only this document's.
        assert_eq!(edits.render_fields(7), plan.field_edits);
        assert!(edits.render_fields(8).is_empty());
        // And a read of a page is asked through the view that carries them.
        let views = crate::textview::Source::default();
        views.follow(&edits);
        assert_eq!(views.view(7).fields, plan.field_edits);
        let read = crate::worker::Request::Text {
            page: 0,
            crop: None,
        };
        match views.request(7, read.clone()) {
            crate::worker::Request::TextView { fields, .. } => {
                assert_eq!(fields, plan.field_edits);
            }
            other => panic!("the read went out bare: {other:?}"),
        }
        assert!(
            matches!(views.request(8, read), crate::worker::Request::Text { .. }),
            "a document with nothing pending is read as it is"
        );
        // Undo, one change at a time, back to nothing.
        let state = edits.undo(7).expect("undone");
        assert!(!state.fields[0].removed);
        let state = edits.undo(7).expect("undone");
        assert_eq!(state.fields[0].name, None);
        let state = edits.undo(7).expect("undone");
        assert!(state.fields.is_empty());
        assert!(edits.plan(7).expect("a plan").field_edits.is_empty());
        let state = edits.undo(7).expect("undone");
        assert!(!state.dirty, "the mark was the first edit");
        // A field removed and put back, with nothing else changed, asks the
        // writer for nothing.
        edits
            .refield(7, vec![target((12, 0), removed(true))], 0)
            .expect("removed");
        edits
            .refield(7, vec![target((12, 0), removed(false))], 0)
            .expect("restored");
        assert!(edits.plan(7).expect("a plan").field_edits.is_empty());
    }

    #[test]
    fn a_placed_fields_properties_are_changed_part_by_part_and_planned() {
        use crate::formedit::Props;
        use crate::formfields::Kind;
        use crate::forms::Align;
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, a_field(page, "Name", Kind::Text), stamped())
            .expect("placed");
        let id = state.marks[0].id;
        let state = edits
            .refit(
                7,
                id,
                Props {
                    tooltip: Some("Your name".into()),
                    required: Some(true),
                    max_length: Some(30),
                    ..Props::default()
                },
            )
            .expect("set");
        let placed = state.marks[0].field.clone().expect("a field");
        assert_eq!(
            (placed.tooltip.as_str(), placed.required, placed.max_length),
            ("Your name", true, Some(30))
        );
        // A later change names its parts and the earlier ones stay; nought
        // lifts the limit and an empty tooltip takes the tooltip off.
        let state = edits
            .refit(
                7,
                id,
                Props {
                    max_length: Some(0),
                    read_only: Some(true),
                    align: Some(Align::Right),
                    ..Props::default()
                },
            )
            .expect("changed");
        let placed = state.marks[0].field.clone().expect("a field");
        assert_eq!(
            (
                placed.tooltip.as_str(),
                placed.required,
                placed.read_only,
                placed.max_length,
                placed.align
            ),
            ("Your name", true, true, None, Align::Right)
        );
        assert_eq!(placed.kind, Kind::Text);
        // A text size and a default value, and nought for the size that
        // follows the field again.
        let sized = |size: f32, default: &str| Props {
            text_size: Some(size),
            default_value: Some(default.into()),
            ..Props::default()
        };
        let state = edits.refit(7, id, sized(9.0, "n/a")).expect("sized");
        let held = state.marks[0].field.clone().expect("a field");
        assert_eq!(
            (held.text_size, held.default_value.as_str()),
            (Some(9.0), "n/a")
        );
        assert!(edits
            .refit(7, id, sized(9.0, "n/a"))
            .expect_err("the same")
            .contains("changes nothing"));
        assert!(edits
            .refit(7, id, sized(2.0, "n/a"))
            .expect_err("too small")
            .contains("4 to 144"));
        let long =
            "a default value far too long for the rectangle the field was placed with ".repeat(6);
        assert!(edits
            .refit(7, id, sized(9.0, &long))
            .expect_err("does not fit")
            .contains("its default value"));
        let state = edits.refit(7, id, sized(0.0, "")).expect("off again");
        assert_eq!(state.marks[0].field, Some(placed.clone()));
        // What is written is what the field now is, not what it was placed as.
        assert_eq!(edits.plan(7).expect("a plan").marks[0].field, Some(placed));
        // The floor of its kind is still asked of the field as it now is.
        assert!(edits.reshape(7, id, [10.0, 20.0, 14.0, 24.0]).is_err());
        // Refused, and nothing recorded: no change, a property the kind does
        // not have, and a mark that is not a field.
        let refused = |mark: u64, props: Props| edits.refit(7, mark, props).expect_err("refused");
        assert!(refused(
            id,
            Props {
                required: Some(true),
                ..Props::default()
            }
        )
        .contains("changes nothing"));
        assert!(refused(id, Props::default()).contains("changes nothing"));
        assert!(refused(
            id,
            Props {
                options: Some(vec!["A".into()]),
                ..Props::default()
            }
        )
        .contains("only a dropdown has choices"));
        assert!(refused(
            id,
            Props {
                tooltip: Some("x".repeat(1025)),
                ..Props::default()
            }
        )
        .contains("at most 1024"));
        let state = edits
            .annotate(7, a_field(page, "Agree", Kind::Checkbox), stamped())
            .expect("placed");
        let checkbox = state.marks.last().expect("it").id;
        assert!(refused(
            checkbox,
            Props {
                max_length: Some(5),
                ..Props::default()
            }
        )
        .contains("only a text field has a most"));
        assert!(refused(
            checkbox,
            Props {
                align: Some(Align::Center),
                ..Props::default()
            }
        )
        .contains("no text to align"));
        let state = edits
            .annotate(7, of_kind(MarkKind::Square, page), stamped())
            .expect("placed");
        let square = state.marks.last().expect("it").id;
        assert!(refused(
            square,
            Props {
                required: Some(true),
                ..Props::default()
            }
        )
        .contains("not a form field"));
        // Back over the two marks and the two changes of size and default,
        // then one undo per change to the field.
        for _ in 0..4 {
            edits.undo(7).expect("undone");
        }
        let state = edits.undo(7).expect("undone");
        let placed = state.marks[0].field.clone().expect("a field");
        assert_eq!(
            (placed.max_length, placed.read_only, placed.align),
            (Some(30), false, Align::Left)
        );
        let state = edits.undo(7).expect("undone");
        assert_eq!(state.marks[0].field, Some(Kind::Text.into()));
    }

    #[test]
    fn a_shared_field_edit_follows_its_surviving_page_through_undo_and_extraction() {
        let edits = opened();
        let pages = edits.state(7).unwrap().pages;
        let patch = |slot: usize, name: &str| FieldTarget {
            object: (12, 0),
            page: pages[slot].id,
            patch: FieldPatch {
                name: Some(name.into()),
                field_pages: vec![0, 1],
                props: crate::formedit::Props {
                    tooltip: Some(name.into()),
                    ..Default::default()
                },
                ..Default::default()
            },
        };
        edits.refield(7, vec![patch(0, "First")], 0).unwrap();
        let only_second = edits.plan_subset(7, &[1]).unwrap().field_edits;
        assert_eq!(only_second.len(), 1);
        assert_eq!(only_second[0].props.tooltip.as_deref(), Some("First"));
        assert!(edits.plan_subset(7, &[2]).unwrap().field_edits.is_empty());
        edits.delete(7, pages[0].id).unwrap();
        assert_eq!(edits.plan(7).unwrap().field_edits, only_second);
        edits.refield(7, vec![patch(1, "Last")], 0).unwrap();
        let changed = edits.plan(7).unwrap().field_edits;
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].name.as_deref(), Some("Last"));
        edits.undo(7).unwrap();
        assert_eq!(edits.plan(7).unwrap().field_edits, only_second);
        edits.undo(7).unwrap();
        assert_eq!(edits.plan(7).unwrap().field_edits, only_second);
        edits.undo(7).unwrap();
        assert!(edits.plan(7).unwrap().field_edits.is_empty());
    }

    #[test]
    fn a_fields_properties_are_journalled_part_by_part_and_planned() {
        use crate::formedit::Props;
        let edits = opened();
        let page = edits.state(7).expect("state").pages[0].id;
        let with = |props: Props| FieldTarget {
            object: (12, 0),
            page,
            patch: FieldPatch {
                props,
                ..FieldPatch::default()
            },
        };
        let state = edits
            .refield(
                7,
                vec![with(Props {
                    tooltip: Some("Your name".into()),
                    required: Some(true),
                    ..Props::default()
                })],
                0,
            )
            .expect("set");
        assert!(state.dirty);
        // A later change names one part, and the earlier parts stay.
        let state = edits
            .refield(
                7,
                vec![with(Props {
                    required: Some(false),
                    align: Some(crate::forms::Align::Right),
                    ..Props::default()
                })],
                0,
            )
            .expect("changed");
        let whole = Props {
            tooltip: Some("Your name".into()),
            required: Some(false),
            align: Some(crate::forms::Align::Right),
            ..Props::default()
        };
        assert_eq!(state.fields[0].props, whole);
        let plan = edits.plan(7).expect("a plan");
        assert_eq!(
            plan.field_edits,
            vec![crate::formedit::FieldEdit {
                value: None,
                widget: (12, 0),
                rect: None,
                name: None,
                remove: false,
                props: whole,
            }]
        );
        assert!(!plan.is_appendable());
        // What can be refused without the file is, and nothing is recorded.
        let why = edits
            .refield(
                7,
                vec![with(Props {
                    options: Some(vec!["A".into(), "A".into()]),
                    ..Props::default()
                })],
                0,
            )
            .expect_err("a choice twice");
        assert!(why.contains("there twice"), "{why}");
        assert_eq!(edits.state(7).expect("state").fields[0].props.options, None);
        // One undo is one change.
        let state = edits.undo(7).expect("undone");
        assert_eq!(state.fields[0].props.required, Some(true));
        assert_eq!(state.fields[0].props.align, None);
        let state = edits.undo(7).expect("undone");
        assert!(state.fields.is_empty() && !state.dirty);
    }

    #[test]
    fn new_fields_use_physical_dimensions_and_keep_defaults_drawable_after_resize() {
        use crate::formfields::{Kind, Placed};
        let edits = opened();
        let page = edits.state(7).unwrap().pages[0].id;
        let field = |name, kind, w, h| NewMark {
            quads: vec![0., 0., w, h],
            ..a_field(page, name, kind)
        };
        assert!(edits
            .annotate(7, field("Short", Kind::Text, 20., 6.), stamped())
            .is_err());
        let large = edits
            .annotate_at_scale(
                7,
                field("Sign", Kind::Signature, 16., 16.),
                stamped(),
                0,
                2.,
            )
            .unwrap();
        let signature = large.marks[0].id;
        assert!(edits.reshape(7, signature, [0., 0., 12., 12.]).is_ok());
        assert!(edits.reshape(7, signature, [0., 0., 10., 10.]).is_err());
        let label = edits
            .annotate(
                7,
                NewMark {
                    field: Some(Placed {
                        text_size: Some(12.),
                        default_value: "A longer default".into(),
                        ..Kind::Text.into()
                    }),
                    ..field("Label", Kind::Text, 200., 40.)
                },
                stamped(),
            )
            .unwrap();
        let id = label.marks.last().unwrap().id;
        let small = [0., 0., 20., 20.];
        assert!(edits.reshape(7, id, small).is_err());
        let moves = vec![
            Placement {
                mark: signature,
                rect: [1., 1., 20., 20.],
            },
            Placement {
                mark: id,
                rect: small,
            },
        ];
        assert!(edits.arrange(7, moves, 1).is_err());
        assert_eq!(edits.state(7).unwrap().marks, label.marks);
    }

    #[test]
    fn a_signature_field_is_placed_at_a_size_a_signature_fits() {
        use crate::formfields::Kind;
        let edits = opened();
        let page = edits.state(7).expect("state").pages[0].id;
        let sized = |name: &str, quads: [f32; 4]| NewMark {
            quads: quads.to_vec(),
            ..a_field(page, name, Kind::Signature)
        };
        // Eighteen points high, as a line of text is dragged.
        let why = edits
            .annotate(
                7,
                sized("Signature 1", [72.0, 100.0, 300.0, 118.0]),
                stamped(),
            )
            .expect_err("too small");
        assert!(why.contains("at least 24 by 24"), "{why}");
        assert!(edits.state(7).expect("state").marks.is_empty());
        let state = edits
            .annotate(
                7,
                sized("Signature 1", [72.0, 100.0, 300.0, 124.0]),
                stamped(),
            )
            .expect("placed");
        assert_eq!(
            state.marks[0].field.as_ref().map(|f| f.kind),
            Some(Kind::Signature)
        );
        // A text field of the first size is placed, as it always was.
        edits
            .annotate(
                7,
                NewMark {
                    quads: vec![72.0, 200.0, 300.0, 218.0],
                    ..a_field(page, "Text 1", Kind::Text)
                },
                stamped(),
            )
            .expect("a text field of that size");
    }

    #[test]
    fn a_radio_buttons_value_is_journalled_reported_and_planned() {
        let edits = opened();
        let page = edits.state(7).expect("state").pages[0].id;
        let valued = |value: &str| FieldTarget {
            object: (12, 0),
            page,
            patch: FieldPatch {
                value: Some(value.into()),
                ..FieldPatch::default()
            },
        };
        let state = edits
            .refield(7, vec![valued("Cash")], 0)
            .expect("a value alone is a change");
        assert!(state.dirty);
        assert_eq!(state.fields[0].value.as_deref(), Some("Cash"));
        // A later value replaces it, and a later change of another part keeps it.
        edits.refield(7, vec![valued("Card")], 0).expect("changed");
        let state = edits
            .refield(
                7,
                vec![FieldTarget {
                    object: (12, 0),
                    page,
                    patch: FieldPatch {
                        name: Some("Pay".into()),
                        ..FieldPatch::default()
                    },
                }],
                0,
            )
            .expect("renamed");
        assert_eq!(state.fields[0].value.as_deref(), Some("Card"));
        let plan = edits.plan(7).expect("a plan");
        assert_eq!(plan.field_edits[0].value.as_deref(), Some("Card"));
        // What can be refused without the file is, and nothing is recorded.
        let why = edits
            .refield(7, vec![valued("Off")], 0)
            .expect_err("no button is Off");
        assert!(why.contains("`Off` is what a group holds"), "{why}");
        assert_eq!(
            edits.state(7).expect("state").fields[0].value.as_deref(),
            Some("Card")
        );
        edits.undo(7).expect("undone");
        let state = edits.undo(7).expect("undone");
        assert_eq!(state.fields[0].value.as_deref(), Some("Cash"));
        // With the value alone the widget is still one the save changes.
        assert_eq!(edits.plan(7).expect("a plan").field_edits.len(), 1);
        let state = edits.undo(7).expect("undone");
        assert!(state.fields.is_empty() && !state.dirty);
    }

    #[test]
    fn several_fields_change_as_one_gesture_and_a_change_that_cannot_be_made_changes_none() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        let page = pages[0].id;
        let to = |object: (u32, u16), rect: [f32; 4]| FieldTarget {
            object,
            page,
            patch: FieldPatch {
                rect: Some(rect),
                ..FieldPatch::default()
            },
        };
        let good = [10.0, 20.0, 110.0, 40.0];
        let state = edits
            .refield(
                7,
                vec![to((12, 0), good), to((13, 0), good), to((14, 0), good)],
                9,
            )
            .expect("moved");
        assert_eq!(state.fields.len(), 3);
        // One press, all three.
        let state = edits.undo(7).expect("undone");
        assert!(state.fields.is_empty());
        assert!(!state.can_undo);

        let refused = |targets: Vec<FieldTarget>, sweep: u64| {
            let why = edits.refield(7, targets, sweep).expect_err("refused");
            let state = edits.state(7).expect("open");
            assert!(state.fields.is_empty() && !state.can_undo, "{why}");
            why
        };
        let named = |object: (u32, u16), name: &str| FieldTarget {
            object,
            page,
            patch: FieldPatch {
                name: Some(name.into()),
                ..FieldPatch::default()
            },
        };
        // The good change comes first each time and must not be made.
        assert!(refused(vec![], 9).contains("no field was named"));
        assert!(refused(vec![to((12, 0), good), to((13, 0), good)], 0).contains("one gesture"));
        assert!(refused(vec![to((12, 0), good), to((12, 0), good)], 9).contains("changed twice"));
        assert!(refused(vec![to((12, 0), good), to((0, 0), good)], 9).contains("no object"));
        for nothing in [
            [10.0, 20.0, 10.0, 40.0],
            [10.0, 20.0, 110.0, 20.0],
            [10.0, f32::NAN, 110.0, 40.0],
        ] {
            assert!(refused(vec![to((12, 0), good), to((13, 0), nothing)], 9)
                .contains("covers nothing"));
        }
        assert!(refused(vec![to((12, 0), good), named((13, 0), "a.b")], 9).contains("period"));
        let empty = FieldTarget {
            object: (13, 0),
            page,
            patch: FieldPatch::default(),
        };
        assert!(refused(vec![to((12, 0), good), empty], 9).contains("changes nothing"));
        let elsewhere = FieldTarget {
            page: 9999,
            ..to((13, 0), good)
        };
        assert!(!refused(vec![to((12, 0), good), elsewhere], 9).is_empty());
        let many: Vec<FieldTarget> = (0..=MAX_ARRANGED as u32)
            .map(|n| to((n + 100, 0), good))
            .collect();
        assert!(refused(many, 9).contains("more than the 1000"));
    }

    #[test]
    fn a_change_to_a_field_goes_with_the_page_its_widget_is_on() {
        let edits = opened();
        let pages = edits.state(7).expect("open").pages;
        assert!(pages.len() >= 2, "the fixture has more than one page");
        let patch = FieldPatch {
            removed: Some(true),
            ..FieldPatch::default()
        };
        let on = |page: u64, object: (u32, u16)| FieldTarget {
            object,
            page,
            patch: patch.clone(),
        };
        edits
            .refield(7, vec![on(pages[0].id, (12, 0))], 0)
            .expect("removed");
        edits
            .refield(7, vec![on(pages[1].id, (13, 0))], 0)
            .expect("removed");
        let state = edits
            .command(
                7,
                Command::Delete {
                    page: PageId::from_raw(pages[0].id),
                },
            )
            .expect("deleted");
        assert_eq!(state.fields.len(), 1);
        assert_eq!(state.fields[0].object, (13, 0));
        assert_eq!(edits.plan(7).expect("a plan").field_edits.len(), 1);
        // And comes back with it.
        let state = edits.undo(7).expect("undone");
        assert_eq!(state.fields.len(), 2);
    }

    #[test]
    fn an_arrangement_moves_every_mark_it_names_and_one_undo_puts_them_all_back() {
        use crate::formfields::Kind;
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let mut ids = Vec::new();
        for name in ["One", "Two", "Three"] {
            let state = edits
                .annotate(7, a_field(page, name, Kind::Text), stamped())
                .expect("placed");
            ids.push(state.marks.last().expect("it").id);
        }
        let quads = |state: &EditState| -> Vec<Vec<f32>> {
            ids.iter()
                .map(|id| {
                    let mark = state.marks.iter().find(|m| m.id == *id).expect("the mark");
                    mark.quads.clone()
                })
                .collect()
        };
        let before = quads(&edits.state(7).expect("open"));
        let placed = |at: usize, rect: [f32; 4]| Placement {
            mark: ids[at],

            rect,
        };
        let new = [
            [10.0, 20.0, 110.0, 40.0],
            [10.0, 60.0, 110.0, 80.0],
            [10.0, 100.0, 110.0, 120.0],
        ];
        let moves: Vec<Placement> = (0..3).map(|at| placed(at, new[at])).collect();
        let state = edits.arrange(7, moves.clone(), 5).expect("arranged");
        assert_eq!(quads(&state), new.map(|rect| rect.to_vec()));
        // One press, all three.
        let state = edits.undo(7).expect("undone");
        assert_eq!(quads(&state), before);
        let state = edits.redo(7).expect("redone");
        assert_eq!(quads(&state), new.map(|rect| rect.to_vec()));
        // And the press before it is the last field's placement, not a part of
        // the arrangement left behind.
        edits.undo(7).expect("undone");
        let state = edits.undo(7).expect("undone");
        assert_eq!(state.marks.len(), 2, "the third field is no longer placed");
    }

    #[test]
    fn an_arrangement_that_cannot_be_made_whole_moves_nothing() {
        use crate::formfields::Kind;
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, a_field(page, "One", Kind::Text), stamped())
            .expect("placed");
        let field = state.marks.last().expect("it").id;
        let state = edits
            .annotate(7, of_kind(MarkKind::Square, page), stamped())
            .expect("placed");
        let square = state.marks.last().expect("it").id;
        let state = edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let highlight = state.marks.last().expect("it").id;
        let good = [10.0, 20.0, 110.0, 40.0];
        let to = |mark: u64, rect: [f32; 4]| Placement { mark, rect };
        let before = serde_json::to_value(edits.state(7).expect("open").marks).expect("json");
        let refused = |moves: Vec<Placement>, sweep: u64| {
            let why = edits.arrange(7, moves, sweep).expect_err("refused");
            let after = serde_json::to_value(edits.state(7).expect("open").marks).expect("json");
            assert_eq!(after, before, "{why}");
            why
        };
        // The good placement comes first each time: it must not have been made.
        assert!(refused(vec![], 5).contains("nothing was selected"));
        assert!(refused(vec![to(field, good)], 0).contains("one gesture"));
        assert!(refused(vec![to(field, good), to(field, good)], 5).contains("placed twice"));
        assert!(refused(
            vec![to(square, good), to(field, [10.0, 20.0, 17.0, 40.0])],
            5
        )
        .contains("at least 8 by 8"));
        assert!(refused(vec![to(square, good), to(highlight, good)], 5).contains("Highlight"));
        assert_eq!(
            refused(
                vec![to(field, good), to(square, [10.0, 20.0, 10.0, 40.0])],
                5
            ),
            "that mark covers nothing"
        );
        let many: Vec<Placement> = (0..=MAX_ARRANGED as u64)
            .map(|n| to(n + 1000, good))
            .collect();
        assert!(refused(many, 5).contains("more than the 1000"));
        // The control: the same two, both able to go, go.
        assert!(edits
            .arrange(7, vec![to(field, good), to(square, good)], 5)
            .is_ok());
    }

    #[test]
    fn a_mark_that_is_not_one_rectangle_is_not_resized() {
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let highlight = state.marks[0].id;
        assert!(edits
            .reshape(7, highlight, [10.0, 20.0, 60.0, 50.0])
            .expect_err("a highlight takes its shape from words")
            .contains("Highlight"));
        let state = edits
            .annotate(7, of_kind(MarkKind::Square, page), stamped())
            .expect("placed");
        let square = state.marks.last().expect("it").id;
        for nothing in [
            [10.0, 20.0, 10.0, 50.0],
            [10.0, 20.0, 60.0, 20.0],
            [60.0, 20.0, 10.0, 50.0],
            [10.0, f32::NAN, 60.0, 50.0],
            [10.0, 20.0, f32::INFINITY, 50.0],
        ] {
            assert_eq!(
                edits
                    .reshape(7, square, nothing)
                    .expect_err("covers nothing"),
                "that mark covers nothing",
                "{nothing:?}"
            );
        }
        assert!(edits.reshape(7, 999, [10.0, 20.0, 60.0, 50.0]).is_err());
        assert!(edits.reshape(99, square, [10.0, 20.0, 60.0, 50.0]).is_err());
        // Nothing above was journalled: the box is where it was placed.
        let state = edits.state(7).expect("open");
        let quads = &state
            .marks
            .iter()
            .find(|m| m.id == square)
            .expect("it")
            .quads;
        assert_eq!(quads, &[72.0, 100.0, 300.0, 118.0]);
    }

    #[test]
    fn a_field_is_named_as_a_field_may_be_and_once() {
        use crate::formfields::Kind;
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        for (name, why) in [
            ("", "a field needs a name"),
            ("a.b", "contains a period"),
            (" x", "begins or ends with a space"),
        ] {
            let refused = edits
                .annotate(7, a_field(page, name, Kind::Text), stamped())
                .expect_err("refused");
            assert!(refused.contains(why), "{name:?}: {refused}");
        }
        let state = edits
            .annotate(7, a_field(page, "Name", Kind::Text), stamped())
            .expect("placed");
        let first = state.marks[0].id;
        assert!(edits
            .annotate(7, a_field(page, "Name", Kind::Checkbox), stamped())
            .expect_err("a second field of the same name")
            .contains("another field placed here has this name"));
        let state = edits
            .annotate(7, a_field(page, "Other", Kind::Checkbox), stamped())
            .expect("placed");
        assert_eq!(state.marks.len(), 2, "the refused ones left nothing");
        let second = state
            .marks
            .iter()
            .find(|m| m.note == "Other")
            .expect("it")
            .id;

        // Renaming is held to the same rule, and a field may keep its own name.
        assert!(edits
            .renote(7, second, "Name".into())
            .expect_err("renamed onto the first")
            .contains("another field placed here has this name"));
        assert!(edits
            .renote(7, second, "a.b".into())
            .expect_err("renamed to what no field can be called")
            .contains("contains a period"));
        assert!(edits.renote(7, first, "Name".into()).is_ok());
        let state = edits.renote(7, second, "Renamed".into()).expect("renamed");
        assert!(state.marks.iter().any(|m| m.note == "Renamed"));
        // A removed field gives its name back.
        edits.unannotate(7, first, 0).expect("removed");
        assert!(edits.renote(7, second, "Name".into()).is_ok());
        // And a note on a mark that is no field is not held to any of it.
        let state = edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let highlight = state
            .marks
            .iter()
            .find(|m| m.kind == MarkKind::Highlight)
            .expect("it")
            .id;
        assert!(edits.renote(7, highlight, "a.b".into()).is_ok());
        // Nor does its note hold a name: only a field's does.
        edits.renote(7, highlight, "Fresh".into()).expect("noted");
        assert!(edits
            .annotate(7, a_field(page, "Fresh", Kind::Text), stamped())
            .is_ok());
    }

    #[test]
    fn text_on_its_pages_makes_a_plan_neither_the_file_nor_an_append() {
        let edits = opened();
        let mut plan = edits.plan(7).expect("a plan");
        assert!(plan.is_identity(), "the control");
        plan.added_text = vec![crate::addedtext::AddedText::page_numbers()];
        assert!(
            !plan.is_identity(),
            "a copy with page numbers is not the file's bytes"
        );
        // Beside a mark, which alone could be appended: what stops the append
        // is the text and nothing else.
        let page = edits.state(7).expect("state").pages[0].id;
        edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let mut marked = edits.plan(7).expect("a plan");
        assert!(marked.is_appendable(), "the control");
        marked.added_text = plan.added_text;
        assert!(
            !marked.is_appendable(),
            "text on a page rewrites its content"
        );
    }

    #[test]
    fn the_tab_order_is_asked_for_once_planned_and_undone() {
        let edits = opened();
        assert!(!edits.state(7).expect("state").tab_order);
        assert!(edits.plan(7).expect("a plan").is_identity());
        let state = edits.order_tabs(7).expect("asked");
        assert!(state.tab_order && state.dirty);
        let plan = edits.plan(7).expect("a plan");
        assert!(plan.tab_order);
        assert!(!plan.is_identity(), "it is a change to the file");
        // Beside a mark, which alone could be appended: what stops the
        // append is the order and nothing else.
        edits.undo(7).expect("undone");
        let page = edits.state(7).expect("state").pages[0].id;
        edits.annotate(7, a_mark(page), stamped()).expect("marked");
        assert!(edits.plan(7).expect("a plan").is_appendable());
        edits.order_tabs(7).expect("asked");
        assert!(
            !edits.plan(7).expect("a plan").is_appendable(),
            "it rewrites a page's list"
        );
        edits.undo(7).expect("undone");
        edits.undo(7).expect("undone");
        edits.order_tabs(7).expect("asked");
        assert!(edits
            .order_tabs(7)
            .expect_err("asked twice")
            .contains("already"));
        let state = edits.undo(7).expect("undone");
        assert!(!state.tab_order && !state.dirty);
        assert!(!edits.plan(7).expect("a plan").tab_order);
        assert!(edits.redo(7).expect("redone").tab_order);
        // A change to a field of the file alone is a change to the file too.
        edits.undo(7).expect("undone");
        let page = edits.state(7).expect("state").pages[0].id;
        edits
            .refield(
                7,
                vec![FieldTarget {
                    object: (12, 0),
                    page,
                    patch: FieldPatch {
                        removed: Some(true),
                        ..FieldPatch::default()
                    },
                }],
                0,
            )
            .expect("removed");
        assert!(!edits.plan(7).expect("a plan").is_identity());
    }

    #[test]
    fn marks_made_under_one_gesture_are_one_step_of_undo() {
        use crate::formfields::Kind;
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        edits
            .annotate(7, a_field(page, "First", Kind::Text), stamped())
            .expect("placed alone");
        for name in ["Copy 1", "Copy 2"] {
            edits
                .annotate_in(7, a_field(page, name, Kind::Text), stamped(), 41)
                .expect("placed under the gesture");
        }
        assert_eq!(edits.state(7).expect("state").marks.len(), 3);
        let state = edits.undo(7).expect("undone");
        let left: Vec<&str> = state.marks.iter().map(|m| m.note.as_str()).collect();
        assert_eq!(left, ["First"], "both copies go with one undo");
        let state = edits.redo(7).expect("redone");
        assert_eq!(state.marks.len(), 3);
        // With no gesture each is its own step.
        edits
            .annotate_in(7, a_field(page, "Alone", Kind::Text), stamped(), 0)
            .expect("placed");
        assert_eq!(edits.undo(7).expect("undone").marks.len(), 3);
    }

    #[test]
    fn radio_buttons_share_their_groups_name_and_not_a_value() {
        use crate::formedit::Props;
        use crate::formfields::{Kind, Placed};
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let button = |group: &str, value: &str| NewMark {
            field: Some(Placed {
                options: vec![value.into()],
                ..Kind::Radio.into()
            }),
            ..a_field(page, group, Kind::Radio)
        };
        let placed = |mark: NewMark| edits.annotate(7, mark, stamped());
        let id_of = |state: EditState| state.marks.last().expect("it").id;
        let card = id_of(placed(button("Pay", "Card")).expect("the first"));
        let cash = id_of(placed(button("Pay", "Cash")).expect("the same name, another value"));
        assert!(placed(button("Pay", "Card"))
            .expect_err("a value twice")
            .contains("another button of this group has the value `Card`"));
        // The same value in another group is that group's own.
        let other = id_of(placed(button("Send", "Card")).expect("another group"));
        // Nothing but a radio button shares a name, either way round.
        assert!(placed(a_field(page, "Pay", Kind::Text))
            .expect_err("a text field named as the group")
            .contains("another field placed here has this name"));
        placed(a_field(page, "Name", Kind::Text)).expect("a text field");
        assert!(placed(button("Name", "A"))
            .expect_err("a button named as a text field")
            .contains("another field placed here has this name"));
        // One value, and never `Off`.
        assert!(placed(a_field(page, "Pay", Kind::Radio))
            .expect_err("no value")
            .contains("a radio button has one value"));
        assert!(placed(button("Pay", "Off"))
            .expect_err("Off")
            .contains("when nothing is chosen"));
        // A new value must not be a sibling's, and a move into a group must
        // not bring one it has.
        let value = |to: &str| Props {
            options: Some(vec![to.into()]),
            ..Props::default()
        };
        assert!(edits
            .refit(7, cash, value("Card"))
            .expect_err("a sibling's value")
            .contains("has the value `Card`"));
        let state = edits.refit(7, cash, value("Cheque")).expect("a free value");
        let now = state.marks.iter().find(|m| m.id == cash).expect("it");
        assert_eq!(now.field.as_ref().expect("a field").options, ["Cheque"]);
        assert!(edits
            .renote(7, other, "Pay".into())
            .expect_err("it would bring Card into a group that has it")
            .contains("has the value `Card`"));
        edits.refit(7, card, value("Visa")).expect("freed");
        assert!(edits.renote(7, other, "Pay".into()).is_ok());
        // The plan carries three buttons of one name.
        let plan = edits.plan(7).expect("a plan");
        let group: Vec<&str> = plan
            .marks
            .iter()
            .filter(|m| m.note.as_str() == "Pay")
            .map(|m| m.field.as_ref().expect("a field").options[0].as_str())
            .collect();
        assert_eq!(group, ["Visa", "Cheque", "Card"]);
    }

    #[test]
    fn the_reply_carries_the_colour_the_mark_has_now() {
        // `snapshot`'s half, and it needs its own test for the reason the
        // rectangle's does: `docmodel`'s `color_of` is proved against the
        // accessor directly, which says nothing about whether the reply asks
        // it. The overlay paints from this field, so taking `mark.color` here
        // leaves a recoloured mark on screen in the colour it was made in.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let mark = state.marks[0].id;
        assert_ne!(state.marks[0].color, GREEN, "the fixture is already green");

        let state = edits.recolor(7, mark, GREEN).expect("recoloured");
        assert_eq!(state.marks[0].color, GREEN);
    }

    #[test]
    fn a_saved_file_is_written_in_the_colour_the_mark_has_now() {
        // The plan is what `save.rs` writes `/C` and the appearance stream from,
        // and it reads the same accessor. Without this a recolour would show on
        // screen and save in the old colour --- which is the shape of wrong
        // `markband.ts` was written to end: the reader cannot tell until the
        // file is reopened, and then the mark changes under them.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let mark = state.marks[0].id;

        edits.recolor(7, mark, GREEN).expect("recoloured");
        assert_eq!(edits.plan(7).expect("plan").marks[0].color, GREEN);
    }

    #[test]
    fn a_colour_that_is_not_a_number_is_clamped_at_this_door_too() {
        // The second route into `/C`. `channel`'s note is about a `NewMark`, and
        // a recolour reaches the same field by a different command --- so a
        // sender could put `inf` in a content stream through the one that only
        // changes an appearance, and `save.rs` would write the three letters.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let mark = state.marks[0].id;

        let state = edits
            .recolor(7, mark, [f32::INFINITY, -1.0, 2.0])
            .expect("recoloured");
        assert_eq!(state.marks[0].color, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn recolouring_a_mark_that_is_gone_says_which_of_the_two_it_is() {
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits.annotate(7, a_mark(page), stamped()).expect("marked");
        let mark = state.marks[0].id;
        edits.unannotate(7, mark, 0).expect("removed");

        assert_eq!(
            edits.recolor(7, mark, GREEN),
            Err("that mark has already been removed".to_string())
        );
        assert_eq!(
            edits.recolor(7, 9999, GREEN),
            Err("no such mark".to_string())
        );
        assert_eq!(edits.recolor(8, mark, GREEN), Err(unknown(8)));
    }

    #[test]
    fn a_saved_file_is_written_from_what_survived_the_eraser() {
        // The plan is what `save.rs` writes `/InkList` and `/Rect` from, and it
        // reads the same accessors the snapshot does. Without that, a document
        // could look right in the window and save the erased stroke.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(7, three_strokes(page), stamped())
            .expect("drawn");
        let mark = state.marks[0].id;
        let before = edits.plan(7).expect("plan").marks[0].quads[0];

        edits.erase(7, mark, vec![2], 0).expect("erased");
        let planned = &edits.plan(7).expect("plan").marks[0];
        assert_eq!(
            planned.strokes.len(),
            2,
            "the plan still holds three strokes"
        );
        assert!(
            planned.quads[0].bottom < before.bottom,
            "the rectangle a save writes still reaches the erased stroke"
        );
    }

    /// A drawing sent the way the viewer sends one: strokes, and no rectangle.
    fn a_drawing(page: u64, strokes: Vec<Vec<f32>>) -> NewMark {
        NewMark {
            kind: MarkKind::Ink,
            stamp: None,
            field: None,
            image: None,
            reply_to: None,
            page,
            quads: Vec::new(),
            strokes,
            color: [0.85, 0.15, 0.15],
            width: INK_WIDTH,
            author: "a reader".to_string(),
            note: Default::default(),
        }
    }

    /// A drawing made with a wider nib than the last one.
    fn a_wide_drawing(page: u64, strokes: Vec<Vec<f32>>) -> NewMark {
        NewMark {
            width: BROAD,
            ..a_drawing(page, strokes)
        }
    }

    /// A nib no swatch offers and every layer here has to carry, chosen so that
    /// no assertion below can pass by agreeing with [`INK_WIDTH`].
    const BROAD: f64 = 8.0;

    #[test]
    fn the_rectangle_is_padded_by_half_the_nib_the_reader_chose() {
        // The sibling below proves the pad exists at all, with the default nib,
        // and it cannot see this: at one width a derivation reading the mark and
        // one reading the constant agree on every number. So the discriminating
        // fixture is a *second* width, and the assertion is the difference
        // between the two rectangles rather than either one of them.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        let line = vec![vec![50.0, 50.0, 50.0, 300.0]];

        let first = edits
            .annotate(7, a_drawing(id, line.clone()), stamped())
            .expect("the default nib");
        let narrow_id = first.marks[0].id;
        let narrow = first.marks[0].quads.clone();

        // By id rather than by position. Both drawings are on the page by the
        // second reply, and reading `marks[0]` twice compares the narrow
        // rectangle with itself --- which is what the first draft of this did,
        // and it fails in the direction that says the feature does not work.
        let both = edits
            .annotate(7, a_wide_drawing(id, line), stamped())
            .expect("a broad nib");
        let wide = both
            .marks
            .iter()
            .find(|m| m.id != narrow_id)
            .expect("the second drawing")
            .quads
            .clone();

        // Half the difference in width, on each side of a line with no width of
        // its own. Written as the growth rather than as two absolute numbers so
        // that moving either constant leaves the check true and pointed at the
        // same property.
        let grew = ((BROAD - INK_WIDTH) / 2.0) as f32;
        assert!(
            (narrow[0] - wide[0] - grew).abs() < 0.01,
            "the broad nib's box did not grow on the left: {narrow:?} {wide:?}"
        );
        assert!(
            (wide[2] - narrow[2] - grew).abs() < 0.01,
            "nor on the right: {narrow:?} {wide:?}"
        );
    }

    #[test]
    fn erasing_a_stroke_keeps_the_nib_the_drawing_was_made_with() {
        // `Doc::reink` re-derives the rectangle, and the width it pads by is the
        // one thing about the drawing it cannot read from the strokes it was
        // handed. Reaching for `INK_WIDTH` there would shrink a broad drawing's
        // box the first time a reader rubbed one stroke out of it, leaving ink
        // outside its own `/Rect` --- which no reader on screen would see and
        // every foreign reader would clip.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(
                7,
                a_wide_drawing(
                    page,
                    vec![
                        vec![72.0, 90.0, 300.0, 90.0],
                        vec![72.0, 150.0, 300.0, 150.0],
                    ],
                ),
                stamped(),
            )
            .expect("drawn");
        let mark = state.marks[0].id;

        let after = edits.erase(7, mark, vec![1], 0).expect("erased").marks[0]
            .quads
            .clone();
        let pad = (BROAD / 2.0) as f32;
        assert!(
            (after[1] - (90.0 - pad)).abs() < 0.01,
            "the surviving stroke's box is padded by half the broad nib: {after:?}"
        );
        assert!(
            (after[3] - (90.0 + pad)).abs() < 0.01,
            "and on the other side: {after:?}"
        );
    }

    #[test]
    fn the_reply_and_the_plan_both_carry_the_nib() {
        // Two readers of one field, and neither is reached by the other's test.
        // The overlay paints ink from `MarkView::width` and the writer draws it
        // from `PlannedMark::width`; a mark that reached one with the chosen nib
        // and the other with the default would be a drawing that changed weight
        // the moment it was saved, which is exactly the shape a reader cannot
        // diagnose.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        let state = edits
            .annotate(
                7,
                a_wide_drawing(page, vec![vec![50.0, 50.0, 90.0, 90.0]]),
                stamped(),
            )
            .expect("drawn");

        assert_eq!(state.marks[0].width, BROAD, "the overlay's copy");
        assert_eq!(
            edits.plan(7).expect("plan").marks[0].width,
            BROAD,
            "the writer's copy"
        );
    }

    #[test]
    fn a_nib_that_is_not_a_number_is_clamped_at_this_door_too() {
        // The fourth door, and it opens onto the same content stream as the
        // three above: `1e40` is valid JSON, is `f64::INFINITY` here, and is the
        // three letters `inf` where `save.rs` writes `{width} w`. A file with
        // that in a content stream is one no reader can parse, written and
        // signed by tpdf.
        //
        // Clamped rather than refused, unlike the geometry beside it --- see
        // `nib`. So the check is that every one of these produces a width a
        // content stream can carry, and the control is that a width inside the
        // range is left exactly alone.
        let edits = opened();
        let page = edits.state(7).expect("open").pages[0].id;
        for sent in [
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            1e40,
            -1e40,
            0.0,
            -3.0,
        ] {
            let state = edits
                .annotate(
                    7,
                    NewMark {
                        width: sent,
                        ..a_drawing(page, vec![vec![50.0, 50.0, 90.0, 90.0]])
                    },
                    stamped(),
                )
                .expect("taken");
            let got = state.marks.last().expect("a mark").width;
            assert!(
                got.is_finite() && (NIB_MIN..=NIB_MAX).contains(&got),
                "{sent} came through as {got}"
            );
        }

        // The control. Without it every assertion above is satisfied by a door
        // that answers `INK_WIDTH` to everything, which would silently throw
        // away every nib a reader picks.
        let state = edits
            .annotate(
                7,
                a_wide_drawing(page, vec![vec![50.0, 50.0, 90.0, 90.0]]),
                stamped(),
            )
            .expect("taken");
        assert_eq!(state.marks.last().expect("a mark").width, BROAD);
    }

    #[test]
    fn a_drawings_rectangle_is_derived_here_and_padded_by_half_a_line() {
        // **This is the only test that reaches the derivation.** `docmodel`'s
        // own tests build the `Mark` by hand, so they exercise `Stroke::bounds`
        // and say nothing about whether anything calls it or with what --- which
        // is how the mutation that takes the pad to zero came back SURVIVED with
        // the model's tests all green. The harness found a real gap, and this is
        // it: the padding decision lives on this side of the boundary.
        //
        // A straight vertical line, which is what a reader ruling a margin
        // draws. Its tight bounds have **no width**, and `covers_area` rejects
        // those --- so without the pad this is refused and a reader is told the
        // line they can see covers nothing.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        let vertical = vec![vec![50.0, 50.0, 50.0, 300.0]];

        let state = edits
            .annotate(7, a_drawing(id, vertical), stamped())
            .expect("a straight line is a drawing");
        let mark = &state.marks[0];

        // One rectangle, which the sender did not supply.
        assert_eq!(
            mark.quads.len(),
            4,
            "one derived rectangle: {:?}",
            mark.quads
        );
        let [left, top, right, bottom] =
            [mark.quads[0], mark.quads[1], mark.quads[2], mark.quads[3]];
        let pad = (crate::docmodel::INK_WIDTH / 2.0) as f32;
        assert!(
            (left - (50.0 - pad)).abs() < 0.01 && (right - (50.0 + pad)).abs() < 0.01,
            "the rectangle is the stroke grown by half a line: {left} {right}"
        );
        assert!(
            (top - (50.0 - pad)).abs() < 0.01 && (bottom - (300.0 + pad)).abs() < 0.01,
            "and in the other direction too: {top} {bottom}"
        );
        // The strokes reach the reply as well, or the overlay cannot draw them.
        assert_eq!(mark.strokes, vec![vec![50.0, 50.0, 50.0, 300.0]]);
    }

    /// A region to mark for removal, in the shape the wire sends.
    const REGION: [f32; 4] = [72.0, 100.0, 300.0, 118.0];

    #[test]
    fn search_redaction_batches_are_all_or_nothing() {
        let edits = opened();
        let page = edits.state(7).unwrap().pages[0].id;
        let mut batch = vec![(page, REGION); 4];
        batch[3].0 = u64::MAX;
        assert!(edits.redact_many(7, &batch).is_err());
        assert!(edits.state(7).unwrap().redactions.is_empty());
        batch[3].0 = page;
        assert_eq!(edits.redact_many(7, &batch).unwrap().redactions.len(), 4);
        assert_eq!(
            edits.redact_many(7, &batch[..3]).unwrap().redactions.len(),
            7
        );
        assert_eq!(edits.undo(7).unwrap().redactions.len(), 4);
        assert_eq!(edits.redo(7).unwrap().redactions.len(), 7);
    }

    #[test]
    fn a_pending_redaction_reaches_the_reply_and_no_plan() {
        // **The load-bearing test of the whole two-list arrangement.** A
        // redaction is an instruction to destroy content; a plan is what a save
        // writes into a file. If one could reach the other, tpdf would write a
        // reader's pending redactions into a document as annotations --- an
        // outline over words that are still there, in a file that has been
        // handed on. Both directions in one test, because a reply that carried
        // it and a plan that also did would satisfy either half alone.
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;
        edits
            .annotate(7, a_mark(page), stamped())
            .expect("the model takes the mark");
        let state = edits.redact(7, page, REGION).expect("the model takes it");

        assert_eq!(state.redactions.len(), 1);
        assert_eq!(state.redactions[0].page, page);
        assert_eq!(state.redactions[0].area, REGION);
        // The mark is still there and is still the only thing a writer sees.
        assert_eq!(state.marks.len(), 1);
        assert_eq!(edits.plan(7).expect("plan").marks.len(), 1);

        // And the control: the plan of a document with a redaction is the plan
        // of the same document without one. Asserting `marks.len() == 1` alone
        // would pass for a plan that had grown a second field carrying it.
        let clean = Edits::default();
        clean.open(8, 3, None);
        let same = clean.state(8).expect("state").pages[1].id;
        clean
            .annotate(8, a_mark(same), stamped())
            .expect("the model takes the mark");
        assert_eq!(
            edits.plan(7).expect("plan").marks,
            clean.plan(8).expect("plan").marks
        );
    }

    #[test]
    fn a_pending_redaction_makes_the_document_dirty_and_is_undoable() {
        // Dirty because it is an unsaved change to what the reader is looking
        // at --- the overlay draws it --- even though no byte of the document
        // has moved. Undoable because step 2 is a review, and a review a reader
        // cannot act on is a formality.
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;
        assert!(!edits.state(7).expect("state").dirty);

        let state = edits.redact(7, page, REGION).expect("the model takes it");
        assert!(state.dirty);
        assert!(state.can_undo);

        let back = edits.undo(7).expect("undo");
        assert!(back.redactions.is_empty());
        assert!(!back.dirty);
    }

    #[test]
    fn a_redaction_can_be_taken_back_off_by_the_identity_the_reply_gave_it() {
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;
        let id = edits.redact(7, page, REGION).expect("redact").redactions[0].id;

        assert!(edits
            .unredact(7, id)
            .expect("unredact")
            .redactions
            .is_empty());
        // A stale panel row asking twice is told which answer it is getting,
        // and an id nobody issued is the other one.
        assert_eq!(
            edits.unredact(7, id),
            Err("that redaction has already been removed".to_string())
        );
        assert_eq!(edits.unredact(7, 999), Err("no such redaction".to_string()));
    }

    #[test]
    fn a_region_whose_geometry_is_not_finite_is_refused_rather_than_marked() {
        // `a_mark_whose_geometry_is_not_finite_is_refused_rather_than_written`
        // for the redaction door. The damage differs: an infinite corner on a
        // mark writes `inf` into a content stream, and on a region it compares
        // true against every object on the page --- one drag that silently
        // covers the document.
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;

        for bad in [f32::INFINITY, f32::NEG_INFINITY] {
            assert!(edits
                .redact(7, page, [72.0, 100.0, bad, 118.0])
                .expect_err("refused")
                .starts_with("a redaction cannot have a corner at"));
        }
        // NaN is caught here rather than by the model's own emptiness check,
        // because `is_finite` is false for it and this guard is the outer one.
        // That is the trap about a caller that validates first: the model's
        // `EmptyRedaction` for a NaN corner is unreachable through this door,
        // and it is covered by the test that calls `Doc::redact` directly.
        assert_eq!(
            edits.redact(7, page, [72.0, 100.0, f32::NAN, 118.0]),
            Err("a redaction cannot have a corner at NaN".to_string())
        );
        assert!(edits.state(7).expect("state").redactions.is_empty());
    }

    #[test]
    fn a_mark_is_carried_into_the_plan_for_the_page_it_is_on() {
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        edits
            .annotate(7, a_mark(id), stamped())
            .expect("the model takes the mark");

        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.marks.len(), 1);
        // The page's *position in the plan*, which is what the writer resolves
        // against the list of page objects it builds. A plan naming the model's
        // id would name nothing `lopdf` knows; a plan naming the baseline page
        // could not name a page tpdf made at all. Unedited here, so the position
        // and the baseline number agree --- which is why the moved-page test
        // below is the one that can tell them apart.
        assert_eq!(plan.marks[0].at, 1);
        assert_eq!(plan.marks[0].author, "a reader");
    }

    #[test]
    fn comment_formatting_is_journalled_with_its_text() {
        use crate::comment_text::{Body, Style};
        let edits = opened();
        let page = edits.state(7).unwrap().pages[0].id;
        let mark = edits.annotate(7, a_mark(page), stamped()).unwrap().marks[0].id;
        let styled = Body::Formatted {
            text: "plain words".into(),
            styles: vec![Style(0, 5, 1)],
        };
        edits.renote(7, mark, "plain words".into()).unwrap();
        let state = edits.renote(7, mark, styled.clone()).unwrap();
        assert_eq!(state.marks[0].styles, styled.styles());
        assert!(edits.undo(7).unwrap().marks[0].styles.is_empty());
        assert_eq!(edits.redo(7).unwrap().marks[0].styles, styled.styles());
        let plan = edits.plan(7).unwrap();
        assert_eq!(plan.marks[0].note, styled);
        let reply = edits
            .rewrite(7, (12, 0), page, styled.clone(), stamped())
            .unwrap();
        assert_eq!(reply.notes[0].styles, styled.styles());
        assert_eq!(edits.plan(7).unwrap().notes[0].body, styled);
    }

    #[test]
    fn a_rewritten_comment_reaches_the_reply_and_the_plan_by_the_files_own_name() {
        // Both directions in one test for the crop test's reason below: a reply
        // that carried the new body and a plan that did not would show an
        // edited comment in the panel and save the old words.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        edits
            .rewrite(7, (12, 0), id, "what I think".into(), stamped())
            .expect("the model takes the rewrite");

        let state = edits.state(7).expect("state");
        assert_eq!(state.notes.len(), 1);
        assert_eq!(state.notes[0].object, (12, 0));
        assert_eq!(state.notes[0].page, id);
        assert_eq!(state.notes[0].body.as_str(), "what I think");
        assert_eq!(state.notes[0].made, stamped());
        // A journalled command, so the document differs from the file --- which
        // is what puts the save in front of the reader at all.
        assert!(state.dirty);
        assert!(state.can_undo);

        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.notes.len(), 1);
        // **The object, not a page and not a position.** Everything else in a
        // plan is addressed by the page's place in the file; this is the one
        // thing the file itself named, and it is what survives the round trip
        // through the frontend that `annots::Comment::id` cannot.
        assert_eq!(plan.notes[0].object, (12, 0));
        assert_eq!(plan.notes[0].body.as_str(), "what I think");
        assert_eq!(plan.notes[0].made, stamped());
        // The control: a plan that only rewrites a comment adds no mark, so a
        // writer cannot mistake one for the other.
        assert!(plan.marks.is_empty());
    }

    #[test]
    fn a_subset_takes_the_rewrites_on_the_pages_it_names_and_leaves_the_rest() {
        // The reason `planned_notes` is driven by the pages. A subset writes a
        // file holding only what it names, so an edit to a comment on a page it
        // did not take would be written onto an object that file sweeps out ---
        // and the reader would have paid for a save that changed nothing.
        let edits = opened();
        let pages = edits.state(7).expect("state").pages;
        edits
            .rewrite(7, (12, 0), pages[0].id, "on the first".into(), stamped())
            .expect("rewrite");
        edits
            .rewrite(7, (34, 0), pages[1].id, "on the second".into(), stamped())
            .expect("rewrite");

        let whole = edits.plan(7).expect("plan");
        assert_eq!(whole.notes.len(), 2);

        let subset = edits.plan_subset(7, &[1, 2]).expect("subset");
        assert_eq!(
            subset
                .notes
                .iter()
                .map(|note| note.object)
                .collect::<Vec<_>>(),
            vec![(34, 0)]
        );
    }

    #[test]
    fn a_comment_with_no_object_of_its_own_is_refused_here_and_spends_nothing() {
        // Object 0 is the head of the free list and can never be an indirect
        // object, so a plan naming it is a defect on this side rather than a
        // file that changed under the reader. Refused here because this is the
        // boundary the number arrives at --- the model has never read the file
        // and could not tell object 0 from object 12.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[0].id;
        assert_eq!(
            edits.rewrite(7, (0, 0), id, "mine".into(), stamped()),
            Err("that comment has no object to write over".to_string())
        );
        let state = edits.state(7).expect("state");
        assert!(state.notes.is_empty());
        // Nothing was journalled, so the reader has no undo step in front of
        // them for a command that was refused.
        assert!(!state.dirty);
    }

    #[test]
    fn a_body_longer_than_a_note_may_be_is_refused_before_the_lock() {
        // The same bound `renote` applies, and it is here rather than inherited:
        // this is a second route into `/Contents`, and a bound enforced on one
        // of two routes is not enforced.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[0].id;
        let too_much = "x".repeat(crate::textbox::MAX_NOTE_CHARS + 1);
        assert!(edits
            .rewrite(7, (12, 0), id, too_much.into(), stamped())
            .is_err());
        assert!(edits.state(7).expect("state").notes.is_empty());
    }

    #[test]
    fn a_crop_reaches_the_reply_and_the_plan_and_clearing_it_removes_it() {
        // The crop crosses the boundary twice, like a mark's kind: in on the
        // command, out on `PageView`, and through the plan to the writer. Both
        // directions in one test, because a reply that carried it and a plan
        // that did not would put a crop on screen that no saved file has.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        let want = [10.0, 20.0, 300.0, 400.0];

        let state = edits.crop(7, id, Some(want)).expect("the model takes it");
        assert_eq!(state.pages[1].crop, Some(want));
        assert_eq!(edits.plan(7).expect("plan").pages[1].crop, Some(want));
        // The control: only that page. A crop written across the order would
        // satisfy every assertion above.
        assert_eq!(state.pages[0].crop, None);

        let cleared = edits.crop(7, id, None).expect("the model clears it");
        assert_eq!(cleared.pages[1].crop, None);
        assert_eq!(edits.plan(7).expect("plan").pages[1].crop, None);
    }

    #[test]
    fn a_crop_that_encloses_nothing_is_refused_in_the_reader_s_words() {
        // The corners the wrong way round, which is what a rectangle dragged
        // from bottom-right to top-left produces before anyone normalises it.
        // Refused rather than normalised: the model is not the place to guess
        // which of two readings a caller meant.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[0].id;
        let why = edits
            .crop(7, id, Some([300.0, 400.0, 10.0, 20.0]))
            .expect_err("backwards corners");
        assert_eq!(why, "that crop encloses no area");
        // A refusal changes nothing, which is the model's own guarantee and is
        // worth asserting here because this is the caller that would notice.
        assert_eq!(edits.state(7).expect("state").pages[0].crop, None);
    }

    #[test]
    fn the_kind_the_caller_asked_for_reaches_the_plan_and_the_reply() {
        // The one field a caller chooses that the model does not decide, and it
        // crosses the boundary twice: in on `NewMark`, out on `MarkView`, and
        // through the plan to the writer in between. All three kinds in one
        // test rather than one each, so a `kind` hardcoded anywhere along the
        // way cannot be satisfied by whichever one happens to be the default.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        for kind in [
            MarkKind::Highlight,
            MarkKind::Underline,
            MarkKind::StrikeOut,
        ] {
            let state = edits
                .annotate(7, of_kind(kind, id), stamped())
                .expect("the model takes the mark");
            let mark = state.marks.last().expect("a mark");
            assert_eq!(mark.kind, kind, "the reply says {:?}", mark.kind);
            let plan = edits.plan(7).expect("plan");
            assert_eq!(
                plan.marks.last().expect("a planned mark").kind,
                kind,
                "the plan says otherwise"
            );
        }
    }

    #[test]
    fn a_colour_off_the_wire_is_brought_into_the_range_the_model_promises() {
        // `Mark::color` says "in 0..=1" and nothing made it so. The value that
        // matters is not a big number, it is a *non-finite* one: JSON refuses
        // `NaN` and `Infinity` as literals, but `1e40` is valid JSON and is
        // `f32::INFINITY` by the time it is an `f32`. `save.rs` writes each
        // channel with `format!`, so that reaches the content stream as the
        // three letters `inf`, which is a syntax error -- a file tpdf wrote,
        // signed its name to, and no reader can open.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        let mut want = a_mark(id);
        want.color = [f32::INFINITY, -2.0, 40.0];
        edits
            .annotate(7, want, stamped())
            .expect("the mark is taken");

        let plan = edits.plan(7).expect("plan");
        let color = plan.marks[0].color;
        assert_eq!(color, [0.0, 0.0, 1.0], "got {color:?}");
        // And every channel is finite, which is the property `format!` needs
        // and which a range check on its own does not state.
        assert!(color.iter().all(|c| c.is_finite()), "{color:?}");
    }

    #[test]
    fn a_move_by_a_non_finite_offset_is_refused_rather_than_ignored() {
        // The colour's trap on the other door, and the answer differs. `1e40` is
        // valid JSON and is `f32::INFINITY` as an `f32`; added to a rectangle it
        // makes one `save.rs` writes as `inf` with `format!`, which is three
        // letters in the middle of a `/Rect`.
        //
        // **Refused where a colour is substituted**, because zero is a colour and
        // "do not move" is not a move: a reader whose drag silently did nothing
        // has no way to tell that from a broken viewer. No pointer can produce
        // one, so a sender that does is broken and is told so.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        edits
            .annotate(7, a_mark(id), stamped())
            .expect("the mark is taken");
        let mark = edits.state(7).expect("state").marks[0].id;
        let home = edits.state(7).expect("state").marks[0].quads.clone();

        for (dx, dy) in [
            (f32::INFINITY, 0.0),
            (0.0, f32::NEG_INFINITY),
            (f32::NAN, 1.0),
        ] {
            let refused = edits.displace(7, mark, dx, dy);
            assert!(refused.is_err(), "({dx}, {dy}) was taken: {refused:?}");
        }
        assert_eq!(
            edits.state(7).expect("state").marks[0].quads,
            home,
            "and nothing moved"
        );

        // The control, and without it the loop above is satisfied by a method
        // that refuses everything.
        edits.displace(7, mark, 12.0, -3.0).expect("a real offset");
        let moved = edits.state(7).expect("state").marks[0].quads.clone();
        assert_eq!(moved[0], home[0] + 12.0);
        assert_eq!(moved[1], home[1] - 3.0);
        assert!(moved.iter().all(|v| v.is_finite()), "{moved:?}");
    }

    /// The same rule on the door the mark's own geometry comes through.
    ///
    /// `displace` refuses a non-finite *offset* and `channel` clamps a colour;
    /// the coordinates of the mark itself were taken as sent, which is the
    /// number that reaches `/Rect`, `/QuadPoints` and `/InkList`. The model
    /// does not catch it: `Quad::covers_area` is `right > left && bottom > top`,
    /// and an infinity satisfies both, so `[0, 0, 1e40, 1e40]` was a mark that
    /// covered area as far as every layer below here was concerned.
    ///
    /// Both shapes are checked because they arrive by different fields --- a
    /// highlight's rectangle and an ink stroke's points --- and a guard written
    /// for one is not a guard on the other. The control is what stops a method
    /// that refuses every mark from passing.
    #[test]
    fn a_mark_whose_geometry_is_not_finite_is_refused_rather_than_written() {
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;

        for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            let mut want = a_mark(page);
            // The corner `covers_area` reads, so this is the value that would
            // have passed the model's own check.
            want.quads = vec![0.0, 0.0, bad, bad];
            let refused = edits.annotate(7, want, stamped());
            assert!(
                refused.is_err(),
                "a rectangle cornered at {bad} was taken: {refused:?}"
            );

            let mut want = of_kind(MarkKind::Ink, page);
            want.quads = Vec::new();
            want.strokes = vec![vec![10.0, 10.0, bad, 20.0]];
            let refused = edits.annotate(7, want, stamped());
            assert!(
                refused.is_err(),
                "a stroke through {bad} was taken: {refused:?}"
            );
        }
        assert!(
            edits.state(7).expect("state").marks.is_empty(),
            "and none of them reached the model"
        );

        // The control. Without it every assertion above is satisfied by an
        // `annotate` that refuses everything it is handed.
        edits
            .annotate(7, a_mark(page), stamped())
            .expect("an ordinary rectangle");
        let mut ink = of_kind(MarkKind::Ink, page);
        ink.quads = Vec::new();
        ink.strokes = vec![vec![10.0, 10.0, 40.0, 20.0]];
        edits
            .annotate(7, ink, stamped())
            .expect("an ordinary stroke");
        let marks = edits.state(7).expect("state").marks;
        assert_eq!(marks.len(), 2, "both ordinary marks were taken");
        assert!(
            marks.iter().all(|m| m.quads.iter().all(|v| v.is_finite())),
            "and what the model holds is finite: {marks:?}"
        );
    }

    /// A line, an arrow and the shapes of straight sides get the rectangle
    /// round their points, as ink does: the viewer sends no rectangle for them,
    /// and a mark with none would have no `/Rect`, no anchor and no hit test.
    #[test]
    fn a_line_or_a_shape_gets_the_rectangle_round_its_points() {
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;
        for kind in [MarkKind::Line, MarkKind::Arrow, MarkKind::Polyline] {
            let mut want = of_kind(kind, page);
            want.quads = Vec::new();
            want.strokes = vec![vec![100.0, 200.0, 300.0, 200.0]];
            edits.annotate(7, want, stamped()).expect("a line");
        }
        let marks = edits.state(7).expect("state").marks;
        let pad = INK_WIDTH as f32 / 2.;
        for mark in &marks {
            let spread = if mark.kind == MarkKind::Arrow {
                crate::docmodel::arrow_head(INK_WIDTH, 1.) as f32 / 2.
            } else {
                0.
            };
            assert_eq!(
                mark.quads,
                vec![
                    100. - pad,
                    200. - pad - spread,
                    300. + pad,
                    200. + pad + spread
                ]
            );
        }
        assert_eq!(marks.len(), 3);
    }

    #[test]
    fn a_scaled_text_box_wraps_and_saves_at_the_same_physical_size() {
        let edits = opened();
        let page = edits.state(7).unwrap().pages[0].id;
        let mut mark = of_kind(MarkKind::TextBox, page);
        mark.quads = vec![10., 10., 80., 22.];
        mark.note = "REVIEW DATE".into();
        let state = edits.annotate_at_scale(7, mark, stamped(), 0, 2.).unwrap();
        assert_eq!(state.marks[0].lines, ["REVIEW DATE"]);
        assert_eq!(state.marks[0].text_unit, Some(2.));
        assert_eq!(edits.plan(7).unwrap().marks[0].text_size, Some(5.5));
    }

    /// A note past the bound is refused at both doors it can arrive through.
    ///
    /// `annotate` and `renote` are separate entry points and a guard on one is
    /// not a guard on the other --- which is why the check is one function
    /// called twice rather than two copies, and why this drives both.
    ///
    /// What it bounds is work: `wrap` runs for every text box in every state
    /// the model produces, so an unbounded note makes every later edit re-walk
    /// it under the lock. The control is a note comfortably longer than
    /// anything a person types and comfortably inside the bound, so a check
    /// that refused every note would fail here.
    #[test]
    fn a_note_past_the_bound_is_refused_at_both_doors() {
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;
        let bound = crate::textbox::MAX_NOTE_CHARS;

        let mut want = a_mark(page);
        want.note = "a".repeat(bound + 1).into();
        let refused = edits.annotate(7, want, stamped());
        assert!(refused.is_err(), "annotate took it: {refused:?}");
        assert!(
            edits.state(7).expect("state").marks.is_empty(),
            "and no mark reached the model"
        );

        // The control for that half, and the mark the second half needs.
        let mut want = a_mark(page);
        want.note = "a".repeat(bound).into();
        edits
            .annotate(7, want, stamped())
            .expect("a note exactly at the bound is a note");
        let mark = edits.state(7).expect("state").marks[0].id;

        let refused = edits.renote(7, mark, "b".repeat(bound + 1).into());
        assert!(refused.is_err(), "renote took it: {refused:?}");
        assert_eq!(
            edits.state(7).expect("state").marks[0].note.chars().count(),
            bound,
            "and the note the reader had is untouched"
        );

        // The control for the second half.
        edits
            .renote(7, mark, "b".repeat(16).into())
            .expect("an ordinary note");
        assert_eq!(
            edits.state(7).expect("state").marks[0].note.as_str(),
            "b".repeat(16)
        );
    }

    /// A draft is wrapped as the model wraps the note it becomes.
    ///
    /// The model's own lines for a text box, against [`draft_lines`] for the
    /// same words and the same edges. The words are chosen so that the inset
    /// decides a break, and the controls say so: wrapped at the box's whole
    /// width, or at another size, they break somewhere else. A draft that left
    /// the inset out or set the words at another size would not agree with the
    /// model here.
    #[test]
    fn a_draft_breaks_where_the_model_breaks_the_same_note() {
        let edits = opened();
        let page = edits.state(7).expect("state").pages[1].id;
        let note = "nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn nnnn and more words after it";
        let mut want = of_kind(MarkKind::TextBox, page);
        want.note = note.into();
        let state = edits.annotate(7, want, stamped()).expect("placed");
        let mark = &state.marks[0];
        assert!(mark.lines.len() > 1, "the note wraps: {:?}", mark.lines);

        let (left, right) = (mark.quads[0], mark.quads[2]);
        assert_eq!(draft_lines(note, left, right).expect("a draft"), mark.lines);
        let whole = f64::from(right - left);
        assert_ne!(textbox::wrap(note, textbox::SIZE, whole), mark.lines);
        assert_ne!(
            textbox::wrap(note, textbox::SIZE - 1.0, whole - textbox::INSET * 2.0),
            mark.lines
        );
        // And asking stored nothing: the note and its lines are as they were.
        let after = edits.state(7).expect("state");
        assert_eq!(after.marks.len(), 1);
        assert_eq!(after.marks[0].note, note);
        assert_eq!(after.marks[0].lines, mark.lines);
    }

    /// A draft is bounded as a note is, and by nothing else.
    #[test]
    fn a_draft_past_the_note_bound_is_refused_and_one_at_it_is_not() {
        let bound = crate::textbox::MAX_NOTE_CHARS;
        assert!(draft_lines(&"a".repeat(bound + 1), 0.0, 200.0).is_err());
        assert!(draft_lines(&"a".repeat(bound), 0.0, 200.0).is_ok());
        // What no font here can write is still laid out: see `draft_lines`.
        assert_eq!(
            draft_lines("سلام", 0.0, 200.0).expect("a draft"),
            vec!["سلام".to_string()]
        );
    }

    #[test]
    fn pending_links_follow_the_selected_page_through_reorder_and_extraction() {
        let edits = opened();
        let pages = edits.state(7).unwrap().pages;
        let mut link = of_kind(MarkKind::Link, pages[2].id);
        link.note = "page 2".into();
        let added = edits.annotate(7, link, String::new()).unwrap();
        let mark = added.marks[0].id;
        assert_eq!(&*edits.plan(7).unwrap().marks[0].note, "2");
        assert_eq!(&*edits.plan_subset(7, &[1, 2]).unwrap().marks[0].note, "1");
        assert!(edits.plan_subset(7, &[0, 2]).is_err());
        let after = edits.delete(7, pages[0].id).unwrap();
        assert_eq!(after.marks[0].note, "1");
        edits.renote(7, mark, "2".into()).unwrap();
        assert_eq!(&*edits.plan(7).unwrap().marks[0].note, "2");
        edits.undo(7).unwrap();
        assert_eq!(&*edits.plan(7).unwrap().marks[0].note, "1");
        edits.delete(7, pages[1].id).unwrap();
        assert!(edits.plan(7).is_err());
        edits.undo(7).unwrap();
        assert_eq!(&*edits.plan(7).unwrap().marks[0].note, "1");
    }

    #[test]
    fn a_subset_plan_carries_only_the_marks_on_the_pages_it_takes() {
        let edits = opened();
        let pages = edits.state(7).expect("state").pages;
        edits
            .annotate(7, a_mark(pages[0].id), stamped())
            .expect("first");
        edits
            .annotate(7, a_mark(pages[2].id), stamped())
            .expect("third");

        let plan = edits.plan_subset(7, &[0]).expect("subset");
        assert_eq!(plan.pages.len(), 1);
        assert_eq!(
            plan.marks.len(),
            1,
            "a mark on a page nobody extracted came along"
        );
        assert_eq!(plan.marks[0].at, 0);
    }

    #[test]
    fn a_reply_carries_the_comment_it_answers_all_the_way_to_the_plan() {
        // **The layer between the two that already have tests.** The model
        // refuses a parent on the wrong kind and the writer turns one into
        // `/IRT`; what neither of them can see is this crossing, where the wire
        // form `(u32, u16)` becomes an `ObjectId` and comes back out again. A
        // `None` dropped in here writes a comment that answers nobody, and the
        // file it produces is perfectly valid --- which is why nothing
        // downstream would complain.
        let edits = opened();
        let pages = edits.state(7).expect("state").pages;

        let mut reply = of_kind(MarkKind::Note, pages[0].id);
        reply.reply_to = Some((12, 0));
        let added = edits.annotate(7, reply, stamped()).expect("the reply");
        assert!(added.marks[0].is_reply);

        // The control, and it shares the page so that "every mark carries a
        // parent" cannot pass this test either.
        let added = edits
            .annotate(7, of_kind(MarkKind::Note, pages[0].id), stamped())
            .expect("an ordinary comment");
        assert!(!added.marks[1].is_reply);

        let plan = edits.plan(7).expect("plan");
        assert_eq!(plan.marks.len(), 2);
        assert_eq!(
            plan.marks[0].reply_to,
            Some((12, 0)),
            "the comment being answered did not reach the writer"
        );
        assert_eq!(
            plan.marks[1].reply_to, None,
            "and a comment that answers nobody must not acquire a parent"
        );
    }

    #[test]
    fn a_marks_reply_names_the_page_by_identity_and_the_plan_by_position() {
        // The two vocabularies, on one mark. The frontend is handed the page's
        // *id*, because that is what it sends back; the writer is handed its
        // *position in the plan*, because that is what the writer resolves
        // against the list of page objects it builds --- and because a page tpdf
        // made has a position and no other number at all.
        //
        // **This test is what tells the two addressings apart**, and it is the
        // only one that could: the mark is on the page the reader moved to the
        // front, so its position is 0 and its baseline number is 2. Everywhere
        // else in this file the plan is the file, and the two are the same
        // number --- the property that holds by construction, which
        // `docs/TRAPS.md` records as the least conspicuous way an assertion
        // stops discriminating.
        let edits = opened();
        let pages = edits.state(7).expect("state").pages;
        edits
            .move_page(7, pages[2].id, None)
            .expect("put the third page first");
        let moved = edits.state(7).expect("state").pages;
        assert_eq!(sources(&moved)[0], 2);

        let state = edits
            .annotate(7, a_mark(moved[0].id), stamped())
            .expect("mark the page that moved");
        assert_eq!(state.marks[0].page, moved[0].id);

        let plan = edits.plan(7).expect("plan");
        assert_eq!(
            plan.marks[0].at, 0,
            "the writer is given the page's position in the plan, and the page \
             the reader marked is now the first one"
        );
    }

    #[test]
    fn quads_that_are_not_a_multiple_of_four_are_refused_before_the_model() {
        let edits = opened();
        let id = edits.state(7).expect("state").pages[0].id;
        let mut ragged = a_mark(id);
        ragged.quads.pop();
        let why = edits
            .annotate(7, ragged, stamped())
            .expect_err("three numbers is not a rectangle");
        assert!(why.contains("four numbers"), "{why}");
        // And nothing was journalled: a refusal here must leave the document as
        // it was, which the model guarantees for its own refusals and this one
        // never reaches.
        assert!(!edits.state(7).expect("state").dirty);
    }

    #[test]
    fn a_note_reaches_the_reader_and_the_writer_as_the_same_words() {
        // The two readings of one note, which is the pair this layer exists to
        // keep in step: the frontend redraws from `MarkView` and the file is
        // written from `PlannedMark`, and they are built by different code from
        // the same model.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[1].id;
        let made = edits.annotate(7, a_mark(id), stamped()).expect("annotate");
        assert_eq!(made.marks[0].note.as_str(), "");

        let state = edits
            .renote(7, made.marks[0].id, "ask about this".into())
            .expect("note it");
        assert_eq!(state.marks[0].note.as_str(), "ask about this");
        assert_eq!(
            edits.plan(7).expect("plan").marks[0].note.as_str(),
            "ask about this"
        );
    }

    #[test]
    fn a_note_on_a_mark_that_is_gone_is_refused_by_name() {
        let edits = opened();
        let id = edits.state(7).expect("state").pages[0].id;
        let made = edits.annotate(7, a_mark(id), stamped()).expect("annotate");
        let mark = made.marks[0].id;

        let why = edits
            .renote(7, mark + 1000, "hello".into())
            .expect_err("no such mark");
        assert!(why.contains("no such mark"), "{why}");

        edits.unannotate(7, mark, 0).expect("remove it");
        let why = edits
            .renote(7, mark, "hello".into())
            .expect_err("already removed");
        assert!(why.contains("already been removed"), "{why}");
    }

    #[test]
    fn a_note_makes_the_document_dirty() {
        // A note is a change to the file, not a view setting: a reader who types
        // one and closes the window has to be asked. `dirty` is read off the
        // journal, which is the whole reason `renote` is a command.
        let edits = opened();
        let id = edits.state(7).expect("state").pages[0].id;
        let made = edits.annotate(7, a_mark(id), stamped()).expect("annotate");
        edits.undo(7).expect("undo the highlight");
        assert!(!edits.state(7).expect("state").dirty);

        edits.redo(7).expect("redo it");
        let state = edits
            .renote(7, made.marks[0].id, "typed".into())
            .expect("note it");
        assert!(state.dirty);
        let back = edits.undo(7).expect("undo the note");
        assert_eq!(back.marks[0].note.as_str(), "", "undo left the note behind");
        assert!(back.dirty, "the highlight is still an edit");
    }

    /// Every `Refusal` variant maps to an action, and the two groups are real.
    ///
    /// **The count is asserted against the match's own arms**, because the
    /// mapping is exhaustive by the compiler and a *wrong* arm is not: moving a
    /// variant from one group to the other compiles and is what this catches.
    /// One case per variant, so a variant added without a decision fails to
    /// compile in the `From` and fails here for want of a case.
    #[test]
    fn every_refusal_carries_an_action_and_the_two_groups_are_told_apart() {
        let page = PageId::from_raw(1);
        let cases: Vec<(Refusal, crate::failure::Action)> = vec![
            (Refusal::NoSuchPage(page), crate::failure::Action::Report),
            (Refusal::PageDeleted(page), crate::failure::Action::Report),
            (
                Refusal::AnchorIsTarget(page),
                crate::failure::Action::Report,
            ),
            (
                Refusal::NoSuchMark(MarkId::from_raw(1)),
                crate::failure::Action::Report,
            ),
            (
                Refusal::MarkRemoved(MarkId::from_raw(1)),
                crate::failure::Action::Report,
            ),
            (
                Refusal::NoSuchRedaction(RedactionId::from_raw(1)),
                crate::failure::Action::Report,
            ),
            (
                Refusal::RedactionRemoved(RedactionId::from_raw(1)),
                crate::failure::Action::Report,
            ),
            (
                Refusal::ShapeMismatch(MarkKind::Ink),
                crate::failure::Action::Report,
            ),
            (
                Refusal::StampMismatch(MarkKind::Ink),
                crate::failure::Action::Report,
            ),
            (
                Refusal::ReplyMismatch(MarkKind::Ink),
                crate::failure::Action::Report,
            ),
            (Refusal::LastPage(page), crate::failure::Action::Amend),
            (
                Refusal::DegenerateCrop(Rect {
                    llx: 0.0,
                    lly: 0.0,
                    urx: 0.0,
                    ury: 0.0,
                }),
                crate::failure::Action::Amend,
            ),
            (
                Refusal::DegeneratePage(Size {
                    width: 0.0,
                    height: 0.0,
                }),
                crate::failure::Action::Amend,
            ),
            (Refusal::CropOnMadePage(page), crate::failure::Action::Amend),
            (
                Refusal::RedactionOnMadePage(page),
                crate::failure::Action::Amend,
            ),
            (Refusal::EmptyMark, crate::failure::Action::Amend),
            (Refusal::EmptyRedaction, crate::failure::Action::Amend),
            (
                Refusal::ReplyAnswersIt(ObjectId::new(7, 0)),
                crate::failure::Action::Amend,
            ),
        ];

        for (why, want) in &cases {
            let failure = crate::failure::Failure::from(*why);
            assert_eq!(failure.action, *want, "{why:?}");
            assert!(
                !failure.message.is_empty(),
                "{why:?} carries the sentence as well as the action"
            );
            assert!(
                !failure.reopen(),
                "{why:?} refuses before anything is taken apart"
            );
        }

        // Both groups are non-empty, so a mapping that collapsed to one answer
        // would fail here rather than passing every case above.
        assert!(cases
            .iter()
            .any(|(_, a)| *a == crate::failure::Action::Report));
        assert!(cases
            .iter()
            .any(|(_, a)| *a == crate::failure::Action::Amend));
    }
}
