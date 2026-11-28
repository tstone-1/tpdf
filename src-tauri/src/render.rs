//! The render service: the owner of every open document and of the queue they
//! are served from.
//!
//! **Dequeue order is FIFO; execution overlaps.** There is one channel, so a job
//! comes off it after everything queued before it --- but on the shipping
//! backend that channel is served by `pool + 2` threads, each driving a
//! different worker *process*, so several tiles of the same page render at once.
//! The two halves of that sentence are load-bearing separately: the first is
//! what lets [`Workers::close`] stay correct by draining rather than by locking
//! the whole service, and the second is why replies arrive in **completion**
//! order and why anything reading them positionally is wrong.
//!
//! **The in-process backend is the one-thread special case**, and not by
//! preference. `pdfium-render`'s `thread_safe` feature does **not** serialize
//! Pdfium calls --- there is no mutex anywhere in the crate's native path, and
//! concurrent renders from two threads segfault on a complex page while merely
//! appearing to work on a simple one. So that backend is one thread whatever
//! pool size it is handed, and the only route to parallel rendering is the
//! process boundary. Measured by `examples/thread_probe.rs`; see AGENTS.md.
//!
//! ## Abandoning work
//!
//! A queue means tiles rendering for a viewport that has moved on, whatever is
//! serving it. Spike 0.8 measured what that costs: sustained
//! 60 fps over a screen that was 0--4% sharp, because every second of renderer
//! time went to tiles nobody could see any more. So a request carries a `rid`
//! and can be withdrawn --- [`RenderService::cancel`]. A withdrawn request that
//! has not started is dropped without rendering; one already in flight is
//! abandoned through PDFium's progressive API (`progressive.rs`), which returns
//! in 0.25--24 ms against a render that would otherwise have run 6.3 s.
//!
//! Only the client can know a tile is no longer wanted --- the window is its
//! state, not ours --- so cancellation is explicit rather than inferred from an
//! epoch. An epoch would have to either cancel still-wanted long renders on
//! every window change, which never finishes anything on a hard page, or leave
//! stale ones running, which is the behaviour being fixed.
//!
//! ## Where the document is actually parsed
//!
//! macOS, Windows and Linux default to contained workers. The in-process backend
//! is the comparison used by `examples/backend_probe.rs`. See [`Backend::default_here`].
//!
//! Almost nothing above this module changes with the switch. What does:
//!
//! - **The app process never binds PDFium** in worker mode, so it never maps
//!   the parsing code, let alone runs it on a document.
//! - **A reply can fail because the worker died**, which an in-process render
//!   could only do by taking the app with it. A death is not usually visible to
//!   the caller: the request is retried against a replacement holding the same
//!   bytes --- see [`Workers::with_worker`].
//! - **A withdrawal now has two halves.** The queue here decides what the caller
//!   sees; a `Withdraw` on the wire decides whether the worker keeps burning CPU
//!   on a tile nobody wants. Neither is redundant --- see [`RenderService::cancel`].
//!
//! ## The pool
//!
//! Each document has a pool of processes the service threads draw from, grown
//! under contention and given back when the scrolling stops --- which is where
//! the overlapping execution at the top of this note actually comes from, and
//! why security and performance wanted the same architecture.
//!
//! All of that lives in [`crate::workers`]. What stays here is the service, the
//! [`Engine`] trait both backends implement, the dispatch written once against
//! it, and the in-process control the pool is measured against --- so this file
//! is about *what a render request is*, and that one is about where it runs.

use crate::document::OpenDocument;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::annots::Comments;
use crate::docinfo::Properties;
use crate::encoding::PageMapping;
use crate::links::Links;
use crate::outline::{self, Outline};
use crate::progressive::{self, Bindings, CancelToken, Outcome, TileSpec};
use crate::queue::{Claim, SharedQueue};
use crate::redact;
use crate::search::{self, PageMatches};
use crate::startup::{mark, since_process_start_ms};
use crate::text::{self, PageText};
use crate::workers::{
    call_deadline, reap_idle, serve_pooled, service_threads, watch_calls, Workers,
};
// The modules the body reaches by path rather than by item: every feature a
// render request can carry. Named here so the list above is the whole of this
// file's coupling, not the half of it that happened to be imported by item.
use crate::{
    content, diag, edits, forms, invert, objects, print, raster_redact, save, textedit, textview,
    verify,
};

/// The pool's knobs, re-exported on the path they have always had.
///
/// `examples/pool_bench.rs` and `examples/backend_probe.rs` both call
/// `tpdf_lib::render::pool_size()`, and moving the pool into its own module is a
/// tidying of *this* file rather than a change to what a benchmark is allowed to
/// ask for. `AGENTS.md` records that a spike entry point still reachable from a
/// shell command in `BUILD.md` is not dead code; the same applies to the paths
/// those entry points import through.
pub use crate::workers::{idle_timeout, pool_size, DEFAULT_IDLE, DEFAULT_POOL};

/// Pixel format of a returned tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TileFormat {
    /// Uncompressed RGBA8. Larger on the wire, no decode cost.
    Raw,
    /// PNG. Smaller on the wire, pays encode and decode.
    Png,
}

/// A request for one tile of one page at one zoom level.
#[derive(Clone, Debug)]
pub struct TileRequest {
    /// Caller-assigned identity, unique for the life of the process, by which
    /// the request can later be withdrawn. Zero means "not withdrawable".
    pub rid: u64,
    pub doc: u32,
    pub page: u32,
    /// Device pixels per PDF point.
    pub scale: f32,
    /// Quarter-turns clockwise the view is rotated by, 0 to 3.
    ///
    /// A property of how the reader is looking at the document, not of the
    /// document --- rotating the view never touches the file. It composes on top
    /// of the page's own `/Rotate`.
    pub turns: u8,
    /// Whether to invert the page's lightness, for reading in the dark.
    ///
    /// Like `turns`, a property of the view rather than the document. It is part
    /// of the request rather than something the frontend does to the pixels
    /// because a CSS filter is applied by the compositor and cannot be read
    /// back: a check could then only assert that the style was set, which is the
    /// style agreeing with itself and no evidence about what is on screen.
    pub invert: bool,
    /// Tile origin in device pixels, relative to the scaled page's top-left.
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
    pub format: TileFormat,
    /// The page's crop box as the reader's edits have it, or `None` for the
    /// file's own.
    ///
    /// `[llx, lly, urx, ury]` in the page's own space, y upwards. Carried on
    /// every request rather than set once on the document, because a worker's
    /// pages are cached and shared: a crop is a property of *this* request, and
    /// a page holding the last one is the state `RawDocument::page` exists to
    /// make unreachable.
    pub crop: Option<[f32; 4]>,
    /// Whether to draw the page's annotations: comments, highlights, stamps
    /// and drawings. OCR excludes these and form widgets. Printing keeps
    /// widgets even when the reader omits comments (`print_layout::Settings::marks`).
    pub annotations: bool,
    /// Apply PDFium print visibility for print preview and spooling.
    pub printing: bool,
}

/// A rendered tile plus the timings that make spike 0.1 answerable.
#[derive(Clone, Debug)]
pub struct Tile {
    pub bytes: Vec<u8>,
    pub width: u16,
    pub height: u16,
    pub format: TileFormat,
    /// Time inside Pdfium.
    pub render_us: u64,
    /// Time spent encoding, zero for `Raw`.
    pub encode_us: u64,
}

/// What became of a tile request.
#[derive(Clone, Debug)]
pub enum TileOutcome {
    /// The tile was rendered.
    Rendered(Tile),
    /// The caller withdrew the request. Not an error, and deliberately not an
    /// empty tile either: there is nothing to draw, and a caller that treated
    /// this as a blank tile would paint over content it already had.
    Abandoned,
}

/// Page geometry in PDF points, sent to the frontend up front so the virtual
/// scroller can size the document without rendering anything.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct PageSize {
    pub width_pt: f32,
    pub height_pt: f32,
}

/// Result of opening a document.
#[derive(Clone, Debug, serde::Serialize)]
pub struct DocumentInfo {
    pub id: u32,
    /// Geometry of every page, or only of page 1 when the open was lazy.
    pub pages: Vec<PageSize>,
    /// Pages in the document, which is known even when their sizes are not.
    pub page_count: usize,
    /// Whether `pages` is the whole table or only its first entry.
    pub lazy_geometry: bool,
    /// Time spent opening, i.e. parse and cross-reference repair.
    pub open_ms: f64,
    /// Milliseconds since process start when the open completed.
    pub at_ms: f64,
}

/// Startup mark recorded when this process parses documents uncontained.
///
/// Named as a constant so a check can look for the same string the code writes.
/// `AGENTS.md` records two copies of a distinction drifting until a mutation of
/// one survived; a mark asserted by its spelling in two places is that shape.
///
/// **Recorded for either route to the uncontained backend**, and it did not
/// used to be: the announcement lived inside [`Backend::default_here`], so
/// `TPDF_BACKEND=in-process` on a platform that *has* a boundary switched it off
/// leaving no mark and no log line. That is the one route where the outcome ---
/// hostile input parsed in the app process --- is invisible from inside, which
/// is exactly where a record is worth having. The wording no longer says "no
/// worker on this platform", because that is now true of only one of the two
/// ways to get here.
pub const UNSANDBOXED_MARK: &str = "unsandboxed: documents parsed in this process";

/// Where documents are parsed and rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// In this process, on the render thread. The control, reached only by
    /// asking for it with `TPDF_BACKEND=in-process`: every platform that
    /// compiles has a worker, and `worker.rs` refuses any other at build time.
    InProcess,
    /// In a sandboxed child process, one per document.
    Worker,
}

impl Backend {
    /// The backend for this platform, unless `TPDF_BACKEND` overrides it.
    ///
    /// # Errors
    ///
    /// A value that is neither `worker` nor `in-process`. Refused rather than
    /// defaulted: the whole point of the variable is to pin down which of two
    /// implementations ran, and a typo that silently selects the *other* one
    /// makes a comparison between them report whatever it likes.
    pub fn from_env() -> Result<Self, String> {
        let chosen = Self::parse(std::env::var("TPDF_BACKEND").ok().as_deref())?;
        if chosen == Self::InProcess {
            announce_uncontained();
        }
        Ok(chosen)
    }

    /// Reads a backend name, or the platform default when there is none.
    fn parse(value: Option<&str>) -> Result<Self, String> {
        match value {
            None => Ok(Self::default_here()),
            Some("worker") => Ok(Self::Worker),
            Some("in-process") => Ok(Self::InProcess),
            Some(other) => Err(format!(
                "TPDF_BACKEND={other:?} is not a backend --- expected \"worker\" or \"in-process\""
            )),
        }
    }

    /// The default where no one has asked for anything.
    ///
    /// **Worker on every platform that has a boundary**: macOS since 2026-07-28
    /// (`sandbox_init` SBPL), Windows since 2026-07-29 (a low-integrity token
    /// inside a job object) and Linux since 2026-10-14 (Landlock and seccomp,
    /// `sandbox_linux.rs`).
    ///
    /// Windows was the fail-open path until this line changed, and the change is
    /// worth stating precisely because it is one word. The refusal in
    /// `Worker::spawn` was asserted by tests the whole time, but only a caller
    /// asking for `TPDF_BACKEND=worker` ever reached it --- the default never
    /// asked, so every real launch parsed hostile input in the app process with
    /// none of the containment `docs/THREAT-MODEL.md` requires.
    ///
    /// **The evidence is external, and the mark below is not it.** A milestone we
    /// record says what our code believes it did; `scripts/win_modules.py` reads
    /// the app process's module list from *outside* it while a document is open
    /// and asserts `pdfium.dll` is absent, with the module count beside it so a
    /// failed enumeration cannot read as containment. That check was run against
    /// this function *before* the flip and reported the parser mapped --- a
    /// control, and the reason the pass afterwards means anything.
    ///
    /// Workers on every platform that compiles, since 2026-10-15: `worker.rs`
    /// refuses any other at build time, so the in-process fallback this chose
    /// between is reached only by asking for it.
    fn default_here() -> Self {
        Self::Worker
    }
}

/// Records that this process parses documents uncontained.
///
/// Called from [`Backend::from_env`] rather than from
/// [`Backend::default_here`], so it covers every way of arriving at the
/// uncontained backend. There were two, the platform having no boundary and an
/// operator asking for it by name; since every platform that compiles has a
/// worker, the name is the only one left. It used to sit in `default_here`,
/// which left the asked-for route silent.
///
/// Deliberately not called from `parse`, which is the unit the tests drive:
/// marks and the log sink are process-global, so announcing there would make
/// `each_backend_can_be_asked_for_by_name` --- which asks for `in-process` ---
/// leave a mark that the test asserting the default's mark then reads, and the
/// pair would pass or fail on the order the harness happened to run them in.
/// The seam is the same one `diag::note_to` exists for, and the same reason.
///
/// Once per process: `from_env` is called per service, and a benchmark holding
/// several would otherwise print the same warning per construction and bury it
/// in its own repetition.
fn announce_uncontained() {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        mark(UNSANDBOXED_MARK);
        diag::note(
            "[WARN] documents are parsed in the app process, uncontained, because \
             TPDF_BACKEND=in-process asked for it. See BUILD.md.",
        );
    });
}

/// What a job is answered through, for any failure type.
///
/// Two failure types exist and there is one alias for both, rather than two
/// spellings of the same `Box<dyn FnOnce(..)>` that have to be kept in step.
pub(crate) type ReplyTo<T, E> = Box<dyn FnOnce(Result<T, E>) + Send>;

pub(crate) type Reply<T> = ReplyTo<T, String>;

/// A reply whose failure is more than prose.
///
/// Only [`Job::Open`] uses it, and only because one of its refusals is a
/// question rather than a verdict: a locked document is not a broken one, and
/// the difference has to survive the trip back to the reader. Every other job
/// fails one way and keeps [`Reply`].
pub(crate) type ReplyRefusal<T> = ReplyTo<T, progressive::Refusal>;

/// Looks up an open document, distinguishing an id that never existed from one
/// that has been closed.
///
/// Both backends keep their documents in a `Vec` whose index *is* the id, and
/// a closed document leaves a hole rather than being removed. Removing it would
/// shift every id after it, so a request already in flight would silently be
/// answered from the wrong document --- which is a far worse failure than an
/// error, because it looks like a rendering bug.
pub(crate) fn open_slot<T>(slots: &[Option<T>], doc: u32) -> Result<&T, String> {
    match slots.get(doc as usize) {
        Some(Some(value)) => Ok(value),
        Some(None) => Err(not_open(doc, true)),
        None => Err(not_open(doc, false)),
    }
}

/// As [`open_slot`], for a caller that needs to mutate what it finds.
pub(crate) fn open_slot_mut<T>(slots: &mut [Option<T>], doc: u32) -> Result<&mut T, String> {
    match slots.get_mut(doc as usize) {
        Some(Some(value)) => Ok(value),
        Some(None) => Err(not_open(doc, true)),
        None => Err(not_open(doc, false)),
    }
}

/// Why an id does not name an open document.
///
/// Shared by the two lookups above rather than written out in each, and that is
/// not tidiness: a mutation of the message in one of them survived every check,
/// because the worker path goes through `_mut` and the in-process tile path does
/// not. Two copies of a distinction are two places for it to drift, and the
/// drift is invisible --- both still refuse.
///
/// The distinction is worth having when one turns up in a log: an id past the
/// end is a caller that invented one, a hole is a caller still using a document
/// it closed itself.
pub(crate) fn not_open(doc: u32, in_range: bool) -> String {
    if in_range {
        said!("document {doc} has been closed")
    } else {
        said!("no such document: {doc}")
    }
}

pub(crate) enum Job {
    Open {
        path: PathBuf,
        /// The file, already open, when the caller has one.
        ///
        /// **What it buys is that the bytes mapped are the bytes hashed.** The
        /// app opens the document once and hands one clone of the handle here
        /// and one to `crate::edits::Edits::open`; a second `File::open` of the
        /// same name is a second lookup, and between the two a file can be
        /// replaced by one with the same page count. The reader then sees one
        /// document, `opened_as` describes another, and a later rewrite applies
        /// the plan to whichever the name reaches.
        ///
        /// `None` for a caller with no handle --- the eager open, every probe and
        /// benchmark --- and the backend then opens by name as it always did.
        file: Option<std::fs::File>,
        /// Collect only page 1's size instead of the whole table.
        lazy_geometry: bool,
        /// The reader's password, when a previous attempt came back locked.
        ///
        /// Owned rather than borrowed because a job outlives its caller's frame,
        /// and dropped with the job: nothing here retains it, and the only place
        /// it is held for a document's lifetime is the pool, which needs it to
        /// build that document's later workers.
        password: Option<String>,
        reply: ReplyRefusal<DocumentInfo>,
    },
    Tile {
        request: TileRequest,
        reply: Reply<TileOutcome>,
    },
    Text {
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        reply: Reply<PageText>,
    },
    Search {
        doc: u32,
        /// The run to answer, in walk order; a single-page search is a run of
        /// one. See `worker_proto::Request::Search`.
        pages: Vec<u32>,
        query: String,
        options: search::Options,
        /// The previous page's tail, when the walk had one --- see
        /// `search::Carry`.
        carry: Option<search::Carry>,
        reply: Reply<PageMatches>,
    },
    Content {
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        reply: Reply<Option<[f64; 4]>>,
    },
    Pictures {
        doc: u32,
        page: u32,
        reply: Reply<f32>,
    },
    PageCopy {
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        turns: u8,
        reply: Reply<CopiedPage>,
    },
    Graphic {
        doc: u32,
        request: crate::graphic::GraphicRequest,
        reply: Reply<Graphic>,
    },
    PageUnits {
        doc: u32,
        pages: Vec<u32>,
        reply: Reply<Vec<f32>>,
    },
    Geometry {
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        reply: Reply<CropGeometry>,
    },
    CropBox {
        doc: u32,
        page: u32,
        rect: [f32; 4],
        reply: Reply<[f32; 4]>,
    },
    RedactPlans {
        doc: u32,
        page: u32,
        regions: Vec<[f32; 4]>,
        reply: Reply<Vec<redact::RegionPlan>>,
    },
    Outline {
        doc: u32,
        reply: Reply<Outline>,
    },
    Links {
        doc: u32,
        reply: Reply<Links>,
    },
    Form {
        doc: u32,
        reply: Reply<forms::Form>,
    },
    TextRuns {
        doc: u32,
        page: u32,
        changes: Vec<textedit::Change>,
        outlines: bool,
        reply: Reply<textedit::PageRuns>,
    },
    Comments {
        doc: u32,
        reply: Reply<Comments>,
    },
    Mapping {
        doc: u32,
        reply: Reply<Vec<PageMapping>>,
    },
    Properties {
        doc: u32,
        reply: Reply<Properties>,
    },
    Shrink {
        doc: u32,
        compress: crate::compress::Compress,
        reply: Reply<crate::compress::Estimate>,
    },
    Codes {
        doc: u32,
        page: u32,
        reply: Reply<crate::codes::Page2dCodes>,
    },
    Append {
        doc: u32,
        /// Boxed because a plan is the one large thing any job carries, and
        /// every job is sized like the largest: clippy's `large_enum_variant`
        /// went red when `Plan` gained the list of other documents an import
        /// needs, 308 bytes against the next variant's 103.
        plan: Box<edits::Plan>,
        reply: Reply<save::Update>,
    },
    /// The revision a signature goes into. See [`RenderService::prepare_signature`].
    PrepareSignature {
        doc: u32,
        /// Seconds since the epoch, for the signature's `/M`.
        at: u64,
        /// Where a visible signature goes and what it shows; `None` for an
        /// invisible one. Boxed for `Append`'s reason: it carries pixels.
        visible: Option<Box<crate::sign_prepare::Visible>>,
        /// Which field to sign and whether the signature locks the
        /// document; the window sets nothing else of it.
        notes: crate::sign_prepare::Notes,
        reply: Reply<crate::sign_prepare::Unsigned>,
    },
    /// A visible signature's appearance, drawn. See
    /// [`RenderService::signature_preview`].
    SignaturePreview {
        doc: u32,
        /// Seconds since the epoch, for the date line.
        at: u64,
        /// What the signing would be sent; only the rectangle's size is read.
        visible: Box<crate::sign_prepare::Visible>,
        reply: Reply<crate::sign_prepare::Preview>,
    },
    /// What password this document was opened with, for a caller that has to
    /// parse its bytes itself. See [`RenderService::password`].
    Password {
        doc: u32,
        reply: Reply<Option<String>>,
    },
    Close {
        doc: u32,
        reply: Reply<()>,
    },
    /// Close every open document, and say how many there were.
    ///
    /// **For a webview that has just started**, which by definition holds no
    /// document id. See [`RenderService::release_all`].
    ReleaseAll {
        reply: Reply<usize>,
    },
}

/// Handle to the render thread. Cheap to clone.
#[derive(Clone)]
pub struct RenderService {
    views: textview::Source,
    tx: Arc<Sender<Job>>,
    /// Which requests are outstanding and which have been withdrawn. See
    /// `queue.rs`, which is where that state machine lives and is tested.
    queue: SharedQueue,
    /// The worker pool, in worker mode, so a withdrawal can reach a render
    /// already inside Pdfium. `None` in-process, where there is nothing to
    /// withdraw *to* --- the token in `queue` is the whole mechanism there.
    workers: Option<Arc<Workers>>,
    backend: Backend,
}

impl RenderService {
    /// Uses journaled text for rendering, links, selection and search, while retaining the source for saves.
    pub fn follow_text_edits(&self, edits: &edits::Edits) {
        self.views.follow(edits);
        // The render service already references the journal. A weak sender lets
        // the journal release an abandoned import without keeping the service alive.
        let sender = Arc::downgrade(&self.tx);
        edits.release_abandoned_sources_with(move |doc| {
            if let Some(tx) = sender.upgrade() {
                let _ = tx.send(Job::Close {
                    doc,
                    reply: Box::new(|_| {}),
                });
            }
        });
    }

    /// Reads baseline text operands and preflights a proposed pending batch in the worker.
    ///
    /// With `outlines`, the batch is the pending one and nothing is previewed:
    /// the runs come back outlined where the batch leaves them.
    pub fn text_runs(
        &self,
        doc: u32,
        page: u32,
        changes: Vec<textedit::Change>,
        outlines: bool,
        reply: Reply<textedit::PageRuns>,
    ) {
        let _ = self.tx.send(Job::TextRuns {
            doc,
            page,
            changes,
            outlines,
            reply,
        });
    }

    /// Starts the render thread on the backend this platform and environment
    /// select.
    ///
    /// # Panics
    ///
    /// An unreadable `TPDF_BACKEND`, which the app has already refused in `run()`
    /// before any window exists --- this is the backstop for a caller that has
    /// not. It is deliberately not where the message is *delivered*: a panic here
    /// happens inside the Tauri setup hook, which `App::run` invokes from AppKit's
    /// own frames, so it is non-unwinding and aborts through an unsymbolicated
    /// backtrace that races the watchdog's report about an occluded page.
    pub fn start(library_dir: PathBuf) -> Self {
        match Backend::from_env() {
            Ok(backend) => Self::start_with(library_dir, backend),
            Err(e) => panic!("{e}"),
        }
    }

    /// Starts the render thread on a named backend.
    ///
    /// Binding Pdfium (in-process) or spawning a worker both happen off this
    /// call, so a missing or mismatched library surfaces as a failed open rather
    /// than a panic during app setup.
    pub fn start_with(library_dir: PathBuf, backend: Backend) -> Self {
        Self::start_with_pool(library_dir, backend, pool_size())
    }

    /// Starts the render thread with an explicit pool size.
    ///
    /// Separate from the environment variable so that a benchmark can hold
    /// several services at different sizes in one process --- reading `TPDF_POOL`
    /// per service would make the sizes depend on when each was constructed,
    /// which is exactly the kind of thing an interleaved A/B is supposed to rule
    /// out rather than introduce.
    ///
    /// Ignored in-process: concurrent Pdfium in one process is undefined
    /// behaviour, so that backend is one thread whatever is asked for.
    pub fn start_with_pool(library_dir: PathBuf, backend: Backend, pool: usize) -> Self {
        Self::start_tuned(library_dir, backend, pool, idle_timeout())
    }

    /// Starts the render thread with an explicit pool size and idle timeout.
    ///
    /// The timeout is a parameter for the same reason the pool size is: a harness
    /// needs to watch a retirement happen without waiting the default thirty
    /// seconds for it, and `TPDF_IDLE_MS` would set it for every service in the
    /// process --- including the ones a check is using as controls. `AGENTS.md`
    /// records a control in this repository contaminated by the phase that ran
    /// before it; a shared environment variable is the same hazard with a wider
    /// blast radius.
    ///
    /// Ignored in-process, where there are no worker processes to retire.
    pub fn start_tuned(
        library_dir: PathBuf,
        backend: Backend,
        pool: usize,
        idle_after: Duration,
    ) -> Self {
        let pool = pool.max(1);
        let (tx, rx) = channel::<Job>();
        let queue = SharedQueue::default();
        let views = textview::Source::default();

        let workers = match backend {
            Backend::InProcess => {
                let thread_queue = queue.clone();
                let thread_views = views.clone();
                // One thread, because concurrent Pdfium in this process is
                // undefined behaviour whatever the handles are (module note).
                std::thread::Builder::new()
                    .name("tpdf-render".into())
                    .spawn(move || {
                        match InProcess::start(&library_dir, thread_queue, thread_views) {
                            Ok(engine) => serve(rx, &engine),
                            // Drain the queue, failing every job with the bind
                            // error, so callers get a diagnosable message instead
                            // of a hang.
                            Err(e) => drain(rx, &e),
                        }
                    })
                    .expect("failed to spawn render thread");
                None
            }
            Backend::Worker => {
                // The deadline is read here rather than taken as a parameter,
                // which is the opposite of the choice made for the pool size and
                // the idle timeout, and for the reason those two give: they are
                // parameters because a harness compares them against each other
                // in one process. Nothing compares two deadlines --- it is a
                // bound on pathological input, not a variant --- so `TPDF_CALL_MS`
                // is enough. It becomes a parameter the day something needs to
                // hold two services at different deadlines at once.
                let deadline = call_deadline();
                let mut engine =
                    Workers::new(library_dir, queue.clone(), pool, idle_after, deadline);
                engine.views = views.clone();
                let engine = Arc::new(engine);
                // Immediately, and this is the point of the whole mechanism: the
                // link, the sandbox and the font walk happen while Tauri and
                // WebKit are still coming up -- ~250 ms of which none is ours --
                // rather than while a reader waits for a first page.
                engine.prewarm();
                reap_idle(&engine, idle_after);
                watch_calls(&engine, deadline);
                serve_pooled(rx, engine.clone(), service_threads(pool));
                Some(engine)
            }
        };

        Self {
            views,
            tx: Arc::new(tx),
            queue,
            workers,
            backend,
        }
    }

    /// How many workers one document may have on this service.
    #[must_use]
    pub fn pool_size(&self) -> usize {
        self.workers.as_ref().map_or(1, |w| w.capacity())
    }

    /// The process id of the warmed spare, if one is waiting.
    ///
    /// Exposed for `examples/backend_probe.rs`, and it earns its place twice. A spare
    /// is a child process like any other, so anything counting this process's
    /// children counts it too --- which is how the pool-capacity check first went
    /// red, at `7 workers, capacity 6`, correctly. Excluding it needs its
    /// identity, not a bigger allowance.
    ///
    /// It is also the only *observable* that a pre-spawn happened at all. The
    /// alternative is a startup mark of ours, and `AGENTS.md` records why that is
    /// weaker: a mark says what our code believes it did, where a pid can be
    /// looked up in the process table by something that did not write it.
    #[must_use]
    pub fn spare_pid(&self) -> Option<u32> {
        self.workers.as_ref().and_then(|w| w.spare_pid())
    }

    /// Every process the spare slot is responsible for, warm or still warming.
    ///
    /// Distinct from [`RenderService::spare_pid`], which answers "is one ready to
    /// use". This answers "which children are not pool workers" --- and during the
    /// window between `fork` and the readiness notice those are different sets.
    #[must_use]
    pub fn spare_pids(&self) -> Vec<u32> {
        self.workers
            .as_ref()
            .map_or_else(Vec::new, |w| w.spare_pids())
    }

    /// Whether every spare process can currently be named.
    ///
    /// For a caller counting this process's children: between `fork` and
    /// registration there is a child that [`RenderService::spare_pids`] does not
    /// list, so a count taken then attributes it to a document's pool.
    #[must_use]
    pub fn spares_settled(&self) -> bool {
        self.workers.as_ref().is_none_or(|w| w.spares_settled())
    }

    /// How many workers this service adopted from the spare slot rather than
    /// spawning cold.
    ///
    /// **An accounting observable**, for the reason `AGENTS.md` records one: an
    /// adopted worker and a spawned one serve identically and differ only by the
    /// ~6.6 ms link and the ~7.4 ms font walk nobody is timing, so a growth path
    /// that stopped adopting would have no symptom at all. Zero on a backend
    /// with no pool, which is the same answer as a pool that never adopted ---
    /// the caller distinguishing them is `backend-probe`, which knows it started
    /// a worker backend.
    #[must_use]
    pub fn adopted(&self) -> u64 {
        self.workers.as_ref().map_or(0, |w| w.adopted())
    }

    /// Which backend this service is running.
    #[must_use]
    pub fn backend(&self) -> Backend {
        self.backend
    }

    /// Opens a document, invoking `reply` on a service thread when done.
    ///
    /// `lazy_geometry` skips collecting every page's size, which spike 0.2
    /// measured at 86 ms on a 775-page document --- the largest avoidable item
    /// in the startup budget. See PLAN §4.
    /// `password` is the reader's, when a previous attempt came back locked. It
    /// travels no further than the worker's stdin --- see `Request::Unlock`.
    pub fn open(
        &self,
        path: PathBuf,
        lazy_geometry: bool,
        password: Option<String>,
        reply: ReplyRefusal<DocumentInfo>,
    ) {
        self.open_handed(path, None, lazy_geometry, password, reply);
    }

    /// [`RenderService::open`] with the file already opened by the caller.
    ///
    /// Document opens retain a fingerprint handle. Page imports hand over the
    /// private copy used to compute their digest.
    pub fn open_handed(
        &self,
        path: PathBuf,
        file: Option<std::fs::File>,
        lazy_geometry: bool,
        password: Option<String>,
        reply: ReplyRefusal<DocumentInfo>,
    ) {
        if self
            .tx
            .send(Job::Open {
                path,
                file,
                lazy_geometry,
                password,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Requests a tile, invoking `reply` on a service thread when done.
    ///
    /// The reply runs on the thread that served the job deliberately: the
    /// protocol responder can be satisfied there directly, so no thread is
    /// spawned per request.
    ///
    /// **The reply is answered even when there is nobody to serve it.** Every
    /// other job here can be dropped on a failed send, because its reply closure
    /// owns a channel and dropping it wakes the caller's `recv` with an error.
    /// A tile's does not: it owns a `UriSchemeResponder`, and dropping one
    /// leaves the webview's `fetch` pending for as long as the page lives ---
    /// the frontend's own in-flight set never clears the entry, so that tile is
    /// never re-requested either. A shutdown would show as a viewport that
    /// stopped filling in rather than as an error.
    pub fn tile(&self, request: TileRequest, reply: Reply<TileOutcome>) {
        let rid = request.rid;
        self.queue.with(|queue| queue.enqueue(rid));

        if let Err(std::sync::mpsc::SendError(job)) = self.tx.send(Job::Tile { request, reply }) {
            // Forget the request rather than leaving it outstanding forever,
            // since nothing will ever dequeue it.
            self.queue.with(|queue| queue.forget(rid));
            if let Job::Tile { reply, .. } = job {
                reply(Err(said!("the render service has stopped")));
            }
        }
    }

    /// Extracts one page's characters, invoking `reply` on a service thread.
    ///
    /// This shares the job queue with tiles rather than getting one of its own.
    /// In worker mode that costs a text request only the wait for a *free
    /// thread*, since one of `pool + 2` is usually idle and the extraction then
    /// runs in a worker beside whatever tiles are rendering. In-process it is
    /// the older, harder cost: one thread, so the request queues behind
    /// whatever tile is running --- up to a second on the A0 sheet --- and a
    /// second thread there would need a second `FPDF_DOCUMENT`, which is
    /// undefined behaviour (see AGENTS.md).
    pub fn text(&self, doc: u32, page: u32, crop: Option<[f32; 4]>, reply: Reply<PageText>) {
        if self
            .tx
            .send(Job::Text {
                doc,
                page,
                crop,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Searches one page, invoking `reply` on a service thread.
    ///
    /// One page per job, rather than one job for the document, and that is the
    /// whole design: a job that scanned 775 pages would hold a service thread
    /// for a second and a half --- the only one, in-process --- and it would
    /// hold the *worker* it was running in for as long either way, which is one
    /// of the six a document may have. At page granularity a search interleaves
    /// with rendering, and the caller stops asking to cancel it --- there is
    /// nothing to withdraw.
    /// `pages` is the run to answer, in walk order, and is never empty --- a
    /// single-page search is a run of one. **One list rather than a first page
    /// beside it**: the two would be a fact stated twice, and the copy that goes
    /// wrong is the one nothing reads.
    pub fn search(
        &self,
        doc: u32,
        pages: Vec<u32>,
        query: String,
        options: search::Options,
        carry: Option<search::Carry>,
        reply: Reply<PageMatches>,
    ) {
        if self
            .tx
            .send(Job::Search {
                doc,
                pages,
                query,
                options,
                carry,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Measures a page's content box, invoking `reply` on a service thread.
    ///
    /// One job per page, and it costs a render --- the reader asked for this
    /// page, so measuring the document would be measuring 774 pages nobody is
    /// looking at.
    pub fn content(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        reply: Reply<Option<[f64; 4]>>,
    ) {
        if self
            .tx
            .send(Job::Content {
                doc,
                page,
                crop,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Measures the share of a page that pictures cover, invoking `reply` on
    /// a service thread. See [`run_pictures`].
    pub fn pictures(&self, doc: u32, page: u32, reply: Reply<f32>) {
        if self.tx.send(Job::Pictures { doc, page, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// One page as a Windows metafile with its words as text, invoking `reply`
    /// on a service thread (`pagecopy.rs`).
    pub fn page_copy(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        turns: u8,
        reply: Reply<CopiedPage>,
    ) {
        let job = Job::PageCopy {
            doc,
            page,
            crop,
            turns,
            reply,
        };
        if self.tx.send(job).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// The pictures and drawings inside a region, alone (`graphic.rs`),
    /// invoking `reply` on a service thread.
    pub fn graphic(
        &self,
        doc: u32,
        request: crate::graphic::GraphicRequest,
        reply: Reply<Graphic>,
    ) {
        if self
            .tx
            .send(Job::Graphic {
                doc,
                request,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Reads physical units for the named source pages in one worker request.
    pub fn page_units(&self, doc: u32, pages: Vec<u32>, reply: Reply<Vec<f32>>) {
        let _ = self.tx.send(Job::PageUnits { doc, pages, reply });
    }

    /// Reports a page's displayed size under a crop, on a service thread.
    pub fn geometry(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        reply: Reply<CropGeometry>,
    ) {
        if self
            .tx
            .send(Job::Geometry {
                doc,
                page,
                crop,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Maps a rectangle a reader dragged into a crop box, on a service thread.
    ///
    /// The inverse of [`Service::geometry`] and asked for once per gesture, not
    /// once per frame: the preview a reader watches is drawn in the space they
    /// are dragging in, and only the committed rectangle needs the page's turn.
    pub fn crop_box(&self, doc: u32, page: u32, rect: [f32; 4], reply: Reply<[f32; 4]>) {
        if self
            .tx
            .send(Job::CropBox {
                doc,
                page,
                rect,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Asks what removing each of one page's regions would take, on a service thread.
    ///
    /// Asked when a reader opens the redactions panel and after an edit that
    /// changes it, never on the path a page is drawn on: it costs a page load
    /// and an object walk, and the pool that answers it is the pool drawing
    /// tiles.
    pub fn redaction_plans(
        &self,
        doc: u32,
        page: u32,
        regions: Vec<[f32; 4]>,
        reply: Reply<Vec<redact::RegionPlan>>,
    ) {
        if self
            .tx
            .send(Job::RedactPlans {
                doc,
                page,
                regions,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Reads a document's outline, invoking `reply` on a service thread.
    ///
    /// One job for the whole tree rather than one per level, which is the
    /// opposite of the choice `search` makes and for the opposite reason: the
    /// walk is bounded at 10,000 entries and touches no page content, so it
    /// finishes in single-digit milliseconds, and a per-level protocol would
    /// hand the caller a cycle to terminate rather than a tree.
    pub fn outline(&self, doc: u32, reply: Reply<Outline>) {
        if self.tx.send(Job::Outline { doc, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Reads form widgets after the first page is painted.
    pub fn form(&self, doc: u32, reply: Reply<forms::Form>) {
        let _ = self.tx.send(Job::Form { doc, reply });
    }

    /// Reads every comment in a document, invoking `reply` on a service thread.
    ///
    /// One job for the whole document rather than one per page, which is the
    /// same choice `outline` makes and for a stronger reason: the answer comes
    /// from a single `lopdf` parse, so asking per page would repeat that parse
    /// once per page to produce a slice of the same list. See `crate::annots`.
    pub fn comments(&self, doc: u32, reply: Reply<Comments>) {
        if self.tx.send(Job::Comments { doc, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Reads every link in a document, invoking `reply` on a service thread.
    ///
    /// One job for the whole document, for the same reason `comments` is: both
    /// come out of one `lopdf` parse, so a per-page request would repeat that
    /// parse once per page to return a slice of the same list.
    pub fn links(&self, doc: u32, reply: Reply<Links>) {
        if self.tx.send(Job::Links { doc, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Reads what a document says about itself, invoking `reply` on a service
    /// thread.
    ///
    /// One job for the whole document, like `comments` and `links`, and out of
    /// the same single `lopdf` parse. See `crate::docinfo`.
    pub fn properties(&self, doc: u32, reply: Reply<Properties>) {
        if self.tx.send(Job::Properties { doc, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Works out what a smaller copy of the file a document was opened from
    /// would come to, invoking `reply` on a service thread. Nothing is written.
    pub fn shrink(
        &self,
        doc: u32,
        compress: crate::compress::Compress,
        reply: Reply<crate::compress::Estimate>,
    ) {
        let job = Job::Shrink {
            doc,
            compress,
            reply,
        };
        if self.tx.send(job).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Reads the QR codes and other 2D codes on one page, invoking `reply` on a
    /// service thread. See `codes.rs`; the page is drawn where it is parsed.
    pub fn codes(&self, doc: u32, page: u32, reply: Reply<crate::codes::Page2dCodes>) {
        if self.tx.send(Job::Codes { doc, page, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Reports, per page, whether the text means anything, on a service thread.
    ///
    /// Asked for lazily --- see [`crate::encoding`] and `RawDocument::mapping`.
    /// The reply is always exactly one entry per page, and a page nobody could
    /// judge comes back `truncated` rather than clean.
    pub fn mapping(&self, doc: u32, reply: Reply<Vec<PageMapping>>) {
        if self.tx.send(Job::Mapping { doc, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Builds the update section for a save that only adds marks, on a service
    /// thread.
    ///
    /// **The only request whose answer becomes a file**, and the reason it is a
    /// request at all is that building it is a parse of attacker-controlled
    /// bytes: doing it here puts it in the worker that already holds this
    /// document, under the same sandbox, deadline and restart as every render.
    /// What comes back is bytes and two numbers; every decision about the file
    /// on disk stays with the caller. See `save::append_update` and
    /// `docs/THREAT-MODEL.md` residual risk 18.
    ///
    /// Asked for **before** the document is closed, which is not a preference:
    /// the worker builds this from the document it has mapped, so there is no
    /// document to build it from afterwards. `save_document` in `lib.rs` already
    /// had that order, for the unrelated reason that a rename over a mapped file
    /// leaves the mapping serving the old inode.
    pub fn append(&self, doc: u32, plan: edits::Plan, reply: Reply<save::Update>) {
        if self
            .tx
            .send(Job::Append {
                doc,
                plan: Box::new(plan),
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Builds the revision a signature goes into, in whichever engine holds the
    /// document --- a worker, wherever there is one.
    ///
    /// The worker half of Phase 6 step 2: `sign_prepare::prepare` parses the
    /// document, so it runs where every other parse of it runs. What comes back
    /// is an update section with an empty hole, its `/ByteRange` and a digest;
    /// the key that fills the hole is never in the process that built it.
    pub fn prepare_signature(
        &self,
        doc: u32,
        at: u64,
        visible: Option<crate::sign_prepare::Visible>,
        notes: crate::sign_prepare::Notes,
        reply: Reply<crate::sign_prepare::Unsigned>,
    ) {
        if self
            .tx
            .send(Job::PrepareSignature {
                doc,
                at,
                visible: visible.map(Box::new),
                notes,
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Draws a visible signature's appearance, by the code that signs, in the
    /// engine that holds `doc`.
    ///
    /// `doc` names the worker, not a page: nothing of the document is read.
    /// See `run_signature_preview`.
    pub fn signature_preview(
        &self,
        doc: u32,
        at: u64,
        visible: crate::sign_prepare::Visible,
        reply: Reply<crate::sign_prepare::Preview>,
    ) {
        if self
            .tx
            .send(Job::SignaturePreview {
                doc,
                at,
                visible: Box::new(visible),
                reply,
            })
            .is_err()
        {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// What password this document was opened with, if it needed one.
    ///
    /// **Asked for, rather than read out of the pool, because the pool is not
    /// the only place it lives.** `Workers` holds one per open document so it
    /// can unlock the workers it grows later, and reading it from there would be
    /// a synchronous accessor like [`RenderService::pool_size`] --- and would
    /// answer `None` for the in-process backend, where the document and its
    /// password sit on the render thread. A job goes to whichever engine is
    /// running and gets the same answer from both.
    ///
    /// The one caller is a save. An append to an encrypted document re-reads the
    /// written file to check the cross-reference chained correctly, and `lopdf`
    /// parses **no objects at all** without the key --- so that check would see
    /// zero pages against the two it expects and roll a correct save back. The
    /// value goes no further than that read: `docs/THREAT-MODEL.md` §T6.9.
    pub fn password(&self, doc: u32, reply: Reply<Option<String>>) {
        if self.tx.send(Job::Password { doc, reply }).is_err() {
            // Render thread is gone; nothing left to reply with.
        }
    }

    /// Withdraws a tile request by its `rid`.
    ///
    /// Safe to call at any point in the request's life, including after it has
    /// finished --- an unknown `rid` is simply ignored, because the caller
    /// cannot know whether its reply is already on the way.
    ///
    /// In worker mode this has two halves and they do different jobs. The queue
    /// here is what the **caller** sees: a request withdrawn before it is
    /// claimed never reaches a worker at all, and one withdrawn afterwards comes
    /// back `Abandoned` whatever the worker did with it. The wire withdrawal is
    /// what stops the **worker** burning a second of CPU on a tile nobody wants.
    /// Neither substitutes for the other --- and it is the first that makes the
    /// second's race harmless, since a `Withdraw` that overtakes its own tile on
    /// the pipe is a no-op in the worker's queue but has already set the token
    /// this side. That last part is only true because `Queue` tracks **every**
    /// in-flight request rather than the most recent one; it did not, and the
    /// note in `queue.rs` records what that silently cost.
    ///
    /// The worker pool sends the withdrawal directly to a known holder. It
    /// broadcasts when the request has not yet been assigned.
    pub fn cancel(&self, rid: u64) {
        self.queue.with(|queue| queue.withdraw(rid));

        if let Some(workers) = &self.workers {
            workers.broadcast_withdraw(rid);
        }
    }

    /// Closes every open document, on a service thread.
    ///
    /// **For a webview that has just started.** Nothing else may call it: a
    /// running page holds document ids, and this invalidates all of them.
    ///
    /// The reply is a count rather than `()` because a caller cannot see the
    /// table --- without it, *nothing was open* and *everything was released*
    /// arrive as the same answer, and one of those is the interesting one.
    pub fn release_all(&self, reply: Reply<usize>) {
        if self.tx.send(Job::ReleaseAll { reply }).is_err() {
            // Render thread is gone; every document went with it.
        }
    }

    /// Releases a document and everything holding it open.
    ///
    /// In worker mode that is a process, which is why this exists at all: before
    /// the boundary a leaked document was a heap allocation, and now it is a
    /// sandboxed child holding 7.8--48.2 MB (`worker-probe`, per corpus). A
    /// reader who opens a dozen files in a session should not end up with a
    /// dozen of them.
    ///
    /// **Safe to call the moment the caller stops wanting the document**, with
    /// requests still outstanding. [`Workers::close`] owns that guarantee and
    /// states the argument for it --- FIFO dequeue puts the close after
    /// everything already queued, and a drain covers the requests that are
    /// still *running* in workers about to be killed. Restating it here would
    /// be a second copy to drift, and the half that is easy to lose is the
    /// drain. Anything arriving after the close is answered "has been closed"
    /// rather than from another document, because the id leaves a hole rather
    /// than being removed.
    pub fn close(&self, doc: u32, reply: Reply<()>) {
        if self.tx.send(Job::Close { doc, reply }).is_err() {
            // Render thread is gone; nothing left to reply with, and every
            // document went with it.
        }
    }
}

/// What a backend has to be able to do.
///
/// One method per job, so the dispatch below is written once and neither backend
/// can quietly grow a job the other does not serve.
///
/// `&self` rather than `&mut self`, because the worker backend is served by
/// several threads at once and the in-process one cannot be. Each keeps whatever
/// interior mutability it needs: a `RefCell` where there is provably one thread,
/// a `Mutex` and a `Condvar` where there are several.
pub(crate) trait Engine {
    fn open(
        &self,
        path: &Path,
        file: Option<std::fs::File>,
        lazy_geometry: bool,
        password: Option<&str>,
    ) -> Result<DocumentInfo, progressive::Refusal>;
    fn tile(&self, request: &TileRequest) -> Result<TileOutcome, String>;
    fn text(&self, doc: u32, page: u32, crop: Option<[f32; 4]>) -> Result<PageText, String>;
    /// One page's hits, or a run's --- see [`Engine::search`]'s implementations
    /// and `worker_proto::Request::Search`, where `pages` is described.
    ///
    /// `pages` empty is a single-page request. Otherwise it is the run to
    /// answer, in walk order, `pages[0]` being `page`; the answers after the
    /// first arrive in `PageMatches::more`, and there may be fewer of them than
    /// were asked for.
    fn search(
        &self,
        doc: u32,
        page: u32,
        pages: &[u32],
        query: &str,
        options: search::Options,
        carry: Option<&search::Carry>,
    ) -> Result<PageMatches, String>;
    fn content(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
    ) -> Result<Option<[f64; 4]>, String>;
    fn pictures(&self, doc: u32, page: u32) -> Result<f32, String>;
    fn page_copy(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        turns: u8,
    ) -> Result<CopiedPage, String>;
    fn graphic(
        &self,
        doc: u32,
        request: &crate::graphic::GraphicRequest,
    ) -> Result<Graphic, String>;
    fn page_units(&self, doc: u32, pages: Vec<u32>) -> Result<Vec<f32>, String>;
    fn geometry(&self, doc: u32, page: u32, crop: Option<[f32; 4]>)
        -> Result<CropGeometry, String>;
    fn crop_box(&self, doc: u32, page: u32, rect: [f32; 4]) -> Result<[f32; 4], String>;
    fn redaction_plans(
        &self,
        doc: u32,
        page: u32,
        regions: &[[f32; 4]],
    ) -> Result<Vec<redact::RegionPlan>, String>;
    fn outline(&self, doc: u32) -> Result<Outline, String>;
    fn form(&self, doc: u32) -> Result<forms::Form, String>;
    fn text_runs(
        &self,
        doc: u32,
        page: u32,
        changes: &[textedit::Change],
        outlines: bool,
    ) -> Result<textedit::PageRuns, String>;
    fn comments(&self, doc: u32) -> Result<Comments, String>;

    fn links(&self, doc: u32) -> Result<Links, String>;
    fn mapping(&self, doc: u32) -> Result<Vec<PageMapping>, String>;
    fn properties(&self, doc: u32) -> Result<Properties, String>;
    fn shrink(
        &self,
        doc: u32,
        compress: crate::compress::Compress,
    ) -> Result<crate::compress::Estimate, String>;
    fn codes(&self, doc: u32, page: u32) -> Result<crate::codes::Page2dCodes, String>;
    fn append(&self, doc: u32, plan: &edits::Plan) -> Result<save::Update, String>;
    fn prepare_signature(
        &self,
        doc: u32,
        at: u64,
        visible: Option<&crate::sign_prepare::Visible>,
        notes: &crate::sign_prepare::Notes,
    ) -> Result<crate::sign_prepare::Unsigned, String>;
    fn signature_preview(
        &self,
        doc: u32,
        at: u64,
        visible: &crate::sign_prepare::Visible,
    ) -> Result<crate::sign_prepare::Preview, String>;
    fn password(&self, doc: u32) -> Result<Option<String>, String>;
    fn close(&self, doc: u32) -> Result<(), String>;

    /// Closes every open document, returning how many were closed.
    ///
    /// Separate from calling [`Engine::close`] in a loop by the caller, because
    /// the caller cannot see which slots are filled --- ids leave holes rather
    /// than being removed, so "every id below the highest" is neither the set of
    /// open documents nor knowable from outside.
    fn release_all(&self) -> Result<usize, String>;
}

/// Serves one job and answers it.
pub(crate) fn dispatch(job: Job, engine: &dyn Engine) {
    match job {
        Job::Open {
            path,
            file,
            lazy_geometry,
            password,
            reply,
        } => reply(engine.open(&path, file, lazy_geometry, password.as_deref())),
        Job::Tile { request, reply } => reply(engine.tile(&request)),
        Job::Text {
            doc,
            page,
            crop,
            reply,
        } => reply(engine.text(doc, page, crop)),
        Job::Search {
            doc,
            pages,
            query,
            options,
            carry,
            reply,
        } => {
            // A run of one is the single-page request, and is handed on as one:
            // `Engine::search` reads an empty `pages` as "just this page", which
            // is what keeps the reply byte-identical to what it was before runs
            // existed. See `worker_proto::Request::Search`.
            let first = pages.first().copied().unwrap_or_default();
            let run: &[u32] = if pages.len() > 1 { &pages } else { &[] };
            reply(engine.search(doc, first, run, &query, options, carry.as_ref()))
        }
        Job::Content {
            doc,
            page,
            crop,
            reply,
        } => reply(engine.content(doc, page, crop)),
        Job::Pictures { doc, page, reply } => reply(engine.pictures(doc, page)),
        Job::PageCopy {
            doc,
            page,
            crop,
            turns,
            reply,
        } => reply(engine.page_copy(doc, page, crop, turns)),
        Job::Graphic {
            doc,
            request,
            reply,
        } => reply(engine.graphic(doc, &request)),
        Job::PageUnits { doc, pages, reply } => reply(engine.page_units(doc, pages)),
        Job::Geometry {
            doc,
            page,
            crop,
            reply,
        } => reply(engine.geometry(doc, page, crop)),
        Job::CropBox {
            doc,
            page,
            rect,
            reply,
        } => reply(engine.crop_box(doc, page, rect)),
        Job::RedactPlans {
            doc,
            page,
            regions,
            reply,
        } => reply(engine.redaction_plans(doc, page, &regions)),
        Job::Outline { doc, reply } => reply(engine.outline(doc)),
        Job::Form { doc, reply } => reply(engine.form(doc)),
        Job::TextRuns {
            doc,
            page,
            changes,
            outlines,
            reply,
        } => reply(engine.text_runs(doc, page, &changes, outlines)),
        Job::Comments { doc, reply } => reply(engine.comments(doc)),
        Job::Properties { doc, reply } => reply(engine.properties(doc)),
        Job::Shrink {
            doc,
            compress,
            reply,
        } => reply(engine.shrink(doc, compress)),
        Job::Codes { doc, page, reply } => reply(engine.codes(doc, page)),
        Job::Links { doc, reply } => reply(engine.links(doc)),
        Job::Mapping { doc, reply } => reply(engine.mapping(doc)),
        Job::Append { doc, plan, reply } => reply(engine.append(doc, &plan)),
        Job::PrepareSignature {
            doc,
            at,
            visible,
            notes,
            reply,
        } => reply(engine.prepare_signature(doc, at, visible.as_deref(), &notes)),
        Job::SignaturePreview {
            doc,
            at,
            visible,
            reply,
        } => reply(engine.signature_preview(doc, at, &visible)),
        Job::Password { doc, reply } => reply(engine.password(doc)),
        Job::Close { doc, reply } => reply(engine.close(doc)),
        Job::ReleaseAll { reply } => reply(engine.release_all()),
    }
}

/// Serves jobs on this thread until every handle to the service is dropped.
fn serve(rx: Receiver<Job>, engine: &dyn Engine) {
    for job in rx {
        dispatch(job, engine);
    }
}

/// Fails every job with the same message, for a backend that never started.
fn drain(rx: Receiver<Job>, error: &str) {
    for job in rx {
        job.fail(error);
    }
}

impl Job {
    pub(crate) fn document(&self) -> Option<u32> {
        match self {
            Self::Open { .. } | Self::ReleaseAll { .. } => None,
            Self::Tile { request, .. } => Some(request.doc),
            Self::Text { doc, .. }
            | Self::Search { doc, .. }
            | Self::Content { doc, .. }
            | Self::Pictures { doc, .. }
            | Self::PageCopy { doc, .. }
            | Self::Graphic { doc, .. }
            | Self::PageUnits { doc, .. }
            | Self::Geometry { doc, .. }
            | Self::CropBox { doc, .. }
            | Self::RedactPlans { doc, .. }
            | Self::Outline { doc, .. }
            | Self::Links { doc, .. }
            | Self::Form { doc, .. }
            | Self::TextRuns { doc, .. }
            | Self::Comments { doc, .. }
            | Self::Mapping { doc, .. }
            | Self::Properties { doc, .. }
            | Self::Shrink { doc, .. }
            | Self::Codes { doc, .. }
            | Self::Append { doc, .. }
            | Self::PrepareSignature { doc, .. }
            | Self::SignaturePreview { doc, .. }
            | Self::Password { doc, .. }
            | Self::Close { doc, .. } => Some(*doc),
        }
    }

    /// Answers the job with `error`, whatever it asked for.
    ///
    /// The variants are one list rather than an arm each, because every reply
    /// but `Open`'s takes the same `Err(String)` and only its type differs, which
    /// a `|` pattern cannot join. The `match` the macro writes is still
    /// exhaustive, so a new job that is not named here does not compile.
    pub(crate) fn fail(self, error: &str) {
        macro_rules! answer {
            ($($variant:ident),+ $(,)?) => {
                match self {
                    // Not locked: a backend that never started has not looked
                    // at the document, so it cannot be saying anything about
                    // its encryption.
                    Job::Open { reply, .. } => reply(Err(progressive::Refusal {
                        reason: error.to_string(),
                        locked: false,
                    })),
                    $(Job::$variant { reply, .. } => reply(Err(error.to_string())),)+
                }
            };
        }
        answer!(
            Tile,
            Text,
            Search,
            Content,
            Pictures,
            PageCopy,
            Graphic,
            Geometry,
            PageUnits,
            CropBox,
            RedactPlans,
            Outline,
            Form,
            TextRuns,
            Comments,
            Links,
            Mapping,
            Properties,
            Shrink,
            Codes,
            Append,
            PrepareSignature,
            SignaturePreview,
            Password,
            Close,
            ReleaseAll,
        );
    }
}

// ---------------------------------------------------------------- in-process

/// Documents parsed in this process, on the render thread.
///
/// A `RefCell` and not a `Mutex`, and the difference is the whole reason this
/// backend exists as a separate one: concurrent Pdfium is undefined behaviour
/// (see the module note), so this is served by exactly **one** thread and a lock
/// here would suggest otherwise while never being contended. The worker backend
/// is the one that gets a pool.
struct InProcess {
    views: textview::Source,
    bindings: Bindings,
    /// Indexed by document id, with a hole where one has been closed. See
    /// [`open_slot`].
    docs: std::cell::RefCell<Vec<Option<OpenDocument>>>,
    queue: SharedQueue,
}

impl InProcess {
    /// Binds Pdfium, which is the only part of this that can fail up front.
    fn start(
        library_dir: &Path,
        queue: SharedQueue,
        views: textview::Source,
    ) -> Result<Self, String> {
        let pdfium = bind_pdfium(library_dir)?;
        // Loading and binding the Pdfium dylib is a fixed cost paid before any
        // document can be opened, so it needs its own line in the startup
        // budget. It has no counterpart in worker mode: the app process does not
        // bind Pdfium at all there, which is the point.
        mark("pdfium bound");
        Ok(Self {
            views,
            bindings: progressive::bindings_of(pdfium),
            docs: std::cell::RefCell::new(Vec::new()),
            queue,
        })
    }
}

impl Engine for InProcess {
    fn open(
        &self,
        path: &Path,
        file: Option<std::fs::File>,
        lazy_geometry: bool,
        password: Option<&str>,
    ) -> Result<DocumentInfo, progressive::Refusal> {
        let t0 = Instant::now();
        let doc = if let Some(mut file) = file {
            use std::io::Read;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            OpenDocument::open_owned(self.bindings, bytes.into(), password)?
        } else {
            OpenDocument::open(self.bindings, path, password)?
        };
        let open_ms = t0.elapsed().as_secs_f64() * 1000.0;
        mark("document parsed");

        let size_of = |index: u32| -> Result<PageSize, String> {
            let page = doc.page(index)?;
            Ok(PageSize {
                width_pt: page.width_pt(),
                height_pt: page.height_pt(),
            })
        };

        let page_count = doc.page_count();
        // Lazy geometry loads exactly one page, because the first page's size is
        // what the viewer needs to lay out its first frame. The scroller
        // estimates the rest from it and corrects as pages arrive (PLAN §4).
        let pages: Vec<PageSize> = if lazy_geometry {
            match page_count {
                0 => Vec::new(),
                _ => vec![size_of(0)?],
            }
        } else {
            (0..page_count).map(size_of).collect::<Result<_, _>>()?
        };

        // Borrowed only to append. Pdfium is never called under this borrow:
        // `AGENTS.md` records a re-entrant call panicking a `RefCell` here.
        let mut docs = self.docs.borrow_mut();
        let id = docs.len() as u32;
        docs.push(Some(doc));
        drop(docs);
        // Distinct from `document parsed`: collecting page geometry walks every
        // page object, which on a long document is its own measurable cost.
        mark("document open complete");

        Ok(DocumentInfo {
            id,
            pages,
            page_count: page_count as usize,
            lazy_geometry,
            open_ms,
            at_ms: since_process_start_ms(),
        })
    }

    /// Claims a request, renders it, and releases it --- or drops it if it was
    /// withdrawn while queued.
    ///
    /// The claim is what makes a withdrawal unambiguous: it moves the request
    /// from queued to in flight under one lock, so a withdrawal arriving at any
    /// instant either finds it queued and marks it, or finds it running and
    /// cancels it.
    fn tile(&self, request: &TileRequest) -> Result<TileOutcome, String> {
        let token = match self.queue.with(|queue| queue.claim(request.rid)) {
            Claim::Start(token) => token,
            Claim::Withdrawn => return Ok(TileOutcome::Abandoned),
        };

        let docs = self.docs.borrow();
        let result = open_slot(&docs, request.doc).and_then(|doc| {
            doc.with_text_view(&self.views.view(request.doc), |view| {
                render_tile(self.bindings, view, request, &token)
            })
        });
        drop(docs);
        self.queue.with(|queue| queue.release(request.rid));
        result
    }

    fn text(&self, doc: u32, page: u32, crop: Option<[f32; 4]>) -> Result<PageText, String> {
        open_slot(&self.docs.borrow(), doc)?
            .with_text_view(&self.views.view(doc), |view| run_text(view, page, crop))
    }

    fn search(
        &self,
        doc: u32,
        page: u32,
        pages: &[u32],
        query: &str,
        options: search::Options,
        carry: Option<&search::Carry>,
    ) -> Result<PageMatches, String> {
        let docs = self.docs.borrow();
        let document = open_slot(&docs, doc)?;
        document.with_text_view(&self.views.view(doc), |view| {
            if pages.is_empty() {
                return run_search(view, page, query, options, carry);
            }
            packed(run_search_range(view, pages, query, options, carry)?)
        })
    }

    fn mapping(&self, doc: u32) -> Result<Vec<PageMapping>, String> {
        Ok(run_mapping(open_slot(&self.docs.borrow(), doc)?))
    }

    fn content(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
    ) -> Result<Option<[f64; 4]>, String> {
        open_slot(&self.docs.borrow(), doc)?.with_text_view(&self.views.view(doc), |view| {
            run_content(self.bindings, view, page, crop, &CancelToken::default())
        })
    }

    fn pictures(&self, doc: u32, page: u32) -> Result<f32, String> {
        open_slot(&self.docs.borrow(), doc)?
            .with_text_view(&self.views.view(doc), |view| run_pictures(view, page))
    }

    fn page_copy(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
        turns: u8,
    ) -> Result<CopiedPage, String> {
        open_slot(&self.docs.borrow(), doc)?.with_text_view(&self.views.view(doc), |view| {
            run_page_copy(view, page, crop, turns)
        })
    }

    fn graphic(
        &self,
        doc: u32,
        request: &crate::graphic::GraphicRequest,
    ) -> Result<Graphic, String> {
        open_slot(&self.docs.borrow(), doc)?.with_text_view(&self.views.view(doc), |view| {
            crate::graphic::export(view, request)
        })
    }

    fn page_units(&self, doc: u32, pages: Vec<u32>) -> Result<Vec<f32>, String> {
        open_slot(&self.docs.borrow(), doc)?.page_units(&pages)
    }

    fn geometry(
        &self,
        doc: u32,
        page: u32,
        crop: Option<[f32; 4]>,
    ) -> Result<CropGeometry, String> {
        geometry_of(open_slot(&self.docs.borrow(), doc)?, page, crop)
    }

    fn crop_box(&self, doc: u32, page: u32, rect: [f32; 4]) -> Result<[f32; 4], String> {
        crop_box_of(open_slot(&self.docs.borrow(), doc)?, page, rect)
    }

    fn redaction_plans(
        &self,
        doc: u32,
        page: u32,
        regions: &[[f32; 4]],
    ) -> Result<Vec<redact::RegionPlan>, String> {
        redaction_plans_of(open_slot(&self.docs.borrow(), doc)?, page, regions)
    }

    fn outline(&self, doc: u32) -> Result<Outline, String> {
        Ok(run_outline(open_slot(&self.docs.borrow(), doc)?))
    }

    fn form(&self, doc: u32) -> Result<forms::Form, String> {
        open_slot(&self.docs.borrow(), doc)?.graph().form()
    }
    fn text_runs(
        &self,
        doc: u32,
        page: u32,
        changes: &[textedit::Change],
        outlines: bool,
    ) -> Result<textedit::PageRuns, String> {
        let docs = self.docs.borrow();
        let document = open_slot(&docs, doc)?;
        if outlines {
            text_edit_runs(self.bindings, document, page, changes, true)
        } else {
            text_edit_draft(self.bindings, document, page, changes)
        }
    }

    fn comments(&self, doc: u32) -> Result<Comments, String> {
        run_comments(open_slot(&self.docs.borrow(), doc)?)
    }

    fn links(&self, doc: u32) -> Result<Links, String> {
        open_slot(&self.docs.borrow(), doc)?.with_text_view(&self.views.view(doc), run_links)
    }

    fn properties(&self, doc: u32) -> Result<Properties, String> {
        run_properties(open_slot(&self.docs.borrow(), doc)?)
    }

    fn shrink(
        &self,
        doc: u32,
        compress: crate::compress::Compress,
    ) -> Result<crate::compress::Estimate, String> {
        run_shrink(
            self.bindings,
            open_slot(&self.docs.borrow(), doc)?,
            compress,
            matches!(compress, crate::compress::Compress::Lossless),
        )
    }

    fn codes(&self, doc: u32, page: u32) -> Result<crate::codes::Page2dCodes, String> {
        run_codes(self.bindings, open_slot(&self.docs.borrow(), doc)?, page)
    }

    fn append(&self, doc: u32, plan: &edits::Plan) -> Result<save::Update, String> {
        run_append(open_slot(&self.docs.borrow(), doc)?, plan)
    }

    fn prepare_signature(
        &self,
        doc: u32,
        at: u64,
        visible: Option<&crate::sign_prepare::Visible>,
        notes: &crate::sign_prepare::Notes,
    ) -> Result<crate::sign_prepare::Unsigned, String> {
        run_prepare_signature(open_slot(&self.docs.borrow(), doc)?, at, visible, notes)
    }

    fn signature_preview(
        &self,
        doc: u32,
        at: u64,
        visible: &crate::sign_prepare::Visible,
    ) -> Result<crate::sign_prepare::Preview, String> {
        // Asked of an open document, as it is of a worker, so a preview for a
        // document that has gone fails the same way on both backends.
        open_slot(&self.docs.borrow(), doc)?;
        run_signature_preview(self.bindings, at, visible)
    }

    fn password(&self, doc: u32) -> Result<Option<String>, String> {
        Ok(open_slot(&self.docs.borrow(), doc)?
            .graph()
            .password()
            .map(str::to_string))
    }

    /// Drops the document, which is what closes the Pdfium handle.
    fn close(&self, doc: u32) -> Result<(), String> {
        let mut docs = self.docs.borrow_mut();
        // Looked up first, so closing an id twice is an error rather than a
        // silent success. Unlike a withdrawal, a caller here *does* know what it
        // has open --- a second close is a caller that has lost track, and that
        // is worth saying rather than absorbing.
        open_slot_mut(&mut docs, doc)?;
        docs[doc as usize] = None;
        Ok(())
    }

    fn release_all(&self) -> Result<usize, String> {
        let mut docs = self.docs.borrow_mut();
        // Counted before they go, because `Option::take` on an empty slot is
        // indistinguishable from one on a full slot afterwards --- and the count
        // is the whole reply: a caller cannot see this table, so a bare `Ok(())`
        // would leave "nothing was open" and "everything was released" identical.
        let held = docs.iter().filter(|slot| slot.is_some()).count();
        // Cleared rather than emptied. A `Vec::clear` renumbers, and an id that
        // arrives late from a webview that has not stopped talking would then
        // name whatever opened next --- which is the reason a close leaves a hole
        // rather than removing the entry.
        for slot in docs.iter_mut() {
            *slot = None;
        }
        Ok(held)
    }
}

/// Binds to the Pdfium dynamic library.
///
/// The binary must match the API version `pdfium-render` was built against ---
/// `pdfium_latest` currently means chromium/7881. A newer Pdfium is not
/// automatically compatible. See AGENTS.md.
fn bind_pdfium(library_dir: &Path) -> Result<&'static progressive::BoundPdfium, String> {
    progressive::bind(library_dir)
}

/// Which region of a document to render, from the request naming it.
pub(crate) fn tile_spec(req: &TileRequest) -> TileSpec {
    TileSpec {
        scale: req.scale,
        turns: req.turns,
        x: req.x,
        y: req.y,
        width: req.width,
        height: req.height,
    }
}

/// What a tile render left in the caller's buffer.
pub(crate) enum TileFill {
    /// The pixels are in the buffer's first [`progressive::tile_bytes`] bytes,
    /// inverted already if the request asked for it.
    Drawn {
        /// Time inside Pdfium, in microseconds.
        render_us: u64,
    },
    /// The request was withdrawn mid-render. See [`TileOutcome::Abandoned`].
    Abandoned,
}

/// Renders one tile of one document into a buffer the caller supplies.
///
/// **The one place a tile's pixels are produced**, and it is a separate function
/// from [`render_tile`] because of what the worker does with them: it renders
/// straight into the shared mapping it answers from, where [`render_tile`]
/// allocates a `Vec` the coordinator copies out of. Before this split the worker
/// allocated a tile, PDFium filled it, and the worker copied it into the
/// mapping --- two touches of up to 16 MB per tile that nothing downstream could
/// see.
///
/// Takes the document rather than the table it lives in, so that the two
/// backends can disagree about how documents are stored --- a worker holds
/// exactly one and the app process holds a `Vec` with holes in it --- without
/// this needing to know.
///
/// # Errors
///
/// The page cannot be loaded or cropped, the buffer is too small, or Pdfium
/// reports a render failure.
pub(crate) fn render_tile_into(
    bindings: Bindings,
    doc: &OpenDocument,
    req: &TileRequest,
    cancel: &CancelToken,
    pixels: &mut [u8],
) -> Result<TileFill, String> {
    // Cached, because Pdfium re-parses a page on every `FPDF_LoadPage` --- 44 ms
    // on the A0 sheet, which loading per tile request would charge a six-tile
    // screenful nearly four times over.
    let page = doc.page_cropped(req.page, req.crop)?;
    let spec = tile_spec(req);

    let t0 = Instant::now();
    // No slice: the pause callback returns "stop" the moment the token is set,
    // so cancellation costs one poll interval either way, and slicing measured a
    // 1--2% overhead for nothing this path needs.
    let progress = progressive::render_tile_into_with(
        bindings,
        &page,
        spec,
        pixels,
        None,
        cancel,
        progressive::RenderOptions {
            annotations: req.annotations,
            printing: req.printing,
        },
    )?;
    let render_us = t0.elapsed().as_micros() as u64;

    match progress.outcome {
        Outcome::Done => {}
        // The bitmap holds a genuine partial composite, but whether a partial
        // tile is worth putting on screen is not measured (AGENTS.md), so it is
        // dropped rather than shipped on a guess.
        Outcome::Cancelled => return Ok(TileFill::Abandoned),
        Outcome::Failed(status) => return Err(said!("render failed with Pdfium status {status}")),
    }

    // Before the encode either caller may do, so PNG and raw ship the same
    // pixels, and after the cancellation check, so a tile that is about to be
    // dropped is not paid for.
    if req.invert {
        invert::invert_lightness(&mut pixels[..progressive::tile_bytes(spec)]);
    }

    Ok(TileFill::Drawn { render_us })
}

/// Renders one tile of one document, allocating for it.
///
/// [`render_tile_into`] with a buffer of its own, for every caller that has no
/// mapping to render into: the in-process backend, the OCR gate and the probes.
///
/// # Errors
///
/// As [`render_tile_into`], plus a PNG encode that fails.
pub(crate) fn render_tile(
    bindings: Bindings,
    doc: &OpenDocument,
    req: &TileRequest,
    cancel: &CancelToken,
) -> Result<TileOutcome, String> {
    let mut rgba = vec![0u8; progressive::tile_bytes(tile_spec(req))];
    let render_us = match render_tile_into(bindings, doc, req, cancel, &mut rgba)? {
        TileFill::Abandoned => return Ok(TileOutcome::Abandoned),
        TileFill::Drawn { render_us } => render_us,
    };

    let t1 = Instant::now();
    let bytes = match req.format {
        // Already RGBA and already in a `Vec` --- Pdfium rendered straight into
        // it. The safe path's `as_rgba_bytes()` allocated and copied a second
        // one, which at 2048² is 16 MB per tile.
        TileFormat::Raw => rgba,
        TileFormat::Png => encode_png(&rgba, req.width as u32, req.height as u32)?,
    };
    let encode_us = t1.elapsed().as_micros() as u64;
    mark("first tile rendered");

    Ok(TileOutcome::Rendered(Tile {
        bytes,
        width: req.width,
        height: req.height,
        format: req.format,
        render_us,
        encode_us,
    }))
}

/// Preflight text edits and render a bounded crop for an uncommitted draft.
///
/// With `outlines`, `changes` is the batch already pending and there is no
/// draft: the runs are moved to where that batch leaves them and returned
/// without a preview.
pub(crate) fn text_edit_runs(
    bindings: Bindings,
    document: &OpenDocument,
    page: u32,
    changes: &[textedit::Change],
    outlines: bool,
) -> Result<textedit::PageRuns, String> {
    let mut runs = document.graph().text_runs(page)?;
    if outlines {
        // A batch the journal holds was preflighted when it was applied, so
        // this does not fail in practice; if it did, the source's own outlines
        // are still where the source drew its text, and the save that follows
        // refuses the batch loudly. Outlines are not the place to report it.
        if let Ok(placed) = textedit::placements(document.graph().parsed()?, page, changes) {
            for run in &mut runs.runs {
                if let Some(rect) = placed.get(&run.operator) {
                    run.display_rect = *rect;
                }
            }
        }
        return Ok(runs);
    }
    let proposed = textview::View {
        changes: changes.to_vec(),
        fields: Vec::new(),
    };
    document.with_text_view(&proposed, |view| {
        if let Some(change) = changes
            .iter()
            .rev()
            .find(|change| change.page == page && change.layout.is_some())
        {
            let mut preview = textedit::preview_batch(document.graph().parsed()?, changes, change)?;
            let original = runs
                .runs
                .iter()
                .find(|run| run.operator == change.operator)
                .ok_or("text preview source disappeared")?
                .display_rect;
            // `extent`, not `rect`: the box is what the reader outlines, while
            // the crop has to show every run the draft pushed along the line as
            // well, or the moved text is half outside the picture.
            let rect = [
                preview.extent[0].min(original[0]) - 8.,
                preview.extent[1].min(original[1]) - 8.,
                preview.extent[2].max(original[2]) + 8.,
                preview.extent[3].max(original[3]) + 8.,
            ];
            let scale = 2_f32
                .min(1024. / (rect[2] - rect[0]).max(1.))
                .min(512. / (rect[3] - rect[1]).max(1.));
            let request = TileRequest {
                annotations: true,
                printing: false,
                rid: 0,
                doc: 0,
                page,
                scale,
                turns: 0,
                invert: false,
                x: (rect[0].max(0.) * scale).floor() as i32,
                y: (rect[1].max(0.) * scale).floor() as i32,
                width: ((rect[2] - rect[0]).max(1.) * scale)
                    .ceil()
                    .clamp(1., 1024.) as u16,
                height: ((rect[3] - rect[1]).max(1.) * scale).ceil().clamp(1., 512.) as u16,
                format: TileFormat::Png,
                crop: None,
            };
            match render_tile(bindings, view, &request, &CancelToken::new())? {
                TileOutcome::Rendered(tile) => preview.png = tile.bytes,
                TileOutcome::Abandoned => return Err(said!("text preview was cancelled")),
            }
            runs.preview = Some(preview);
        }
        Ok(runs)
    })
}

/// A GUI draft can continue a layout refused in Noto by supplying the
/// document's installed face. CLI and probe requests have no OS lookup.
pub(crate) fn text_edit_draft(
    bindings: Bindings,
    document: &OpenDocument,
    page: u32,
    changes: &[textedit::Change],
) -> Result<textedit::PageRuns, String> {
    text_edit_runs(bindings, document, page, changes, false).or_else(|refusal| {
        textedit::retry_with_font(document.graph().parsed()?, page, changes, refusal)
    })
}

pub(crate) fn encode_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    encode_png_with_density(rgba, width, height, None)
}

pub(crate) fn encode_png_with_density(
    rgba: &[u8],
    width: u32,
    height: u32,
    dpi: Option<f32>,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_pixel_dims(dpi.map(|dpi| {
            let per_metre = (dpi / 0.0254).round() as u32;
            png::PixelDimensions {
                xppu: per_metre,
                yppu: per_metre,
                unit: png::Unit::Meter,
            }
        }));
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // Fast compression: this is a latency path, not an archival one.
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder
            .write_header()
            .map_err(|e| format!("png header failed: {e}"))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| format!("png encode failed: {e}"))?;
    }
    Ok(out)
}

/// A crop box's size and its place inside the page the file describes.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct CropGeometry {
    /// The cropped page's displayed width in points.
    pub width_pt: f32,
    /// The cropped page's displayed height in points.
    pub height_pt: f32,
    /// The crop's left edge in the file's display space, points from its corner.
    pub left: f32,
    /// The crop's top edge in the file's display space, points from its corner.
    pub top: f32,
}

/// Measures one page's content box on the render thread.
///
/// # Errors
///
/// The page, its physical unit, or the complete rendered bitmap could not be read.
pub fn run_content(
    bindings: Bindings,
    document: &OpenDocument,
    page: u32,
    crop: Option<[f32; 4]>,
    cancel: &CancelToken,
) -> Result<Option<[f64; 4]>, String> {
    let units = document.page_units(&[page])?;
    content::content_box(
        bindings,
        &document.page_cropped(page, crop)?,
        units[0],
        cancel,
    )
}

/// The share of one page that pictures cover, from 0 to 1
/// (`scanshare::picture_share`).
///
/// The page's own pictures and those inside its Form XObjects at any depth
/// (`objects::pictures`), all in the page's space, against the crop box in the
/// same space, as [`redaction_plans_of`] measures them. A picture PDFium will
/// not measure has the unmeasurable box and so covers the page: the cost is one
/// page read that did not need to be, and the words over existing text are
/// dropped anyway.
pub fn run_pictures(document: &OpenDocument, page: u32) -> Result<f32, String> {
    let page = document.page(page)?;
    Ok(crate::scanshare::picture_share(
        page.crop_pt(),
        &objects::pictures(&page),
    ))
}

/// *Copy page for PowerPoint*'s answer: the metafile, and how many texts a
/// clip or a cover hides and the copy therefore leaves out (`pagecopy.rs`), so the window
/// can say that the copy lacks something the page shows.
pub type CopiedPage = (Vec<u8>, u32);

/// *Copy a graphic*'s answer: the file's bytes (none for a description), and
/// what the region holds (`graphic.rs`).
pub type Graphic = (Vec<u8>, crate::graphic::GraphicFound);

/// One page as a Windows metafile with its words as text (`pagecopy.rs`).
#[cfg(windows)]
pub(crate) fn run_page_copy(
    document: &OpenDocument,
    page: u32,
    crop: Option<[f32; 4]>,
    turns: u8,
) -> Result<CopiedPage, String> {
    crate::pagecopy::emf(document, page, crop, turns)
}

/// The other platforms: refused. See the Windows arm.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn run_page_copy(
    _: &OpenDocument,
    _: u32,
    _: Option<[f32; 4]>,
    _: u8,
) -> Result<CopiedPage, String> {
    // windows-only: page-copy
    Err(said!("a page is copied for PowerPoint on Windows only"))
}

/// Where a crop box lands inside the page the file describes, and how big it is.
///
/// **The frontend keeps every rectangle in the file's display space and this is
/// what lets it.** A comment, a link and one of the reader's own marks all
/// arrive measured from the *file's* displayed corner; a crop moves that corner,
/// and rather than restating all three in a space that changes whenever the
/// reader crops, they stay put and are drawn at `rect - (left, top)`. One number
/// pair, applied at the point of drawing, against three vocabularies that would
/// otherwise each need a crop-aware variant.
///
/// It is also why a mark is *sent* in the file's space: a mark made while
/// cropped and saved after the crop changed would otherwise be written where the
/// crop was rather than where the words are.
pub fn geometry_of(
    document: &OpenDocument,
    page: u32,
    crop: Option<[f32; 4]>,
) -> Result<CropGeometry, String> {
    // The file's own box first, and its size: everything below is expressed
    // against it, so it has to be read from a page nothing has cropped.
    let (file_box, file_width, file_height, turns) = {
        let page = document.page(page)?;
        (
            page.crop_pt(),
            page.width_pt(),
            page.height_pt(),
            page.quarter_turns(),
        )
    };
    if crop.is_none() {
        return Ok(CropGeometry {
            width_pt: file_width,
            height_pt: file_height,
            left: 0.0,
            top: 0.0,
        });
    }

    // The cropped page's *own* report of its size rather than the rectangle's
    // width and height, so that a disagreement between the two is something a
    // check can see instead of something this function defines away.
    let cropped = document.page_cropped(page, crop)?;
    // The media box clips the requested crop. Its effective corner is the
    // origin both the saved page and its glyph boxes will use.
    let placed = place_crop(turns, file_width, file_height, file_box, cropped.crop_pt());
    Ok(CropGeometry {
        width_pt: cropped.width_pt(),
        height_pt: cropped.height_pt(),
        left: placed[0],
        top: placed[1],
    })
}

/// Where a crop box sits in the file's display space: `[left, top, right, bottom]`.
///
/// Split out of [`geometry_of`], which reads only the corner, so that
/// [`crop_from_display`] has something to be the inverse *of*. The two carry
/// separate rotation arms --- [`crate::text::to_device`] and
/// [`crate::text::from_device`] --- so a round trip through both is a real
/// comparison rather than a tautology, which is what
/// `a_dragged_rectangle_maps_back_to_the_crop_that_produced_it` asserts.
///
/// `file_box` is the page's own `/CropBox` and is subtracted first: a crop box
/// is in absolute page coordinates, and the display space starts at the file
/// box's corner rather than at the origin.
fn place_crop(
    turns: u8,
    file_width: f32,
    file_height: f32,
    file_box: [f32; 4],
    want: [f32; 4],
) -> [f32; 4] {
    // Through the one implementation that knows the turn. A second rotation
    // table here is the trap `docs/TRAPS.md` records as two tables disagreeing
    // at every turn but zero.
    crate::text::to_device(
        turns,
        file_width,
        file_height,
        [
            f64::from(want[0] - file_box[0]),
            f64::from(want[1] - file_box[1]),
            f64::from(want[2] - file_box[0]),
            f64::from(want[3] - file_box[1]),
        ],
    )
}

/// The crop box that would place a rectangle a reader dragged where they dragged it.
///
/// **The inverse of [`place_crop`], and it exists because a crop is the one
/// thing a reader draws that is not stored in the space they drew it in.** A
/// mark's `/QuadPoints` and a crop box are both in the page's own unrotated
/// space, so both need this turn undone --- the difference is that a mark goes
/// through the model as a *display* rectangle and is turned by `save.rs` at the
/// moment it is written, whereas a crop box **is** what the model holds. So the
/// turn has to be undone before the edit is made rather than when it is saved,
/// and that is why this is asked for rather than computed in `crop.ts`: the
/// frontend is never told a page's `/Rotate`.
///
/// `rect` is `[left, top, right, bottom]` in the **file's** display space, y
/// downwards from the file's displayed corner --- which is the space every
/// rectangle in the frontend is in, and what `Viewer.fileRectOn` produces.
/// Returns `[left, bottom, right, top]` with y upwards, in the page's absolute
/// coordinates, which is the space `page_content_box` answers in and `page_crop`
/// accepts.
///
/// Clamped to the file's own box, which the drag's own clamp cannot do: the
/// reader's rectangle is clamped to the *cropped* page they can see, and a crop
/// already in force means that page is inside the file's. Composing two crops is
/// legal and this keeps the result a subset rather than trusting the arithmetic
/// to have stayed inside.
pub fn crop_from_display(
    turns: u8,
    file_width: f32,
    file_height: f32,
    file_box: [f32; 4],
    rect: [f32; 4],
) -> [f32; 4] {
    let back = crate::text::from_device(turns, file_width, file_height, rect);
    let want = [
        back[0] as f32 + file_box[0],
        back[1] as f32 + file_box[1],
        back[2] as f32 + file_box[0],
        back[3] as f32 + file_box[1],
    ];
    [
        want[0].max(file_box[0]).min(file_box[2]),
        want[1].max(file_box[1]).min(file_box[3]),
        want[2].max(file_box[0]).min(file_box[2]),
        want[3].max(file_box[1]).min(file_box[3]),
    ]
}

/// Reads the page a drag landed on, and maps the drag into a crop box.
///
/// The document half of [`crop_from_display`]: the turn and the file's own box
/// are the page's, and everything else is pure.
pub fn crop_box_of(document: &OpenDocument, page: u32, rect: [f32; 4]) -> Result<[f32; 4], String> {
    let page = document.page(page)?;
    Ok(crop_from_display(
        page.quarter_turns(),
        page.width_pt(),
        page.height_pt(),
        page.crop_pt(),
        rect,
    ))
}

/// What removing each of a page's marked regions would take, and what it would miss.
///
/// **The one thing a reader reviewing a redaction cannot work out for
/// themselves.** The frontend knows which words a region *covers* --- it holds
/// the character boxes --- and it cannot know which text-showing operations
/// those characters belong to, because that is a fact about the content stream.
/// Route B removes a whole operation when any of its glyphs is inside, so the
/// two answers differ by exactly the collateral, which is what `docs/PLAN.md`
/// §6 step 2 calls an over-selection.
///
/// One call per page rather than per region, for the reason the comments panel's
/// covered words are fetched a page at a time: the page load and the object walk
/// are the cost and they are per page, while [`redact::covered`] is a pure
/// comparison per region.
///
/// `regions` are in the **file's display space**, `[left, top, right, bottom]`
/// with y downwards --- the space `Viewer.fileRectOn` produces and the model
/// holds a pending redaction in. They are brought into the page's own space by
/// [`crop_from_display`], which is the same conversion a dragged crop goes
/// through and is shared rather than written twice: two rotation tables
/// disagreeing at every turn but zero is a trap this repository has paid for.
pub fn redaction_plans_of(
    document: &OpenDocument,
    page: u32,
    regions: &[[f32; 4]],
) -> Result<Vec<redact::RegionPlan>, String> {
    let index = page;
    let page = document.page(page)?;
    let objects = objects::read(&page)?;
    let turns = page.quarter_turns();
    let (width, height) = (page.width_pt(), page.height_pt());
    let file_box = page.crop_pt();
    let image_objects = objects
        .all
        .iter()
        .filter(|object| object.kind == "image")
        .count();
    // **What PDFium cannot answer, asked once for the page rather than once per
    // region.** Whether the picture under a region is this page's own or a
    // letterhead drawn on all of them is a fact about the object graph, and the
    // graph is parsed at most once for the life of the document --- so this costs
    // a content-stream decode, and the regions on a page share it.
    let form_pictures: Vec<usize> = objects.forms.iter().map(|form| form.images.len()).collect();
    let shared = document
        .graph()
        .shared_draws(index, image_objects, &form_pictures);
    let path_objects = objects
        .all
        .iter()
        .filter(|object| object.kind == "path")
        .count();
    // Asked only of a page that has paths, so a page of plain text does not
    // pay for a second decode of its content.
    let clips = (path_objects > 0)
        .then(|| document.graph().path_clips(index, path_objects))
        .flatten();
    // What each path is, for cutting at a region's edge. Decoded only when a
    // region reports a drawing that reaches beyond it, and then once.
    let drawings = std::cell::OnceCell::new();
    // The same for the drawings inside the page's forms, decoded when a
    // region first touches one.
    let form_path_counts: Vec<usize> = objects.forms.iter().map(|form| form.paths.len()).collect();
    let form_paths = std::cell::OnceCell::new();
    // What `lopdf` says about the page's shows, for taking part of one.
    // Decoded when a region first touches text, and then once.
    let show_facts = std::cell::OnceCell::new();
    Ok(regions
        .iter()
        .map(|region| {
            let want = crop_from_display(turns, width, height, file_box, *region);
            let mut plan = redact::covered(&objects.all, &objects.forms, want);
            // **Before the plan leaves this process**, so a shared object is
            // reported to the reader reviewing the removal rather than refused
            // by the writer afterwards. See `redact::leave_shared`.
            redact::leave_shared(&mut plan, &shared, &objects.all, &objects.forms);
            redact::leave_unplaced(&mut plan, clips.as_deref(), &objects.all);
            if plan.unhandled.iter().any(|left| left.kind == "path") {
                let drawings =
                    drawings.get_or_init(|| document.graph().path_drawings(index, path_objects));
                redact::cut_crossing(&mut plan, drawings.as_deref(), want, &objects.all);
            }
            // After `leave_shared`, which takes a form the document draws
            // more than once out of the list this reads.
            if !plan.form_crossing.is_empty() {
                let facts = form_paths
                    .get_or_init(|| document.graph().form_paths(index, &form_path_counts));
                redact::settle_form_paths(&mut plan, &objects.forms, facts, want);
            }
            // Last, so it reads the shows every rule above has settled.
            // Only the page's own text: `objects.glyphs` has no entry for a
            // form's, so a show inside a form still goes whole.
            let cut_text = if plan.shows.is_empty() {
                Vec::new()
            } else {
                let facts = show_facts
                    .get_or_init(|| document.graph().show_facts(index, objects.glyphs.len()));
                redact::cut_within(
                    &mut plan,
                    &objects.all,
                    &objects.glyphs,
                    facts.as_deref(),
                    want,
                )
            };
            // What the page's own text loses, in the order it is drawn: all of
            // a show that goes whole, as a removal or as a cut of every glyph,
            // and the glyphs taken out of one cut in part.
            // And every show any part of goes from, in full: `lines`.
            let mut touched: Vec<usize> = plan
                .shows
                .iter()
                .copied()
                .chain(plan.show_cuts.iter().map(|cut| cut.ordinal))
                .collect();
            touched.sort_unstable();
            let in_forms = |plan: &redact::Plan| -> Vec<&str> {
                plan.form_shows
                    .iter()
                    .filter_map(|(at, ordinal)| {
                        objects
                            .forms
                            .iter()
                            .find(|form| form.at == *at)
                            .and_then(|form| form.text.get(*ordinal))
                            .map(|text| text.draws.as_str())
                    })
                    .collect()
            };
            let mut lines = String::new();
            let mut kept_spans: Vec<(usize, usize)> = Vec::new();
            for ordinal in touched {
                if !lines.is_empty() {
                    // A separator between shows represents no removed glyph.
                    kept_spans.push((lines.len(), lines.len() + 1));
                    lines.push(' ');
                }
                let partial = plan
                    .show_cuts
                    .iter()
                    .find(|cut| cut.ordinal == ordinal && !cut.takes_all());
                if let Some((cut, glyphs)) =
                    partial.zip(objects.glyphs.get(ordinal).and_then(Option::as_ref))
                {
                    for (index, glyph) in glyphs.glyphs.iter().enumerate() {
                        let start = lines.len();
                        lines.push_str(&glyph.draws);
                        if lines.len() > start && cut.take.binary_search(&index).is_err() {
                            if let Some(last) = kept_spans.last_mut().filter(|span| span.1 == start)
                            {
                                last.1 = lines.len();
                            } else {
                                kept_spans.push((start, lines.len()));
                            }
                        }
                    }
                } else if let Some(text) = objects.text.get(ordinal) {
                    lines.push_str(text);
                }
            }
            for text in in_forms(&plan) {
                if !lines.is_empty() {
                    // A separator between shows represents no removed glyph.
                    kept_spans.push((lines.len(), lines.len() + 1));
                    lines.push(' ');
                }
                lines.push_str(text);
            }
            let mut own: Vec<(usize, &str)> = plan
                .shows
                .iter()
                .copied()
                .chain(
                    plan.show_cuts
                        .iter()
                        .filter(|cut| cut.takes_all())
                        .map(|cut| cut.ordinal),
                )
                .filter_map(|ordinal| Some((ordinal, objects.text.get(ordinal)?.as_str())))
                .chain(
                    cut_text
                        .iter()
                        .map(|(ordinal, text)| (*ordinal, text.as_str())),
                )
                .collect();
            own.sort_by_key(|(ordinal, _)| *ordinal);
            redact::RegionPlan {
                paths: plan.paths.clone(),
                path_objects,
                cuts: plan.cuts.clone(),
                text_objects: objects.text.len(),
                images: plan.images.clone(),
                image_objects,
                form_shows: plan.form_shows.clone(),
                // Every form on the page, whether or not this region touches it.
                // See the field: a plan merges a page's regions, and a count
                // present only when some region covered that form would be
                // missing exactly when another region needed it.
                shared: plan.shared.clone(),
                form_paths: redact::FormPaths {
                    whole: plan.form_paths.clone(),
                    cuts: plan.form_cuts.clone(),
                    objects: objects
                        .forms
                        .iter()
                        .map(|form| (form.at, form.paths.len()))
                        .collect(),
                },
                form_images: plan.form_images.clone(),
                form_image_objects: objects
                    .forms
                    .iter()
                    .map(|form| (form.at, form.images.len()))
                    .collect(),
                form_text_objects: objects
                    .forms
                    .iter()
                    .map(|form| (form.at, form.text.len()))
                    .collect(),
                // Joined by a space, because a row shows one line and the
                // operations either side of a break are two operations. What is
                // deliberately not done here is trimming: an operation that
                // draws only spaces is still an operation the removal deletes,
                // and a caller flattening this for a row is what decides how it
                // reads.
                taking: own
                    .into_iter()
                    .map(|(_, text)| text)
                    // Then the text inside forms, which is drawn on the same
                    // page and is as much *what this removal takes* as the
                    // page's own -- so it reaches every reader that asks what
                    // went: the review panel, the byte scan's needles, the
                    // outline and form carriers, and the OCR gate's survivors.
                    .chain(in_forms(&plan))
                    .collect::<Vec<_>>()
                    .join(" "),
                lines,
                kept_spans,
                unhandled: plan.unhandled,
                show_cuts: plan.show_cuts,
                shows: plan.shows,
                area: want,
            }
        })
        .collect())
}

/// Extracts one page's characters on the render thread.
///
/// `crop` for the reason [`TileRequest::crop`] gives, and it is not optional in
/// the sense of "nice to have": character boxes are measured from the displayed
/// page's corner, so text extracted without the reader's crop lands every caret
/// and every highlight out by the crop's offset.
pub(crate) fn run_text(
    document: &OpenDocument,
    page: u32,
    crop: Option<[f32; 4]>,
) -> Result<PageText, String> {
    text::extract(&document.page_cropped(page, crop)?)
}

/// Searches one page on the render thread.
///
/// Extraction happens here and the characters are dropped again: only the
/// matches cross to the frontend. A 775-page document's text is tens of
/// megabytes as JSON and the frontend needs it only for the pages it draws, so
/// shipping it in order to search it would be the expensive half of a cheap
/// operation.
pub(crate) fn run_search(
    document: &OpenDocument,
    page: u32,
    query: &str,
    options: search::Options,
    carry: Option<&search::Carry>,
) -> Result<PageMatches, String> {
    // `None`, and that is a statement rather than a shortcut: a crop moves
    // character *boxes* and leaves character *indices* alone, and a match is a
    // range of indices. Extracting under the reader's crop would cost the crop
    // set-and-restore on every page of a document-wide search to produce
    // identical answers.
    Ok(search::search_codes(
        &document.page_codes(page, None)?,
        page,
        query,
        options,
        carry,
    ))
}

/// How many bytes of answers a range request may accumulate before it stops.
///
/// [`crate::worker_proto::MAX_REPLY_BYTES`] is 32 MB and a reply that exceeds it
/// leaves the stream mid-line, which kills the worker --- so a bound here is not
/// a nicety, it is what keeps a document with a hit on every line from turning a
/// search into a crash. A tenth of the limit, because the estimate below is an
/// estimate: it counts the characters a match carries and not the JSON around
/// them, and the margin is what pays for the field names, the escaping and the
/// carry.
///
/// `docs/TRAPS.md` records the shape --- *an unbounded report crossing a bounded
/// pipe turns a bad file into a failed check*.
const RANGE_BUDGET_BYTES: usize = 3 * 1024 * 1024;

/// Searches a run of pages on the render thread, answering as many as fit.
///
/// **A prefix of `pages`, never a subset**, and the caller continues from the
/// first page it was not given an answer for. Returning a subset would need the
/// carry chain to be rebuilt around the holes, and a hit that spans a break is
/// exactly what the chain exists for.
///
/// The query is compiled once for the whole run rather than once per page ---
/// see [`search::Prepared`], which is what a scan of 775 pages was paying 775
/// times.
///
/// Stops early on three things: the byte budget, a page that will not extract,
/// and a pattern that does not compile. The last is a property of the query, so
/// it is reported on the first page and the rest of the run is not walked ---
/// which is what the frontend does with it anyway.
///
/// # Errors
///
/// The first page failing to extract. A later one ends the run instead, because
/// by then there are answers to hand back and losing them to report a damaged
/// page would hide the hits on the pages before it.
pub(crate) fn run_search_range(
    document: &OpenDocument,
    pages: &[u32],
    query: &str,
    options: search::Options,
    carry: Option<&search::Carry>,
) -> Result<Vec<PageMatches>, String> {
    let prepared = match search::Prepared::new(query, options) {
        Ok(prepared) => prepared,
        // Reported on the first page and nowhere else. Every page would say the
        // same thing, and walking the rest to repeat it is a queue in front of
        // the tiles for no information.
        Err(problem) => {
            let first = pages.first().copied().unwrap_or_default();
            return Ok(vec![search::PageMatches {
                page: first,
                matches: Vec::new(),
                chars: 0,
                problem: Some(problem),
                tail: None,
                more: Vec::new(),
            }]);
        }
    };

    search_run(&prepared, pages, carry, RANGE_BUDGET_BYTES, |page| {
        document.page_codes(page, None)
    })
}

/// [`run_search_range`]'s walk, with the characters supplied.
///
/// A seam rather than a loop inside the caller, and for the reason
/// `docs/TRAPS.md` gives about a decision reachable only by a running pool:
/// three things here can be wrong in ways no correct document would reveal ---
/// the budget stopping the run, the carry chaining only between neighbours, and
/// a damaged page ending the run rather than losing the pages before it --- and
/// every one of them needs pages this repository's fixtures do not have. With
/// the fetch a parameter they can be driven directly.
fn search_run(
    prepared: &search::Prepared,
    pages: &[u32],
    carry: Option<&search::Carry>,
    budget: usize,
    mut codes_of: impl FnMut(u32) -> Result<Arc<Vec<u32>>, String>,
) -> Result<Vec<PageMatches>, String> {
    let mut answers: Vec<PageMatches> = Vec::with_capacity(pages.len());
    let mut spent = 0usize;
    // The carry given by the caller for the first page, then each page's own
    // tail for the next --- but only between pages the caller listed adjacently,
    // which is the same rule the walk applies across requests. A caller that
    // lists two pages that are not neighbours gets no carry between them,
    // because a phrase does not span a break that is not there.
    let mut carried: Option<search::Carry> = carry.cloned();
    for (step, page) in pages.iter().copied().enumerate() {
        let codes = match codes_of(page) {
            Ok(codes) => codes,
            Err(e) if answers.is_empty() => return Err(e),
            // A page that will not extract ends the run rather than losing it.
            // The caller asks about that page on its own next, gets the same
            // failure, and skips it --- which is what the per-page walk has
            // always done with a damaged page.
            Err(_) => break,
        };
        let adjacent = step > 0 && pages[step - 1] + 1 == page;
        let carry = if step == 0 || adjacent {
            carried.as_ref()
        } else {
            None
        };
        let answer = prepared.search_page(&codes, page, carry);
        carried = answer.tail.clone();
        spent += weight_of(&answer);
        answers.push(answer);
        if spent >= budget {
            break;
        }
    }
    Ok(answers)
}

/// Folds a run's answers into the one a caller sees: the first, carrying the
/// rest.
///
/// # Errors
///
/// The run answered nothing at all, which `run_search_range` does not do --- it
/// either fails or returns at least the first page. Reported rather than
/// unwrapped, because an empty answer read as a page with no hits is the
/// reassuring branch and would be wrong.
pub(crate) fn packed(mut answers: Vec<PageMatches>) -> Result<PageMatches, String> {
    if answers.is_empty() {
        return Err("the search answered no pages at all".into());
    }
    let rest = answers.split_off(1);
    let mut first = answers.pop().expect("just checked there is one");
    first.more = rest;
    Ok(first)
}

/// Roughly how many bytes one page's answer will occupy as JSON.
///
/// An estimate and named as one. What it has to be is *monotone in the thing
/// that can run away* --- the number of matches and the text each carries ---
/// rather than accurate: the search's budget leaves an order of magnitude of
/// margin precisely so that the JSON scaffolding this does not count cannot
/// close it.
fn weight_of(answer: &PageMatches) -> usize {
    /// The fixed part of one match: five numbers, their field names, and the
    /// punctuation between them.
    const PER_MATCH: usize = 96;
    answer
        .matches
        .iter()
        .map(|m| PER_MATCH + m.before.len() + m.hit.len() + m.after.len())
        .sum::<usize>()
        + answer.tail.as_ref().map_or(0, |t| t.codes.len() * 8)
}

/// Walks a document's outline on the render thread.
pub(crate) fn run_outline(document: &OpenDocument) -> Outline {
    outline::read(document)
}

/// Reads a document's comments on the render thread.
///
/// Cached inside [`crate::docgraph::DocumentGraph`], so the `lopdf` parse this costs happens at
/// most once per open document however often the panel is opened --- the same
/// arrangement `run_mapping` has, and `annots::scan` is what it wraps.
pub(crate) fn run_comments(document: &OpenDocument) -> Result<Comments, String> {
    document.graph().comments(document.page_count() as usize)
}

/// Builds a save's update section on the render thread.
///
/// The counterpart of `run_comments` and its siblings, and the one that produces
/// bytes destined for a file rather than a fact about the document --- see
/// `worker_proto::Request::Append` for why that belongs here anyway.
pub(crate) fn run_append(
    document: &OpenDocument,
    plan: &edits::Plan,
) -> Result<save::Update, String> {
    document.graph().append(plan)
}

/// Builds a signature's revision on the render thread.
///
/// [`run_append`]'s counterpart for Phase 6 step 2, and a parse for the same
/// reason: see `sign_prepare.rs`.
pub(crate) fn run_prepare_signature(
    document: &OpenDocument,
    at: u64,
    visible: Option<&crate::sign_prepare::Visible>,
    notes: &crate::sign_prepare::Notes,
) -> Result<crate::sign_prepare::Unsigned, String> {
    document.graph().prepare_signature(at, visible, notes)
}

/// Appends a signature's long-term validation data to the mapped signed copy
/// and reads the result, on the render thread. See
/// `crate::worker_proto::Request::AppendValidation`.
pub(crate) fn run_append_validation(
    document: &OpenDocument,
    gathered: &crate::sign_dss::Gathered,
) -> Result<crate::sign_dss::Extended, String> {
    document
        .graph()
        .append_validation(gathered, document.page_count())
}

/// Builds a document timestamp's revision over the mapped signed copy, on the
/// render thread. See
/// `crate::worker_proto::Request::PrepareDocumentTimestamp`.
pub(crate) fn run_prepare_document_timestamp(
    document: &OpenDocument,
) -> Result<crate::sign_prepare::Unsigned, String> {
    document.graph().prepare_document_timestamp()
}

/// Reads the signatures the mapped document already holds, with their
/// values, on the render thread. See
/// `crate::worker_proto::Request::SurveySignatures`.
pub(crate) fn run_survey_signatures(
    document: &OpenDocument,
) -> Result<crate::sign_dss::Survey, String> {
    document.graph().survey_signatures(document.page_count())
}

/// Draws a visible signature's appearance before anything is signed.
///
/// `sign_prepare::preview` builds a one-page file holding exactly the revision
/// a signing would write for a rectangle of this size, and it is rendered here
/// the way a tile is, as PNG. The document the request arrived beside is not
/// read: it is the worker that is borrowed, for its PDFium and its sandbox ---
/// the app process never maps PDFium (`examples/backend_probe.rs`).
///
/// # Errors
///
/// What `sign_prepare::preview` refuses --- the refusal the signing itself
/// would give --- or a render that does not complete.
pub fn run_signature_preview(
    bindings: Bindings,
    at: u64,
    visible: &crate::sign_prepare::Visible,
) -> Result<crate::sign_prepare::Preview, String> {
    let bytes = crate::sign_prepare::preview(at, visible)?;
    let document = OpenDocument::open_owned(bindings, bytes.into(), None).map_err(|refusal| {
        said!(
            "the preview could not be drawn: {reason}",
            reason = refusal.reason
        )
    })?;
    let (scale, width, height) = {
        let page = document.page(0)?;
        let scale = crate::sign_prepare::PREVIEW_SCALE
            * (crate::sign_prepare::PREVIEW_RASTER_SIDE / page.width_pt().max(page.height_pt()))
                .min(1.0);
        (
            scale,
            (page.width_pt() * scale).round().max(1.0) as u16,
            (page.height_pt() * scale).round().max(1.0) as u16,
        )
    };
    let request = TileRequest {
        annotations: true,
        printing: false,
        rid: 0,
        doc: 0,
        page: 0,
        scale,
        turns: 0,
        invert: false,
        x: 0,
        y: 0,
        width,
        height,
        format: TileFormat::Png,
        crop: None,
    };
    match render_tile(bindings, &document, &request, &CancelToken::new())? {
        TileOutcome::Rendered(tile) => Ok(crate::sign_prepare::Preview {
            png: tile.bytes,
            width: u32::from(width),
            height: u32::from(height),
        }),
        TileOutcome::Abandoned => Err(said!("the preview was cancelled")),
    }
}

/// Rewrites the mapped document under a plan, on the render thread.
///
/// The whole-document counterpart of [`run_append`]. What comes back is the
/// serialised file, which the caller writes down the worker's output channel
/// rather than into a reply --- see `worker_proto::Request::Rewrite`.
pub(crate) fn run_rewrite(
    document: &OpenDocument,
    plan: &edits::Plan,
    job: save::Job,
    inputs: Option<save::Inputs<'_>>,
) -> Result<Vec<u8>, save::Refusal> {
    // The image-only path renders every output page through this document's
    // own PDFium, which has no page of another file to render; it refuses a
    // plan that places one before anything is drawn.
    if let save::Job::RasterRedact { fill } = job {
        raster_redact::rewrite(document, plan, fill)
    } else {
        document.graph().rewrite(plan, job, inputs)
    }
}

/// Merges the mapped document with the handed-over files on the render thread.
///
/// [`run_rewrite`]'s widest counterpart --- see
/// `crate::worker_proto::Request::Merge`.
pub(crate) fn run_merge(
    document: &OpenDocument,
    plan: &edits::Plan,
    inputs: save::Inputs<'_>,
) -> Result<(Vec<u8>, u32), save::Refusal> {
    document.graph().merge(plan, inputs)
}

/// Builds a print job for a page range on the render thread.
///
/// [`run_rewrite`]'s counterpart for the route that carries no plan --- see
/// `crate::worker_proto::Request::PrintRange`.
pub(crate) fn run_print_range(
    document: &OpenDocument,
    job: &print::Job,
) -> Result<Vec<u8>, String> {
    document.graph().print_range(job)
}

/// Re-reads the mapped document with `lopdf` and counts its pages.
///
/// The counterpart of [`run_append`] on the verification side --- see
/// `worker_proto::Request::Reread` for why the check belongs here and why it is
/// `lopdf` rather than the PDFium already holding this file open.
///
/// Deliberately **not** cached, where the read-only facts above are: the whole
/// question is what is in the file *now*, and a worker answering it is spawned
/// for that one answer and dropped.
pub(crate) fn run_reread(document: &OpenDocument) -> Result<usize, String> {
    document.graph().reread_pages()
}

/// Scans the mapped file for a redaction's needles, on the render thread.
///
/// [`run_reread`]'s companion, and the same shape: a worker spawned for the
/// check holds the file that was just written, and what comes back is a verdict
/// rather than the bytes it was read from. See
/// `crate::worker_proto::Request::Verify`.
pub(crate) fn run_verify(
    document: &OpenDocument,
    needles: &[String],
) -> Result<verify::Report, String> {
    document.graph().verify(needles)
}

/// Reads a document's links on the render thread.
///
/// Cached inside [`crate::docgraph::DocumentGraph`] like the comments are, so the `lopdf` parse
/// happens once per open document however often it is asked for --- which
/// matters more here, because a re-open after a rotation would otherwise repeat
/// it on a document that has not changed.
pub(crate) fn run_links(document: &OpenDocument) -> Result<Links, String> {
    document.graph().links(document.page_count() as usize)
}

/// Reads the document's font dictionaries on the render thread.
///
/// Cached inside [`crate::docgraph::DocumentGraph`], so the `lopdf` parse this costs happens at most
/// once per open document however often a reader searches.
pub(crate) fn run_mapping(document: &OpenDocument) -> Vec<PageMapping> {
    document
        .graph()
        .mapping(document.page_count() as usize)
        .to_vec()
}

/// Reads what a document says about itself, on the render thread.
///
/// Cached inside [`crate::docgraph::DocumentGraph`] like the comments and the links are, so a
/// reader who opens the properties dialog twice pays for the `lopdf` parse once.
pub(crate) fn run_properties(document: &OpenDocument) -> Result<Properties, String> {
    document.graph().properties(document.page_count())
}

/// Works out what a smaller copy would come to, on the render thread.
///
/// From the graph's one `lopdf` parse, which is the file as it was opened: an
/// edit not yet saved is not in it.
///
/// When a picture changes, the page that draws the most reduced one is drawn
/// from this document and from the copy, and the part where the two differ
/// most is the estimate's sample. A sample that cannot be made is left out;
/// the size is the answer either way.
pub(crate) fn run_shrink(
    bindings: Bindings,
    document: &OpenDocument,
    compress: crate::compress::Compress,
    count_only: bool,
) -> Result<crate::compress::Estimate, String> {
    if count_only {
        return Ok(crate::compress::picture_count(document.graph().parsed()?));
    }
    let estimated = document.graph().shrink(compress)?;
    let mut estimate = estimated.estimate;
    if !estimated.preview_pages.is_empty() {
        if let Ok(copy) = OpenDocument::open_owned(bindings, estimated.bytes.into(), None) {
            estimate.sample = estimated
                .preview_pages
                .into_iter()
                .find_map(|focus| page_sample(bindings, document, &copy, focus).ok().flatten());
        }
    }
    Ok(estimate)
}

/// Draws one page and reads the codes on it: [`crate::codes`].
///
/// Drawn with annotations, because a code can be a stamp or a widget's
/// appearance, and at [`crate::codes::scale_for`]. The pixels never leave the
/// worker; only the decoded strings do.
pub(crate) fn run_codes(
    bindings: Bindings,
    document: &OpenDocument,
    page: u32,
) -> Result<crate::codes::Page2dCodes, String> {
    let (request, _) = sample_request(
        document,
        page,
        crate::codes::PAGE_SIDE,
        crate::codes::MAX_SCALE,
    )?;
    let (width, height) = (request.width, request.height);
    let pixels = match render_tile(bindings, document, &request, &CancelToken::default())? {
        TileOutcome::Rendered(tile) => tile.bytes,
        TileOutcome::Abandoned => return Err(said!("the drawing was abandoned")),
    };
    crate::codes::read(
        crate::codes::luma_of_rgba(&pixels),
        u32::from(width),
        u32::from(height),
    )
}

/// A bounded whole-page raster and its magnification in pixels per physical point.
fn sample_request(
    document: &OpenDocument,
    page: u32,
    side: f32,
    density: f32,
) -> Result<(TileRequest, f32), String> {
    let unit = document.page_units(&[page])?[0];
    let raw = document.page(page)?;
    let (width, height) = (raw.width_pt(), raw.height_pt());
    let (width, height, scale) = sample_geometry(width, height, unit, side, density);
    Ok((
        TileRequest {
            annotations: true,
            printing: false,
            rid: 0,
            doc: 0,
            page,
            scale: scale * unit,
            turns: 0,
            invert: false,
            x: 0,
            y: 0,
            width,
            height,
            format: TileFormat::Raw,
            crop: None,
        },
        scale,
    ))
}

pub(crate) fn physical_raster_scale(width: f32, height: f32, side: f32, density: f32) -> f32 {
    density.min(side / width.max(height).max(1.0))
}

fn sample_geometry(width: f32, height: f32, unit: f32, side: f32, density: f32) -> (u16, u16, f32) {
    let width = width * unit;
    let height = height * unit;
    let scale = physical_raster_scale(width, height, side, density);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pixels = |points: f32| (points * scale).floor().clamp(1.0, side) as u16;
    (pixels(width), pixels(height), scale)
}

/// The most pixels a page is drawn at, on its longer side, for a sample.
const SAMPLE_PAGE_SIDE: f32 = 3000.0;

/// One page of `document` and of the copy in `bytes`, drawn alike, and the
/// part where they differ most.
fn page_sample(
    bindings: Bindings,
    document: &OpenDocument,
    copy: &OpenDocument,
    focus: crate::compress::Focus,
) -> Result<Option<crate::compress::Sample>, String> {
    let (request, scale) = sample_request(
        document,
        focus.page,
        SAMPLE_PAGE_SIDE,
        crate::compress::SAMPLE_ZOOM,
    )?;
    let (width, height) = (request.width, request.height);
    let drawn = |of: &OpenDocument| -> Result<Vec<u8>, String> {
        match render_tile(bindings, of, &request, &CancelToken::default())? {
            TileOutcome::Rendered(tile) => Ok(tile.bytes),
            TileOutcome::Abandoned => Err(said!("the drawing was abandoned")),
        }
    };
    let (before, after) = (drawn(document)?, drawn(copy)?);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let zoom_percent = (scale * 100.0).round() as u32;
    Ok(crate::compress::Sample::of_page(
        &before,
        &after,
        u32::from(width),
        u32::from(height),
        focus,
        zoom_percent,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn whole_page_samples_use_physical_points_for_dimensions_and_zoom() {
        for (side, density) in [
            (crate::codes::PAGE_SIDE, crate::codes::MAX_SCALE),
            (super::SAMPLE_PAGE_SIDE, crate::compress::SAMPLE_ZOOM),
        ] {
            let normal = super::sample_geometry(400., 600., 1., side, density);
            assert_eq!(
                normal,
                super::sample_geometry(200., 300., 2., side, density)
            );
            assert_eq!(normal.2, density);
            assert_eq!(
                f32::from(super::sample_geometry(2000., 4000., 3., side, density).1),
                side
            );
        }
    }

    use super::{crop_from_display, packed, place_crop, search_run, weight_of, Backend};
    use crate::search::{Options, Prepared};
    use std::sync::Arc;

    /// A page whose characters are `text`.
    fn codes(text: &str) -> Arc<Vec<u32>> {
        Arc::new(text.chars().map(|ch| ch as u32).collect())
    }

    /// Neither option, which is the search a reader who has opened nothing gets.
    const PLAIN: Options = Options {
        match_case: false,
        whole_word: false,
        regex: false,
        bounds: None,
    };

    #[test]
    fn search_recovery_renders_scaled_pixels_even_if_native_text_is_unreadable() {
        use super::{CropGeometry, Job, RenderService, Tile, TileFormat, TileOutcome};

        let (tx, rx) = std::sync::mpsc::channel();
        let service = RenderService {
            views: Default::default(),
            tx: Arc::new(tx),
            queue: Default::default(),
            workers: None,
            backend: Backend::Worker,
        };
        let responder = std::thread::spawn(move || {
            for job in rx {
                match job {
                    Job::Text { reply, .. } => reply(Err("native text is unreadable".into())),
                    Job::Geometry { reply, .. } => reply(Ok(CropGeometry {
                        width_pt: 100.,
                        height_pt: 150.,
                        left: 0.,
                        top: 0.,
                    })),
                    Job::PageUnits { reply, .. } => reply(Ok(vec![4.])),
                    Job::Tile { request, reply } => {
                        assert_eq!((request.width, request.height), (1667, 2500));
                        assert_eq!(request.scale, crate::ocr_layer::WANTED_SCALE * 4.);
                        // Stop at the OCR input-size check, before a platform engine is needed.
                        reply(Ok(TileOutcome::Rendered(Tile {
                            bytes: vec![],
                            width: request.width,
                            height: request.height,
                            format: TileFormat::Raw,
                            render_us: 0,
                            encode_us: 0,
                        })));
                    }
                    _ => panic!("unexpected recovery request"),
                }
            }
        });

        let (answer, native) = std::sync::mpsc::channel();
        service.text(1, 0, None, Box::new(move |r| answer.send(r).unwrap()));
        assert_eq!(
            native.recv().unwrap().unwrap_err(),
            "native text is unreadable"
        );
        let recovered = crate::commands::ocr::recognise_one(&service, 1, 0, None);
        assert_eq!(
            recovered.unwrap_err(),
            "The page was rendered at the wrong size."
        );
        drop(service);
        responder.join().unwrap();
    }

    /// A backend that never started answers every job with its reason, and an
    /// open as not locked.
    ///
    /// Three jobs: `Open`, whose refusal is the one reply of another type, and
    /// the last two the list names. Each reply reports through a channel,
    /// read with a bound, so a job left unanswered is a failure and not a hang.
    #[test]
    fn a_backend_that_never_started_answers_every_job_with_its_reason() {
        use std::sync::mpsc::channel;
        use std::time::Duration;

        let (jobs, rx) = channel::<super::Job>();
        let (said, heard) = channel::<String>();
        let (to, from) = (said.clone(), said.clone());
        jobs.send(super::Job::Open {
            path: "never.pdf".into(),
            file: None,
            lazy_geometry: false,
            password: None,
            reply: Box::new(move |r| {
                let refusal = r.map(|_| ()).expect_err("an open is refused");
                let _ = to.send(format!("open {} {}", refusal.reason, refusal.locked));
            }),
        })
        .expect("queued");
        jobs.send(super::Job::Close {
            doc: 0,
            reply: Box::new(move |r| {
                let _ = from.send(format!("close {}", r.expect_err("a close is refused")));
            }),
        })
        .expect("queued");
        jobs.send(super::Job::ReleaseAll {
            reply: Box::new(move |r| {
                let _ = said.send(format!("all {}", r.expect_err("refused")));
            }),
        })
        .expect("queued");
        drop(jobs);
        super::drain(rx, "no engine");

        let answers: Vec<String> = (0..3)
            .map(|_| {
                heard
                    .recv_timeout(Duration::from_secs(5))
                    .expect("a job was not answered")
            })
            .collect();
        assert_eq!(
            answers,
            ["open no engine false", "close no engine", "all no engine"]
        );
    }

    /// A run answers every page it was given, in the order it was given them.
    #[test]
    fn a_run_answers_the_pages_it_was_asked_about() {
        let prepared = Prepared::new("raster", PLAIN).expect("a literal query compiles");
        let pages = [4u32, 5, 6];
        let answers = search_run(&prepared, &pages, None, 1 << 20, |page| match page {
            5 => Ok(codes("a raster and a raster")),
            _ => Ok(codes("nothing here")),
        })
        .expect("the first page extracts");

        assert_eq!(
            answers.iter().map(|a| a.page).collect::<Vec<_>>(),
            vec![4, 5, 6],
            "a run has to answer in walk order --- the caller continues from the \
             last page it was given an answer for"
        );
        assert_eq!(answers[1].matches.len(), 2);
        assert!(answers[0].matches.is_empty() && answers[2].matches.is_empty());
    }

    /// A phrase across a break is found inside a run, without a second request.
    ///
    /// The whole reason a run may not be a subset: the chain is what finds the
    /// hit, and a hole in the middle of one breaks it silently --- the phrase
    /// simply stops being found, which reads as the document not containing it.
    #[test]
    fn a_run_carries_the_tail_from_one_page_to_the_next() {
        let prepared = Prepared::new("raster appearance", PLAIN).expect("compiles");
        let pages = [1u32, 2];
        let answers = search_run(&prepared, &pages, None, 1 << 20, |page| match page {
            1 => Ok(codes("the last word is raster")),
            _ => Ok(codes("appearance begins this page")),
        })
        .expect("extracts");

        let across: Vec<_> = answers
            .iter()
            .flat_map(|a| a.matches.iter())
            .filter(|m| m.end_page.is_some())
            .collect();
        assert_eq!(
            across.len(),
            1,
            "the phrase spans the break between the two pages of the run"
        );
        assert_eq!(across[0].page, 1);
        assert_eq!(across[0].end_page, Some(2));
    }

    /// Two pages that are not neighbours get no carry between them.
    ///
    /// The control for the test above, and the direction that invents hits
    /// rather than losing them: an unscoped scan wraps, so the page after the
    /// last is the first, and stitching those two together would report a
    /// phrase spanning the end of the document. A scoped scan can list any two
    /// pages at all.
    #[test]
    fn a_run_does_not_carry_across_pages_that_are_not_neighbours() {
        let prepared = Prepared::new("raster appearance", PLAIN).expect("compiles");
        let pages = [1u32, 9];
        let answers = search_run(&prepared, &pages, None, 1 << 20, |page| match page {
            1 => Ok(codes("the last word is raster")),
            _ => Ok(codes("appearance begins this page")),
        })
        .expect("extracts");

        assert!(
            answers
                .iter()
                .all(|a| a.matches.iter().all(|m| m.end_page.is_none())),
            "pages 1 and 9 do not touch, so nothing may be found across the gap"
        );
    }

    /// A run stops when its answers reach the budget, and says so by length.
    ///
    /// A reply is read under a bound and a stream left mid-line kills the
    /// worker, so a document with a hit on every line must shorten the run
    /// rather than overrun it. The caller reads how many pages came back.
    #[test]
    fn a_run_stops_at_the_budget_rather_than_answering_every_page() {
        let prepared = Prepared::new("a", PLAIN).expect("compiles");
        let dense = codes(&"a ".repeat(200));
        let pages: Vec<u32> = (0..40).collect();
        let answers = search_run(&prepared, &pages, None, 4_000, |_| Ok(Arc::clone(&dense)))
            .expect("extracts");

        assert!(
            answers.len() < pages.len(),
            "40 pages of 200 hits each cannot fit in a 4,000-byte budget"
        );
        assert!(
            !answers.is_empty(),
            "and it has to answer at least one page"
        );
        assert_eq!(
            answers.iter().map(|a| a.page).collect::<Vec<_>>(),
            (0..answers.len() as u32).collect::<Vec<_>>(),
            "what comes back is a prefix, so the caller can continue from its end"
        );

        // The control: the same run under a budget nothing can reach answers
        // every page. Without it "it stopped early" is equally satisfied by a
        // walk that always stops early.
        let all = search_run(&prepared, &pages, None, usize::MAX, |_| {
            Ok(Arc::clone(&dense))
        })
        .expect("extracts");
        assert_eq!(all.len(), pages.len());
    }

    /// A page that will not extract ends the run and keeps what came before it.
    #[test]
    fn a_damaged_page_ends_a_run_rather_than_losing_it() {
        let prepared = Prepared::new("raster", PLAIN).expect("compiles");
        let pages = [0u32, 1, 2];
        let answers = search_run(&prepared, &pages, None, 1 << 20, |page| {
            if page == 1 {
                Err("that page will not load".into())
            } else {
                Ok(codes("a raster"))
            }
        })
        .expect("the first page extracts");
        assert_eq!(answers.len(), 1, "the run ends at the page that failed");
        assert_eq!(answers[0].matches.len(), 1, "and page 0's hit is kept");
    }

    /// The first page failing is reported, not answered with nothing.
    ///
    /// The other direction, and it is the one that matters: an empty answer
    /// reads as a page with no hits, which is the reassuring branch and would
    /// hide a document that cannot be read at all.
    #[test]
    fn a_run_whose_first_page_fails_is_a_failure() {
        let prepared = Prepared::new("raster", PLAIN).expect("compiles");
        let answered = search_run(&prepared, &[7u32], None, 1 << 20, |_| {
            Err("that page will not load".into())
        });
        assert_eq!(answered.err().as_deref(), Some("that page will not load"));
    }

    /// A query compiled once answers exactly what compiling it per page did.
    ///
    /// The scan built a `Folded` needle and, on the regex path, a whole
    /// automaton for every page --- 775 of each on the dense corpus, for one
    /// query. This is the byte-identity check that the reuse changed no answer:
    /// both options, both query kinds, over pages that hit and pages that do
    /// not.
    #[test]
    fn a_query_compiled_once_answers_what_compiling_it_per_page_did() {
        let pages = [
            codes("a raster appearance and a Raster"),
            codes("nothing of interest here"),
            codes("RASTER, raster, rasterise"),
        ];
        for (query, options) in [
            ("raster", PLAIN),
            (
                "raster",
                Options {
                    match_case: true,
                    ..PLAIN
                },
            ),
            (
                "raster",
                Options {
                    whole_word: true,
                    ..PLAIN
                },
            ),
            (
                "rast(er|erise)",
                Options {
                    regex: true,
                    ..PLAIN
                },
            ),
        ] {
            let prepared = Prepared::new(query, options).expect("compiles");
            for (index, page) in pages.iter().enumerate() {
                let once = prepared.search_page(page, index as u32, None);
                let each = crate::search::search_codes(page, index as u32, query, options, None);
                assert_eq!(
                    serde_json::to_string(&once).expect("serialises"),
                    serde_json::to_string(&each).expect("serialises"),
                    "{query:?} with {options:?} on page {index} answered differently \
                     when the query was compiled once"
                );
            }
        }
    }

    /// Packing hands back the first page with the rest inside it.
    #[test]
    fn packing_a_run_keeps_the_first_page_at_the_top() {
        let prepared = Prepared::new("raster", PLAIN).expect("compiles");
        let answers = search_run(&prepared, &[3u32, 4, 5], None, 1 << 20, |_| {
            Ok(codes("a raster"))
        })
        .expect("extracts");
        let packed = packed(answers).expect("three pages were answered");
        assert_eq!(packed.page, 3);
        assert_eq!(
            packed.more.iter().map(|a| a.page).collect::<Vec<_>>(),
            vec![4, 5]
        );
        assert!(
            packed.more.iter().all(|a| a.more.is_empty()),
            "never nested more than one deep, which is what the caller reads"
        );
    }

    /// Packing nothing is a failure rather than a page with no hits.
    #[test]
    fn packing_no_pages_at_all_is_refused() {
        assert!(packed(Vec::new()).is_err());
    }

    /// A single-page reply carries no `more`, and serialises without the field.
    ///
    /// The compatibility claim, asserted rather than stated: every caller
    /// written before runs existed reads this JSON.
    #[test]
    fn a_single_page_answer_carries_no_run_field() {
        let answer = crate::search::search_codes(&codes("a raster"), 2, "raster", PLAIN, None);
        let json = serde_json::to_string(&answer).expect("serialises");
        assert!(
            !json.contains("more"),
            "a single-page reply must be byte-identical to what it was: {json}"
        );
    }

    /// The weight of an answer grows with what it carries.
    ///
    /// Not a claim about accuracy --- see [`weight_of`], which is an estimate ---
    /// but the property the budget rests on: a page with more hits, or longer
    /// ones, may never weigh less.
    #[test]
    fn a_heavier_answer_weighs_more() {
        let prepared = Prepared::new("a", PLAIN).expect("compiles");
        let one = prepared.search_page(&codes("a"), 0, None);
        let many = prepared.search_page(&codes(&"a ".repeat(50)), 0, None);
        assert!(
            weight_of(&many) > weight_of(&one),
            "fifty hits have to weigh more than one: {} against {}",
            weight_of(&many),
            weight_of(&one)
        );
    }

    /// The file's own box, deliberately not at the origin.
    ///
    /// A `/CropBox` starting at `(0, 0)` makes the subtraction in
    /// [`place_crop`] a no-op, so every test using one would pass with that
    /// term deleted --- which is the "property that holds by construction"
    /// trap. A4 offset by 12 by 20 is the smallest thing that is not a no-op.
    const FILE_BOX: [f32; 4] = [12.0, 20.0, 607.0, 862.0];
    const FILE_W: f32 = 595.0;
    const FILE_H: f32 = 842.0;

    /// A drag maps back to the crop box that would place it there, at every turn.
    ///
    /// **The two directions carry separate rotation tables**, so this is a real
    /// comparison and not a tautology: [`place_crop`] goes through
    /// `text::to_device` and [`crop_from_display`] through `text::from_device`,
    /// and `docs/TRAPS.md` records two such tables disagreeing at every turn but
    /// zero. All four turns, because a wrong arm for one of them is exactly the
    /// defect that shipped in the outline resolver and in the print rotation.
    #[test]
    fn a_dragged_rectangle_maps_back_to_the_crop_that_produced_it() {
        let want = [80.0_f32, 140.0, 400.0, 700.0];
        for turns in 0..4_u8 {
            let (w, h) = if turns % 2 == 0 {
                (FILE_W, FILE_H)
            } else {
                (FILE_H, FILE_W)
            };
            let placed = place_crop(turns, w, h, FILE_BOX, want);
            let back = crop_from_display(turns, w, h, FILE_BOX, placed);
            for (index, (got, expected)) in back.iter().zip(want.iter()).enumerate() {
                assert!(
                    (got - expected).abs() < 0.01,
                    "turn {turns} corner {index}: {got} != {expected}",
                );
            }
        }
    }

    /// A drag off the page edge crops to the edge rather than past it.
    ///
    /// The drag's own clamp bounds it to the **cropped** page the reader can
    /// see, which on an already-cropped page is a strictly smaller rectangle
    /// than the file's box --- so this bound is the only one that can say the
    /// result is a subset of the paper. Asserted on both axes and in both
    /// directions, because a clamp written with one `max` and one `min` passes
    /// a test that only pushes one way.
    #[test]
    fn a_crop_dragged_off_the_paper_stops_at_the_paper() {
        let past = crop_from_display(
            0,
            FILE_W,
            FILE_H,
            FILE_BOX,
            [-500.0, -500.0, 4000.0, 4000.0],
        );
        assert_eq!(past, FILE_BOX);
    }

    /// The file box's corner is carried, so a crop is in absolute coordinates.
    ///
    /// Dragging the whole visible page must name the file's own box back, and on
    /// a box that does not start at the origin that is only true if the offset
    /// survives the trip.
    ///
    /// **This is what the round trip above structurally cannot see.** A round
    /// trip is a composition, so it is blind to any error the two directions
    /// make *symmetrically* --- measured, not assumed: deleting the file-box
    /// term from both `place_crop` and [`crop_from_display`] leaves it green and
    /// reddens only this. A one-sided deletion reddens both, which is the case
    /// that misled the first draft of this comment.
    #[test]
    fn a_crop_is_measured_from_the_page_and_not_from_the_origin() {
        let whole = crop_from_display(0, FILE_W, FILE_H, FILE_BOX, [0.0, 0.0, FILE_W, FILE_H]);
        assert_eq!(whole, FILE_BOX);
    }

    /// An unset backend is a worker, on every platform that compiles.
    ///
    /// Stated as a constant rather than derived: sharing a predicate with
    /// `default_here` would make this a check deriving its expectation from the
    /// thing it tests. Until 2026-10-15 both named the platform list, and this
    /// one caught the Windows flip by still saying macOS alone had a boundary.
    #[test]
    fn an_unset_backend_is_the_platform_default() {
        assert_eq!(Backend::parse(None), Ok(Backend::Worker));
    }

    /// The uncontained default leaves a trace, and the contained one does not.
    ///
    /// Both halves are asserted on both platforms, from the same run, because
    /// either alone passes with the code wrong: a mark recorded unconditionally
    /// satisfies "it is marked", and one never recorded satisfies "it is not
    /// marked where a sandbox exists". Only the pair pins the *condition*.
    ///
    /// It reads the real timeline rather than a return value, which is the point
    /// --- the defect being fixed was that nothing observable said an uncontained
    /// parse had happened, so asserting anything other than the observable would
    /// re-create it.
    ///
    /// **Stated as an equivalence rather than per platform.** It used to name
    /// macOS, which made it a second place the platform list had to be kept
    /// current, and it duly went red on the Windows flip for a reason that had
    /// nothing to do with what it asserts. The invariant does not mention a
    /// platform at all: the mark is on the timeline exactly when the default is
    /// the uncontained one.
    ///
    /// **What it can catch now depends on the platform, and only one half is
    /// live here.** Measured rather than assumed, against the two mutations the
    /// note above names. A mark recorded *unconditionally* fails it, on any
    /// platform. A mark *never* recorded does not --- since both macOS and
    /// Windows now default to a worker, the branch that would record it is never
    /// executed, so its contents cannot be wrong in a way anything observes. The
    /// check has not weakened; its precondition has stopped occurring, which is a
    /// different thing and the reason it is written down rather than left to be
    /// rediscovered on the platform where the branch comes back.
    ///
    /// **The announcement moved out of `default_here` and into `from_env`**, so
    /// this drives `from_env` --- the entry point the application uses and the
    /// only one that announces. Reading the timeline after calling `parse`
    /// would now assert nothing at all, which is the quiet way this test could
    /// have stopped meaning anything.
    ///
    /// **The asked-for route is asserted here rather than in a test of its
    /// own**, and that is not tidiness. The mark is process-global and `cargo
    /// test` runs this binary's tests on several threads, so a second test that
    /// announced would race this one: whichever ran first would decide what the
    /// other read, and the pair would pass or fail on the harness's scheduling.
    /// One test, in a defined order --- observe the default, then announce ---
    /// is the only version of this that means the same thing every run.
    #[test]
    fn the_uncontained_backend_says_so_by_either_route_and_the_contained_one_does_not() {
        // No `TPDF_BACKEND` in the test environment, so this is the default
        // path. Asserted rather than assumed: a variable set by the harness
        // would make the comparison below one between two other things.
        assert!(
            std::env::var("TPDF_BACKEND").is_err(),
            "this test is about the default, so nothing may have asked"
        );
        let uncontained = |marks: &[(String, f64)]| {
            marks
                .iter()
                .filter(|(name, _)| name == super::UNSANDBOXED_MARK)
                .count()
        };

        assert_eq!(Backend::from_env(), Ok(Backend::default_here()));
        assert_eq!(
            uncontained(&crate::startup::timeline()) > 0,
            Backend::default_here() == Backend::InProcess,
            "the uncontained mark and the uncontained default must agree"
        );

        // The route that used to be silent: on a platform that *has* a
        // boundary, asking for the uncontained backend by name turns it off,
        // and nothing inside the process said so. Every claim of the form "the
        // app process never maps the parser" is checked from outside by
        // `scripts/win_modules.py`; this left the inside with no record at all.
        super::announce_uncontained();
        assert_eq!(
            uncontained(&crate::startup::timeline()),
            1,
            "asking for it by name records the mark --- once, however many \
             services ask, so a benchmark holding several does not bury the \
             warning in copies of itself"
        );

        // What this cannot reach is the wiring in `from_env`, which is one
        // line, because driving it needs `TPDF_BACKEND` set and the variable is
        // read once per process. `mutate_rust.py` carries the mutation that
        // deletes that line, and it is what covers the join.
    }

    #[test]
    fn each_backend_can_be_asked_for_by_name() {
        // Both directions, because a parser that answered `Worker` to everything
        // would satisfy the default test above on this machine.
        assert_eq!(Backend::parse(Some("worker")), Ok(Backend::Worker));
        assert_eq!(Backend::parse(Some("in-process")), Ok(Backend::InProcess));
    }

    #[test]
    fn a_backend_that_is_not_a_backend_is_refused_rather_than_defaulted() {
        // The failure this is here for is silent: `in_process` for `in-process`
        // would fall back to the default, which on macOS is the *other* one ---
        // so a comparison between the two would be a worker against a worker,
        // reporting a perfect match for the wrong reason.
        for name in ["in_process", "inprocess", "workers", ""] {
            assert!(
                Backend::parse(Some(name)).is_err(),
                "{name:?} was accepted as a backend"
            );
        }
    }
}
