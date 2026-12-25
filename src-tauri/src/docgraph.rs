//! The document's object graph: everything PDFium cannot answer, read at most once.
//!
//! ## Why this is a module rather than fields on the handle
//!
//! `progressive.rs` exists to own `FPDF_DOCUMENT`, `FPDF_PAGE` and `FPDF_BITMAP`
//! so that rendering can be cancelled, and its header says so in as many words:
//! *"the RAII types below are that ownership, and nothing more."* The caches
//! here, the document's bytes and its password once lived on `RawDocument`,
//! which made the renderer's handle type import `annots`, `docinfo`,
//! `encoding`, `links` and `pagetree` and depend on the writer through
//! `save::append_update`.
//!
//! Each cache is documented, measured and lazy for a stated reason; what was
//! wrong was where they lived. They are here, in a type of their own, and
//! [`crate::document::OpenDocument`] holds this beside the PDFium handle as a
//! sibling rather than inside it, so `progressive.rs` names nothing from this
//! module.
//!
//! ## The coupling that is real, and is now visible
//!
//! Four of these need the page count, and the page count is PDFium's. They take
//! it as an argument rather than reaching for it, which is the honest shape: a
//! caller that has a handle passes what the handle knows. Hiding it behind a
//! back-reference would put the arrow back the way it was.
//!
//! ## What every one of them has in common
//!
//! A failure is kept as a failure. *This document has no comments* and *this
//! document could not be read* are different things to tell a reader and only
//! one of them is reassuring, so the `Result` is cached rather than collapsed to
//! an empty list --- a document that could not be parsed does not become
//! parseable on a second attempt, and re-parsing to rediscover that is the same
//! work for the same answer.

use std::cell::OnceCell;
use std::path::PathBuf;

use lopdf::Document;

use crate::annots::{self, Comments};
use crate::docinfo::{self, Properties};
use crate::encoding::{self, PageMapping};
use crate::links::{self, Links};
use crate::pagetree;
use crate::redact;

/// Where a document's bytes came from, so its object graph can be read as well
/// as rendered.
///
/// PDFium answers questions about *drawing*; some questions are only answerable
/// from the file's own structure --- whether a font states what its glyphs mean
/// is the one that forced this (`crate::encoding`). PDFium exposes no API for it,
/// so the bytes have to be reachable a second time.
///
/// Source bytes can be retained for a preview, mapped by a worker, or read from a
/// path by the fallback backend. A worker is handed a
/// mapping and never learns a path, which is the property `docs/THREAT-MODEL.md`
/// §3 rests on, and the in-process backend has only a path.
pub enum Source {
    /// The mapping the worker was handed. Already in memory; no re-read.
    Bytes(&'static [u8]),
    /// A worker-owned rendered revision; never written to the filesystem.
    Owned(std::sync::Arc<[u8]>),
    /// A path the in-process backend opened. Read on demand, once.
    Path(PathBuf),
}

/// Every question about a document that is answered by parsing it rather than
/// by rendering it.
#[derive(Default)]
pub struct DocumentGraph {
    /// Where to find the bytes again. `None` before one is set, which no
    /// constructed graph is --- it exists so this can derive `Default` for a
    /// document that was opened from neither.
    source: Option<Source>,
    /// The password this document was opened with, if it needed one.
    ///
    /// **Held because `lopdf` needs it too, and it is the same key to the same
    /// bytes.** Every question below is a second parse of `source`, and a parse
    /// without the password reads *no objects at all*: `lopdf` returns a
    /// `Document` that loads cleanly and reports zero pages. So a locked
    /// document would open, render and search while its comments, links and
    /// properties came back empty, and the save path would refuse it.
    ///
    /// What this costs is one more copy of the password in a process that
    /// already has it: `Workers::open` holds one for the document's lifetime so
    /// a pool growing under contention can unlock its new workers, which
    /// `docs/THREAT-MODEL.md` §T6.9 states. This is the worker's own copy, in
    /// the process that is sandboxed.
    password: Option<String>,
    /// Per-page character-mapping verdicts, computed at most once.
    ///
    /// Lazy, and **not for the reason first written for it**. The original
    /// comment said this costs a full `lopdf` parse and that on a 337 MB
    /// document that is the dominant cost of opening one --- a guess, and wrong.
    /// Measured in release: 0.1 ms small, 5.8 ms on the 775-page document,
    /// 11.9 ms on the 337 MB scan, because `lopdf` reads the xref and object
    /// headers rather than every stream and the cost tracks object count, not
    /// bytes.
    ///
    /// It is still lazy, because warm startup is ~276 ms against a 300 ms target
    /// (`docs/PLAN.md` §4) and 6--12 ms is a quarter of the whole margin. Off the
    /// critical path that is free; on it, it is expensive.
    mapping: OnceCell<Vec<PageMapping>>,
    /// Every comment in the document, read at most once.
    ///
    /// Lazy for the same reason [`DocumentGraph::mapping`] is, and cached for the
    /// same one: it costs a second `lopdf` parse of the whole file, nothing on
    /// the startup path asks for it, and a reader who opens the comments panel
    /// twice should pay for it once.
    comments: OnceCell<Result<Comments, String>>,
    /// Every link in the document, read at most once.
    ///
    /// Lazy and cached for the same reasons as [`DocumentGraph::comments`], with
    /// one difference in when it is asked for: the viewer wants links as soon as
    /// a page is on screen rather than when a panel opens, so this is warmed
    /// just after first paint instead of on demand.
    links: OnceCell<Result<Links, String>>,
    /// What the document says about itself, read at most once.
    ///
    /// Lazy and cached like [`DocumentGraph::comments`], and the laziest of the
    /// three: nothing asks for this until a reader opens the properties dialog,
    /// which most never will.
    properties: OnceCell<Result<Properties, String>>,
    /// The box each page is displayed from, per the page tree, read at most once.
    ///
    /// **Only consulted for a page PDFium has no `/MediaBox` for**, which is the
    /// tell that the page inherits one --- `FPDFPage_GetMediaBox` does not walk
    /// `/Parent`. So this is another whole-file `lopdf` parse, and on the
    /// overwhelming majority of documents it never happens at all: a page that
    /// states its own box never asks.
    ///
    /// Lazy and cached like [`DocumentGraph::comments`], and for one more reason
    /// than the others: it is read on the path that loads a page, which is a path
    /// a reader waits on. A document that needs it pays once.
    sheets: OnceCell<Result<Vec<[f32; 4]>, String>>,
    /// Every page's quarter-turns out of the page tree, read at most once.
    ///
    /// Lazy like the rest, and asked for by exactly one caller: the outline
    /// walk, for a bookmark whose destination names coordinates. See
    /// [`crate::pagetree::rotations_from`], which is where the `FPDF_LoadPage`
    /// this replaces is described.
    rotations: OnceCell<Result<Vec<u8>, String>>,
    /// The document's object graph, parsed at most once for all six readers.
    ///
    /// **This was five parses of the same bytes.** Every one of the caches above
    /// called its own `Document::load_mem_with_options`, so a reader who opened
    /// the comments panel on a document whose links had been warmed and whose
    /// mapping the accessibility layer had asked for paid the parse three times
    /// --- 5.8 ms each on the 775-page document and 11.9 ms on the 337 MB scan,
    /// which is the *whole* cost of those features, since what each of them then
    /// does is a walk over objects already in memory.
    ///
    /// Lazy for the reason [`DocumentGraph::mapping`] is: nothing on the startup
    /// path asks a question that reaches it, and 6--12 ms is a quarter of the
    /// margin against the 300 ms target. Holding it costs the object graph's
    /// memory for the life of the open document --- headers and dictionaries
    /// rather than stream data, which is why the parse tracks object count and
    /// not file size.
    parsed: OnceCell<Result<Document, String>>,
    /// How many times the parse above has actually run.
    ///
    /// **An accounting observable**, and it exists because the saving has no
    /// other symptom: five parses and one produce identical answers and differ
    /// by tens of milliseconds nobody is timing. Read by this module's own tests,
    /// which is what stops the caches quietly going back to parsing per reader.
    parses: std::cell::Cell<usize>,
}

impl DocumentGraph {
    /// A graph over bytes that can be reached again, and the key to read them.
    #[must_use]
    pub fn new(source: Source, password: Option<String>) -> Self {
        Self {
            source: Some(source),
            password,
            ..Default::default()
        }
    }

    /// A second PDFium document over the same bytes and password, sharing no
    /// page with the first: what `pagecopy` and `graphic` change and then
    /// drop, so a page the viewer holds cached is never touched (`docs/TRAPS.md`,
    /// *Two handles to one cached page are aliases*).
    pub(crate) fn reopen(
        &self,
        bindings: crate::progressive::Bindings,
    ) -> Result<crate::progressive::RawDocument, String> {
        use crate::progressive::RawDocument;
        let password = self.password.as_deref();
        match &self.source {
            Some(Source::Bytes(bytes)) => RawDocument::open_bytes(bindings, bytes, password),
            Some(Source::Owned(bytes)) => {
                RawDocument::open_owned(bindings, bytes.clone(), password)
            }
            Some(Source::Path(path)) => RawDocument::open(bindings, path, password),
            None => return Err(said!("the document has no bytes to open again")),
        }
        .map_err(|refusal| refusal.reason)
    }

    /// The password this document was opened with, for a parser that needs it.
    ///
    /// Every caller is a `lopdf` parse of the same bytes PDFium already holds
    /// open, in the same process. See the field.
    #[must_use]
    pub fn password(&self) -> Option<&str> {
        self.password.as_deref()
    }

    /// The object graph, parsed on the first question that needs it.
    ///
    /// # Errors
    ///
    /// The bytes not being readable, or `lopdf` refusing them. The error is
    /// cloned out rather than borrowed, so every caller can hand it on.
    pub(crate) fn parsed(&self) -> Result<&Document, String> {
        self.parsed
            .get_or_init(|| {
                let bytes = self
                    .bytes()
                    .ok_or_else(|| said!("the document's bytes could not be read"))?;
                self.parses.set(self.parses.get() + 1);
                encoding::load(&bytes, self.password())
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// How many times this document's object graph has been parsed.
    ///
    /// At most one for the life of a graph, whatever is asked of it --- see
    /// [`DocumentGraph::parsed`], where the reason that is worth counting is.
    #[must_use]
    pub fn parses(&self) -> usize {
        self.parses.get()
    }

    /// The document's bytes, however it was opened.
    ///
    /// A worker holds the mapping and can borrow it; a probe opened a path and
    /// has to read it back, because PDFium keeps no copy anything here can
    /// reach. `None` is a file that has gone or become unreadable since it was
    /// opened --- which is a real state, not a defect: see `docs/PLAN.md` §5 on
    /// external modification.
    fn bytes(&self) -> Option<std::borrow::Cow<'_, [u8]>> {
        match self.source.as_ref()? {
            Source::Bytes(bytes) => Some(std::borrow::Cow::Borrowed(*bytes)),
            Source::Owned(bytes) => Some(std::borrow::Cow::Borrowed(bytes)),
            Source::Path(path) => std::fs::read(path).ok().map(std::borrow::Cow::Owned),
        }
    }

    /// Per-page verdicts on whether the text means anything, computed once.
    ///
    /// Always exactly `pages` long, so index `n` is page `n`.
    ///
    /// **Every failure is "unknown", never "clean".** Bytes that cannot be read,
    /// a document `lopdf` refuses, a page it cannot account for --- all produce a
    /// `PageMapping` with `truncated` set and `certain()` false. That is the rule
    /// `docs/PLAN.md` §6 states for a redaction verification, and it applies here
    /// for the same reason: this exists so a reader is not told "no matches" on a
    /// page nobody could search, and a scan that failed silently reporting clean
    /// would reinstate exactly that.
    pub fn mapping(&self, pages: usize) -> &[PageMapping] {
        self.mapping.get_or_init(|| {
            let unknown = || {
                vec![
                    PageMapping {
                        truncated: true,
                        ..PageMapping::default()
                    };
                    pages
                ]
            };
            let Ok(document) = self.parsed() else {
                return unknown();
            };
            encoding::scan_from(document, pages).unwrap_or_else(|_| unknown())
        })
    }

    /// Every comment in the document, read at most once.
    ///
    /// # Errors
    ///
    /// The bytes not being readable, or `lopdf` refusing them. See
    /// `crate::annots`.
    pub fn comments(&self, pages: usize) -> Result<Comments, String> {
        self.comments
            .get_or_init(|| annots::scan_from(self.parsed()?, pages))
            .clone()
    }

    /// Every link in the document, read at most once.
    ///
    /// # Errors
    ///
    /// As [`DocumentGraph::comments`]. A document whose links could not be read
    /// is a document whose cross-references silently do nothing, and the reader
    /// is better told than left clicking.
    pub fn links(&self, pages: usize) -> Result<Links, String> {
        self.links
            .get_or_init(|| links::scan_from(self.parsed()?, pages))
            .clone()
    }

    /// What the document says about itself, read at most once.
    ///
    /// # Errors
    ///
    /// The bytes not being readable, or `lopdf` refusing to parse them.
    pub fn properties(&self, pages: u32) -> Result<Properties, String> {
        self.properties
            .get_or_init(|| {
                // The bytes as well as the graph --- see `docinfo::scan_from`,
                // which reads the file's size, its revisions and each
                // signature's appendix out of the stream rather than out of the
                // objects. For a worker that is the mapping it already holds;
                // for a probe that opened a path it is a second read of the
                // file, paid only by a caller that opens the properties dialog.
                let bytes = self
                    .bytes()
                    .ok_or_else(|| said!("the document's bytes could not be read"))?;
                docinfo::scan_from(self.parsed()?, &bytes, pages, self.password())
            })
            .clone()
    }

    /// The update section for a save that only adds marks.
    ///
    /// Deliberately **not** cached, where the four above are. Those are
    /// read-only facts about the document: asked for repeatedly, identical every
    /// time. This is a function of the *plan*, which differs on every save, so a
    /// cache keyed on the document would answer a second save with the first
    /// save's bytes --- and silently, because those bytes are a perfectly valid
    /// update section for a document that no longer matches them.
    ///
    /// # Errors
    ///
    /// The document's bytes are unreadable, or [`crate::save::append_update`]
    /// refuses --- see there for the reasons, all of which are about the document
    /// or the plan rather than about this process.
    pub fn append(&self, plan: &crate::edits::Plan) -> Result<crate::save::Update, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        // `into_owned` is the one copy this path makes, and it is the same copy
        // the coordinator used to make with `std::fs::read`. The document
        // arrives as a read-only mapping and `lopdf` needs an owned buffer, so
        // the copy is `IncrementalDocument::create_from`'s requirement rather
        // than a choice made here --- see the note beside it, including what
        // `worker-probe` measured when this was moved from the coordinator to
        // the worker and nothing changed.
        crate::save::append_update(bytes.into_owned(), plan, self.password())
            .map_err(|why| why.message)
    }

    /// Builds the revision a signature goes into, over these bytes.
    ///
    /// Uncached, like [`DocumentGraph::append`]: each signing is its own
    /// revision, made at its own time.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable, or [`crate::sign_prepare::prepare`] refuses.
    pub fn prepare_signature(
        &self,
        at: u64,
        visible: Option<&crate::sign_prepare::Visible>,
        notes: &crate::sign_prepare::Notes,
    ) -> Result<crate::sign_prepare::Unsigned, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        crate::sign_prepare::prepare_noted(bytes.into_owned(), at, self.password(), visible, notes)
    }

    /// The revision a document timestamp goes into, over these bytes --- a
    /// signed copy with its validation data, not yet written: PAdES B-LTA's
    /// archive timestamp. Uncached, for [`DocumentGraph::prepare_signature`]'s
    /// reason.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable, or
    /// [`crate::sign_prepare::prepare_document_timestamp`] refuses.
    pub fn prepare_document_timestamp(&self) -> Result<crate::sign_prepare::Unsigned, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        crate::sign_prepare::prepare_document_timestamp(bytes.into_owned(), self.password())
    }

    /// These bytes --- a signed copy --- with a `/DSS` revision of `gathered`
    /// appended, and what `docinfo::scan` reads in the result. Uncached: a
    /// question about bytes that are about to change.
    ///
    /// # Errors
    ///
    /// What `sign_dss::extend` refuses.
    pub fn append_validation(
        &self,
        gathered: &crate::sign_dss::Gathered,
        pages: u32,
    ) -> Result<crate::sign_dss::Extended, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        crate::sign_dss::extend(&bytes, gathered, pages)
    }

    /// What these bytes --- a document somebody has signed --- hold: their
    /// signatures and the signatures' values. Uncached, and parsed strictly
    /// by `sign_dss::survey` itself rather than read from the graph's own
    /// parse: the question is whether a revision can be appended to exactly
    /// these bytes.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable. What `sign_dss::survey` refuses about the
    /// document is in its answer.
    pub fn survey_signatures(&self, pages: u32) -> Result<crate::sign_dss::Survey, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        Ok(crate::sign_dss::survey(&bytes, pages))
    }

    /// Applies a plan to these bytes and serialises the whole document.
    ///
    /// The counterpart of [`DocumentGraph::append`] for every plan an append
    /// cannot express --- a deleted page, a move, a turn, a crop --- and uncached
    /// for the same reason: two saves of one document are two different answers,
    /// and the second one is not the first.
    ///
    /// **The bytes are not returned to the coordinator.** The caller writes them
    /// down the descriptor the worker was started with; see
    /// `worker_proto::Request::Rewrite`. What this function knows is the
    /// document and the plan, which is the whole of the split it exists for.
    ///
    /// **A [`crate::save::Refusal`] rather than a `String`**, alone among the
    /// methods here, and it is the one refusal a reader can act on that the
    /// others do not make: *this file is not the file your edits were made
    /// against*, which is the difference between offering Reload and not. Every
    /// other caller of this type reports a failure and stops.
    ///
    /// # Errors
    ///
    /// The document's bytes are unreadable, or [`crate::save::rewrite_update`]
    /// refuses --- see there for the reasons, all of which are about the document
    /// or the plan rather than about this process.
    pub fn rewrite(
        &self,
        plan: &crate::edits::Plan,
        job: crate::save::Job,
        inputs: Option<crate::save::Inputs<'_>>,
    ) -> Result<Vec<u8>, crate::save::Refusal> {
        let bytes = self.bytes().ok_or_else(|| {
            crate::save::Refusal::from(said!("the document's bytes could not be read"))
        })?;
        crate::save::rewrite_update_with(&bytes, plan, job, self.password(), inputs)
    }

    /// The working copy an image-only redaction renders:
    /// [`crate::save::rewrite_for_raster`] over these bytes.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable, or anything that function refuses.
    pub(crate) fn rewrite_for_raster(
        &self,
        plan: &crate::edits::Plan,
        marked: Vec<u32>,
    ) -> Result<Vec<u8>, crate::save::Refusal> {
        let bytes = self.bytes().ok_or_else(|| {
            crate::save::Refusal::from(said!("the document's bytes could not be read"))
        })?;
        crate::save::rewrite_for_raster(&bytes, plan, marked, self.password())
    }

    /// Merges these bytes, under `plan`, with the documents in `inputs`.
    ///
    /// [`DocumentGraph::rewrite`]'s widest counterpart: the incoming documents
    /// are files tpdf never opened, and `incoming` names where each of them
    /// begins in the mapping handed over, and what to call it. See `crate::worker_proto::Request::Merge`.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable, or anything `crate::save::merge_update`
    /// refuses.
    pub fn merge(
        &self,
        plan: &crate::edits::Plan,
        inputs: crate::save::Inputs<'_>,
    ) -> Result<(Vec<u8>, u32), crate::save::Refusal> {
        let bytes = self.bytes().ok_or_else(|| {
            crate::save::Refusal::from(said!("the document's bytes could not be read"))
        })?;
        crate::save::merge_update(&bytes, plan, inputs, self.password())
    }

    /// The bytes of the embedded file at `index`, decoded, from the one parse
    /// (`crate::attachments::content`), so an encrypted document's files come
    /// out with its own password.
    ///
    /// # Errors
    ///
    /// The document does not parse, or `attachments::content` refuses.
    pub fn attachment(&self, index: usize) -> Result<Vec<u8>, String> {
        crate::attachments::content(self.parsed()?, index)
    }

    /// Builds a print job for the page range `job` names.
    ///
    /// [`DocumentGraph::rewrite`]'s counterpart for the print route that carries
    /// no plan. **It takes no password**, unlike every other reader here, and
    /// that is `crate::print::build_update`'s refusal rather than an omission:
    /// its writer emits every object in the clear, so an encrypted document is
    /// refused whether or not the key is held.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable, or anything `crate::print::build_update`
    /// refuses.
    pub fn print_range(&self, job: &crate::print::Job) -> Result<Vec<u8>, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        crate::print::build_update(&bytes, job)
    }

    /// How many pages `lopdf` finds in these bytes.
    ///
    /// Uncached, like [`DocumentGraph::append`] and for a related reason: those
    /// above are facts about a document that does not change, and this is a
    /// question about a file that has *just* been written. A cached answer here
    /// would be the previous revision's, which is a perfectly plausible number
    /// and the wrong one.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable, or `lopdf` refuses them --- which is what a
    /// mis-chained cross-reference produces and is the answer this is here for.
    pub fn reread_pages(&self) -> Result<usize, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        crate::save::reread_pages(&bytes, self.password())
    }

    /// What a redaction verification finds in these bytes.
    ///
    /// Uncached, like [`DocumentGraph::reread_pages`] and for the same reason:
    /// this is a question about a file that has *just* been written, and a
    /// cached answer would be about the revision before it.
    ///
    /// **The password is the graph's own**, which is the whole reason this is a
    /// method here rather than a free function the worker calls. A redacted copy
    /// of an encrypted document is re-encrypted, so a scan arriving without the
    /// key parses no objects at all and finds nothing --- and finding nothing is
    /// what a clean file looks like. `crate::verify::scan` refuses to certify
    /// that, so the failure is safe; handing it the key is what lets it answer
    /// the question instead of declining it.
    ///
    /// # Errors
    ///
    /// The bytes are unreadable. A file that cannot be *parsed* is not an error
    /// --- it is a blind spot, and `crate::verify::Report` is the type that says
    /// so.
    pub fn verify(&self, needles: &[String]) -> Result<crate::verify::Report, String> {
        let bytes = self
            .bytes()
            .ok_or_else(|| said!("the document's bytes could not be read"))?;
        Ok(crate::verify::scan(&bytes, needles, self.password()))
    }

    /// Discover edit candidates using the shared, bounded document parse.
    ///
    /// # Errors
    /// Invalid or unsupported page content.
    pub fn text_runs(&self, page: u32) -> Result<crate::textedit::PageRuns, String> {
        crate::textedit::scan(self.parsed()?, page)
    }

    /// Reads widgets from the shared, bounded object graph.
    pub fn form(&self) -> Result<crate::forms::Form, String> {
        crate::forms::scan(self.parsed()?)
    }

    /// Whether the page tree has been parsed for this document yet.
    ///
    /// **An accounting observable.** `RawDocument::original_box` is meant to
    /// reach `lopdf` only for a document PDFium cannot give a `/MediaBox` for,
    /// and "it never happened" is invisible from outside --- every number a
    /// caller can see is identical either way, because the two agree wherever
    /// both answer. So the property that would silently be lost is the one this
    /// exists to let a check assert. `geometry-probe` reads it in both
    /// directions.
    #[must_use]
    pub fn consulted_page_tree(&self) -> bool {
        self.sheets.get().is_some()
    }

    /// One page's quarter-turns out of the page tree, parsing at most once.
    ///
    /// `None` when the page tree cannot answer --- it will not parse, or it
    /// disagrees with the renderer about the page count. The caller falls back
    /// to asking PDFium, which is what it did for every page before this.
    #[must_use]
    pub fn rotation(&self, index: u32, pages: usize) -> Option<u8> {
        self.rotations
            .get_or_init(|| pagetree::rotations_from(self.parsed()?, pages))
            .as_ref()
            .ok()
            .and_then(|turns| turns.get(index as usize).copied())
    }

    /// How many times the document draws each XObject one page draws.
    ///
    /// What a redaction plan needs and PDFium cannot answer: whether the
    /// picture under the reader's region is this page's alone or a letterhead
    /// on all of them. `images` and `forms` are how many of each PDFium
    /// enumerated on the page, and the answer is positional against those.
    ///
    /// Parsed at most once for the life of the document, like every other
    /// question here --- and a graph that will not parse, or a page index the
    /// page tree cannot place, answers `unknown` throughout rather than
    /// guessing. `redact::SharedDraws` says why that is the safe direction.
    #[must_use]
    pub fn shared_draws(
        &self,
        index: u32,
        images: usize,
        form_pictures: &[usize],
    ) -> redact::SharedDraws {
        // One entry per form the page draws: how many pictures PDFium found in it.
        let forms = form_pictures.len();
        let Ok(document) = self.parsed() else {
            return redact::SharedDraws::unknown(images, forms);
        };
        let Some(page) = pagetree::ordered_pages(document)
            .get(index as usize)
            .copied()
        else {
            return redact::SharedDraws::unknown(images, forms);
        };
        redact::shared_draws(document, page, images, forms).with_form_images(
            document,
            page,
            form_pictures,
        )
    }

    /// Whether each path one page paints also sets the clip, or `None` when
    /// its paths cannot be addressed by position.
    ///
    /// `redact::path_clips` over the parsed graph, with [`Self::shared_draws`]'s
    /// rule for a graph that will not parse or a page it cannot place: the
    /// answer that leaves everything where it is.
    #[must_use]
    pub fn path_clips(&self, index: u32, paths: usize) -> Option<Vec<bool>> {
        let document = self.parsed().ok()?;
        let page = pagetree::ordered_pages(document)
            .get(index as usize)
            .copied()?;
        redact::path_clips(document, page, paths)
    }

    /// What `lopdf` can say about each show operator one page draws text
    /// with, or `None` when they cannot be addressed by position.
    ///
    /// `redact::show_facts` over the parsed graph, with [`Self::path_clips`]'s
    /// rule for a graph that will not parse: the answer that cuts nothing, so
    /// every show a region touches goes whole.
    #[must_use]
    pub fn show_facts(&self, index: u32, shows: usize) -> Option<Vec<redact::ShowFacts>> {
        let document = self.parsed().ok()?;
        let page = pagetree::ordered_pages(document)
            .get(index as usize)
            .copied()?;
        redact::show_facts(document, page, shows)
    }

    /// What a smaller copy of this document would come to.
    ///
    /// `compress::estimate` over the parsed graph. Not cached: the answer
    /// depends on the settings, and a reader moving a slider asks again.
    ///
    /// # Errors
    ///
    /// The graph will not parse, or the copy will not serialise.
    pub fn shrink(
        &self,
        compress: crate::compress::Compress,
    ) -> Result<crate::compress::Estimated, String> {
        crate::compress::estimate(self.parsed()?, compress)
    }

    /// What each path one page paints is, for cutting at a region's edge, or
    /// `None` when its paths cannot be addressed by position.
    ///
    /// `redact::path_drawings` over the parsed graph, with
    /// [`Self::path_clips`]'s rule for a graph that will not parse.
    #[must_use]
    pub fn path_drawings(
        &self,
        index: u32,
        paths: usize,
    ) -> Option<Vec<Option<crate::pathcut::Drawing>>> {
        let document = self.parsed().ok()?;
        let page = pagetree::ordered_pages(document)
            .get(index as usize)
            .copied()?;
        redact::path_drawings(document, page, paths)
    }

    /// What each form one page draws paints, in the page's form order.
    ///
    /// `redact::form_paths` over the parsed graph, with
    /// [`Self::path_clips`]'s rule for a graph that will not parse: every
    /// form unknown, so its drawings stay where they are.
    #[must_use]
    pub fn form_paths(&self, index: u32, counts: &[usize]) -> Vec<Option<Vec<redact::FormPath>>> {
        let page = self.parsed().ok().and_then(|document| {
            pagetree::ordered_pages(document)
                .get(index as usize)
                .copied()
                .map(|page| (document, page))
        });
        match page {
            Some((document, page)) => redact::form_paths(document, page, counts),
            None => vec![None; counts.len()],
        }
    }

    /// One page's box out of the page tree, parsing the document at most once.
    ///
    /// See [`DocumentGraph::sheets`] for why this is lazy and why most documents
    /// never reach it.
    #[must_use]
    pub fn sheet(&self, index: u32, pages: usize) -> Option<[f32; 4]> {
        self.sheets
            .get_or_init(|| pagetree::displayed_boxes_from(self.parsed()?, pages))
            .as_ref()
            .ok()
            .and_then(|boxes| boxes.get(index as usize).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::{DocumentGraph, Source};
    use lopdf::{dictionary, Document, Object, ObjectId};

    /// A two-page document, serialised, so the graph parses what it is given.
    ///
    /// Through the bytes rather than against a `Document` in hand, for the
    /// reason `links.rs`'s own fixture builder gives: the load options are where
    /// a bound lives, and a test that skips them exercises a path the
    /// application does not take.
    fn two_pages() -> &'static [u8] {
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let kids: Vec<ObjectId> = (0..2)
            .map(|_| {
                doc.add_object(dictionary! {
                    "Type" => "Page",
                    "Parent" => pages_id,
                    "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                })
            })
            .collect();
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids.iter().map(|id| (*id).into()).collect::<Vec<Object>>(),
                "Count" => 2,
            }),
        );
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("the fixture must save");
        // Leaked so the graph can hold a `'static` slice, which is what a worker
        // hands it: the mapping outlives every document opened over it.
        Box::leak(bytes.into_boxed_slice())
    }

    /// Five questions, one parse.
    ///
    /// Each of these used to call `Document::load_mem_with_options` for itself,
    /// so a reader whose links had been warmed, whose accessibility layer had
    /// asked for the mapping and who then opened the comments panel paid the
    /// parse three times --- 5.8 ms each on the 775-page document. There is no
    /// other symptom: every answer is identical either way.
    #[test]
    fn one_parse_answers_every_question() {
        let graph = DocumentGraph::new(Source::Bytes(two_pages()), None);
        assert_eq!(graph.parses(), 0, "nothing is parsed until something asks");

        assert_eq!(graph.mapping(2).len(), 2);
        assert_eq!(graph.parses(), 1, "the first question pays for the parse");

        graph.comments(2).expect("the fixture parses");
        graph.links(2).expect("the fixture parses");
        graph.properties(2).expect("the fixture parses");
        assert!(graph.sheet(0, 2).is_some(), "the pages state a box");
        assert_eq!(
            graph.parses(),
            1,
            "five readers of one document have to share one parse"
        );
    }

    /// Asking the same question twice does not parse twice either.
    ///
    /// The per-answer caches were already there and this is their control: a
    /// shared parse that was somehow re-entered per call would still answer
    /// correctly, and only a count can see it.
    #[test]
    fn asking_again_parses_nothing() {
        let graph = DocumentGraph::new(Source::Bytes(two_pages()), None);
        graph.comments(2).expect("parses");
        graph.comments(2).expect("parses");
        graph.mapping(2);
        graph.mapping(2);
        assert_eq!(graph.parses(), 1);
    }

    /// A graph over bytes that will not parse says so, once, to every reader.
    ///
    /// The direction that matters: a failed parse must not be retried per
    /// question --- five failures of an unreadable document is five times the
    /// work to learn the same thing --- and must not be reported as an empty
    /// document, which is the reassuring answer.
    #[test]
    fn bytes_that_do_not_parse_fail_once_for_everybody() {
        let graph = DocumentGraph::new(Source::Bytes(b"not a PDF at all"), None);
        assert!(graph.comments(1).is_err());
        assert!(graph.links(1).is_err());
        assert!(graph.properties(1).is_err());
        assert_eq!(graph.parses(), 1, "one failed parse, not three");
        assert!(
            graph.mapping(1).iter().all(|page| page.truncated),
            "and the mapping is unknown rather than clean"
        );
    }
}
