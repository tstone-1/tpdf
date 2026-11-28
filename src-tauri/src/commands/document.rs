//! Opening a document, closing it, and the geometry of its pages.
//!
//! Everything here is a question for `render::RenderService`, and every answer
//! comes back through the reply channel in [`super`]. The eager open lives here
//! too: it is the same open as [`open_document`]'s, started before the webview
//! can ask for it, and keeping the two in one file is what stops the second
//! drifting from the first.

use std::path::{Path, PathBuf};

use parking_lot::Mutex;

use tauri::Manager;

use super::{await_reply, reply_channel, ReplyRx};
use crate::render::{DocumentInfo, RenderService};
use crate::{edits, imports, progressive, recentdocs, render, startup, webopen};

/// Selects a local file in the platform file manager without opening its contents.
#[tauri::command]
pub async fn reveal_file(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() || !path.is_file() {
        return Err(said!("The file no longer exists at this location"));
    }
    reveal_local_file(&path)
}

/// Returns the existing tab path that names this file, including filesystem aliases.
#[tauri::command]
pub async fn matching_open_path(
    path: String,
    candidates: Vec<String>,
    for_output: Option<bool>,
) -> Result<Option<String>, String> {
    matching_file(Path::new(&path), candidates, for_output.unwrap_or(false))
        .map_err(|error| error.to_string())
}

fn matching_file(
    path: &Path,
    candidates: Vec<String>,
    for_output: bool,
) -> std::io::Result<Option<String>> {
    use std::io::{Error, ErrorKind};

    let identity = |path: &Path| match path.metadata() {
        Ok(meta) if meta.is_file() => match crate::fingerprint::FileId::at(path) {
            None if for_output => Err(Error::other("file identity unavailable")),
            id => Ok(id),
        },
        Err(error) if for_output && error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(None),
    };
    let Some(requested) = identity(path)? else {
        return Ok(None);
    };
    for candidate in candidates {
        if identity(Path::new(&candidate))? == Some(requested) {
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod file_match_tests {
    use super::matching_file;

    #[test]
    fn a_path_through_dot_dot_identifies_the_open_file() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let file = root.join("Cargo.toml");
        let candidates = vec![
            root.join("Cargo.lock").display().to_string(),
            file.display().to_string(),
        ];
        assert_eq!(
            matching_file(&root.join("src/../Cargo.toml"), candidates, true).unwrap(),
            Some(file.display().to_string())
        );
    }

    #[test]
    fn an_uncheckable_candidate_refuses_an_overwrite_but_allows_opening() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        // An embedded NUL cannot name a file on any supported system.
        let invalid = vec!["bad\0path".into()];
        assert!(matching_file(&file, invalid.clone(), true).is_err());
        assert!(matching_file(&file, invalid, false).unwrap().is_none());
    }
}

/// How many entries of a folder [`folder_pdfs`] reads before it stops.
const FOLDER_ENTRIES: usize = 10_000;

/// The PDF files in the folder `path` is in, as full paths, for the next and
/// previous file in the folder.
///
/// Names only: nothing is opened or read, so this runs in the app process as
/// the open dialog does. Bounded, because a folder can hold anything; a PDF
/// past the bound is not offered. The order is the frontend's (`folderorder.ts`),
/// which sorts as the file manager does.
#[tauri::command]
pub async fn folder_pdfs(path: String) -> Result<Vec<String>, String> {
    pdfs_beside(Path::new(&path))
}

fn pdfs_beside(path: &Path) -> Result<Vec<String>, String> {
    let folder = path
        .parent()
        .ok_or_else(|| said!("The document has no folder"))?;
    let entries =
        std::fs::read_dir(folder).map_err(|error| said!("Could not read the folder: {error}"))?;
    let mut found = Vec::new();
    for entry in entries.take(FOLDER_ENTRIES).flatten() {
        let candidate = entry.path();
        let pdf = candidate
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
        if pdf && candidate.is_file() {
            if let Some(text) = candidate.to_str() {
                found.push(text.to_owned());
            }
        }
    }
    Ok(found)
}

#[cfg(windows)]
fn reveal_local_file(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // Explorer parses /select and its quoted path as one argument. Rust's normal
    // argument quoting quotes that whole argument and opens Documents instead.
    let text = path
        .to_str()
        .ok_or_else(|| said!("The file path is not valid Unicode"))?;
    if text.contains(['"', '\0']) {
        return Err(said!("The file path is invalid"));
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{text}\""))
        .spawn()
        .map(|_| ())
        .map_err(|error| said!("Could not show the file in Explorer: {error}"))
}

#[cfg(target_os = "macos")]
fn reveal_local_file(path: &Path) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .status()
        .map_err(|error| said!("Could not show the file in Finder: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(said!("Finder could not show the file"))
    }
}

/// Asks the desktop's file manager to select the file, and opens its folder
/// where none answers.
///
/// `org.freedesktop.FileManager1.ShowItems` is the freedesktop call for this,
/// made through `gdbus` with every value its own argument and no shell. Thunar
/// installs a service file for it (seen in WSL); Nautilus, Nemo, Caja and
/// Dolphin implement it too, which was not tried. No call that selected a file
/// in a real window has been observed. A desktop with no such service, or no
/// `gdbus`, gets the folder through `xdg-open` instead: the file is then in
/// front of the reader without being selected. Until 2026-10-15 Linux answered
/// "supported on Windows and macOS", an arm meant for an unsupported platform
/// that had become Linux's code path.
#[cfg(target_os = "linux")]
fn reveal_local_file(path: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let uri = show_items_uri(path)?;
    let shown = Command::new("gdbus")
        .args(show_items_argv(&uri))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if shown.is_ok_and(|status| status.success()) {
        return Ok(());
    }
    let folder = path
        .parent()
        .ok_or_else(|| said!("The file is in no folder"))?;
    let mut child = Command::new("xdg-open")
        .arg(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            said!("No file manager answered, and the folder could not be opened: {error}")
        })?;
    // Reaped on a thread of its own: some desktops' `xdg-open` waits for the
    // window it opened, and the command must not.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// How long `gdbus` may wait for a file manager to answer, in seconds, before
/// the folder is opened instead. Not a guess at how long one takes: Thunar
/// activated for this call under Xvfb in WSL (2026-10-15) never answered, and
/// `gdbus` gave up after 57 s, cold and warm alike. A wait that long would read
/// as the command doing nothing.
#[cfg(target_os = "linux")]
const SHOW_ITEMS_TIMEOUT: &str = "5";

/// The `file://` URI of `path`, safe inside a single-quoted GVariant string.
///
/// `Url::from_file_path` percent-encodes a space, `%`, `#` and `?`, but leaves
/// `'` alone, and a quote in a file name would end the string `gdbus` parses
/// --- the call would fail, or name another file. `'` and `\` are the only two
/// characters that string treats specially, so both are percent-encoded too,
/// which every file manager decodes.
#[cfg(target_os = "linux")]
fn show_items_uri(path: &Path) -> Result<String, String> {
    let uri = tauri::Url::from_file_path(path)
        .map_err(|()| said!("The file path cannot be named as a URI"))?;
    Ok(String::from(uri).replace('\\', "%5C").replace('\'', "%27"))
}

/// `gdbus`'s arguments for `ShowItems` on one URI, with no startup id.
#[cfg(target_os = "linux")]
fn show_items_argv(uri: &str) -> Vec<String> {
    [
        "call",
        "--session",
        "--timeout",
        SHOW_ITEMS_TIMEOUT,
        "--dest",
        "org.freedesktop.FileManager1",
        "--object-path",
        "/org/freedesktop/FileManager1",
        "--method",
        "org.freedesktop.FileManager1.ShowItems",
    ]
    .into_iter()
    .map(String::from)
    .chain([format!("['{uri}']"), "''".to_string()])
    .collect()
}

#[cfg(all(test, target_os = "linux"))]
mod reveal_tests {
    use super::{show_items_argv, show_items_uri};
    use std::path::Path;

    /// The whole Linux path against a real desktop: the file manager answers
    /// and selects the file, or the folder opens. Ignored because it needs a
    /// session bus with a file manager on it, which no test machine has; run
    /// by hand with `TPDF_REVEAL=<file> cargo test --lib -- --ignored
    /// reveal_tests::`. First run 2026-10-15 in WSLg with Nautilus.
    #[test]
    #[ignore = "needs a desktop session; TPDF_REVEAL names the file"]
    fn a_real_file_is_shown_by_the_desktops_file_manager() {
        let path = std::env::var("TPDF_REVEAL").expect("TPDF_REVEAL names a file");
        super::reveal_local_file(Path::new(&path)).expect("shown");
    }

    #[test]
    fn a_file_name_with_quotes_and_specials_cannot_leave_the_uri_string() {
        let uri = show_items_uri(Path::new("/tmp/it's a \\ \"report\" #1 50%?.pdf"))
            .expect("an absolute path");
        assert!(uri.starts_with("file:///tmp/"), "{uri}");
        // The two characters that end or escape a single-quoted GVariant string.
        assert!(!uri.contains('\'') && !uri.contains('\\'), "{uri}");
        assert!(uri.contains("it%27s") && uri.contains("%5C"), "{uri}");
        // And the ones a URI itself must not carry bare.
        assert!(
            !uri.contains(' ') && !uri.contains('"') && !uri.contains('#'),
            "{uri}"
        );
        assert!(uri.ends_with("50%25%3F.pdf"), "{uri}");
    }

    #[test]
    fn show_items_is_one_array_of_one_uri_and_an_empty_startup_id() {
        let argv = show_items_argv("file:///tmp/a%27b.pdf");
        assert_eq!(argv[0], "call");
        assert!(argv
            .windows(2)
            .any(|w| w == ["--dest", "org.freedesktop.FileManager1"]));
        assert!(argv
            .windows(2)
            .any(|w| w == ["--method", "org.freedesktop.FileManager1.ShowItems"]));
        assert!(argv
            .windows(2)
            .any(|w| w == ["--timeout", super::SHOW_ITEMS_TIMEOUT]));
        assert_eq!(argv[argv.len() - 2], "['file:///tmp/a%27b.pdf']");
        assert_eq!(argv[argv.len() - 1], "''");
    }
}

/// A document open that was started before the webview asked for it.
///
/// The path is known at launch --- from a file association, an argument, or
/// `TPDF_STARTUP` here --- and the shell then spends ~95 ms booting a webview
/// that cannot ask for anything. The open can run inside that interval instead
/// of after it. Holding the receiver rather than the result means the frontend
/// blocks only if it beat the render service to the finish.
///
/// The path is kept beside the receiver because this is a *speculative* answer:
/// it is the document one particular path resolved to, and handing it back to
/// whoever asks next would answer a request for file B with file A --- silently,
/// with the right page count for the wrong document. Nothing in the shipped app
/// can ask for a second path first, since the frontend opens what
/// `startup_path()` gave it; that is a precondition of the spike wiring rather
/// than a property of the command, so it is checked rather than relied on.
pub(crate) struct EagerOpen {
    /// What was opened, to be compared against what is asked for.
    pub(crate) path: PathBuf,
    /// The pending result, taken by the first matching request.
    pending: Mutex<Option<Opening>>,
}

struct Opening {
    reply: ReplyRx<DocumentInfo, progressive::Refusal>,
    fingerprint: Option<crate::fingerprint::Opened>,
}

/// Whether page geometry should be collected lazily rather than up front.
///
/// Lazy is the default, and it is the reason the Phase 0 startup criterion is
/// met: enumerating every page of the 775-page corpus costs 86 ms on the
/// critical path to buy a scrollbar exactness the scroller estimates anyway
/// (docs/PLAN.md §4). `TPDF_EAGER_GEOMETRY` restores the walk, so the variant
/// that measurement compared against is still reachable.
pub(crate) fn lazy_geometry() -> bool {
    std::env::var_os("TPDF_EAGER_GEOMETRY").is_none()
}

/// Opens a document and returns its page geometry.
///
/// Collects an eager open if one is outstanding, which is why this takes the
/// app handle: the pending receiver is managed state that only exists in that
/// variant.
///
/// `password` is what the reader typed after a previous call came back with
/// [`progressive::Refusal::locked`] set. It is a parameter rather than a second
/// command because opening a locked document and opening any other document
/// differ in one argument, and giving them separate entry points would give the
/// pool two ways to acquire a document to keep in step.
///
/// The refusal is structured for one reason: a locked document is not a damaged
/// one, and the frontend has to be able to ask rather than apologise.
#[tauri::command]
pub async fn open_document(
    app: tauri::AppHandle,
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, edits::Edits>,
    path: String,
    password: Option<String>,
) -> Result<DocumentInfo, progressive::Refusal> {
    let wanted = PathBuf::from(&path);
    // The receiver comes out of the lock before anything is awaited, and it has
    // to: the guard is not `Send`, so holding one across the wait below would
    // not compile.
    let eager = app
        .try_state::<EagerOpen>()
        // Only for the path it was started on. A mismatch falls through to an
        // ordinary open and leaves the eager result where it is: it costs the
        // head start, which is what a speculative optimisation is allowed to
        // lose, rather than returning the wrong document.
        .filter(|eager| eager.path == wanted)
        // And never when a password is being offered. The eager open was started
        // before anyone could type one, so its result is the locked refusal that
        // *prompted* this call --- collecting it here would answer the reader's
        // password with the failure that asked for it, forever.
        .filter(|_| password.is_none())
        .and_then(|eager| eager.pending.lock().take());
    // Both branches end at the same place on purpose. The edit model has to be
    // started for the document that was actually opened, and the eager path
    // returns a `DocumentInfo` produced before this call existed --- registering
    // it in only one of the two would leave a reader who opened a file the fast
    // way with no model and no error, which reads as "rotate does nothing".
    let opening = if let Some(opening) = eager {
        startup::mark("eager open collected");
        opening
    } else {
        begin_open(&service, wanted, password)
    };
    let info = await_reply("open_document", opening.reply).await?;
    let pages = u32::try_from(info.page_count).map_err(|_| {
        said!(
            "a document of {count} pages is past what tpdf can edit",
            count = info.page_count
        )
    })?;
    // The handle, not the fingerprint: `edits` starts the hash on a thread and
    // the open does not wait for it. That is a measurement rather than caution ---
    // 452 ms cold for the 337 MB scan fixture, against a 300 ms cold-start
    // priority --- and the wait is moved to `Edits::plan`, which only a save or a
    // print reaches and which is about to read the whole file regardless.
    //
    // A hash that cannot be taken is recorded as "none" rather than as an error.
    // The document opens and can be read; what it cannot do is be saved over,
    // because a save with no fingerprint is refused. Fail closed, and lose the
    // smaller thing: Save a copy still works, and the original is not at risk.
    edits.open(info.id, pages, opening.fingerprint);

    // After the open succeeded, so a file that failed to parse is not filed as a
    // document the reader had. Every route in reaches here -- a drop on the
    // window, a double-click in Explorer, a path in argv, the single-instance
    // forward and the panel -- which is why it is here rather than in the dialog
    // handler, where four of the five would have missed it.
    recentdocs::note_opened(&app, Path::new(&path));
    Ok(info)
}

/// Opens another file so some of its pages can be put into the working
/// document, and answers how many it has.
///
/// **The first half of inserting from a file, and the half that reads it.**
/// Nothing is placed here: the reader has chosen a file and has not yet said
/// which of its pages they want, and a page range cannot be read before the
/// page count is known. So this opens the file, checks it and holds it
/// (`edits::Open::pending`), and [`page_import`] places the pages the reader
/// names; [`page_import_cancel`] is the way out that places nothing.
///
/// **The file is opened as a document of its own**, through the same
/// `open_handed` the reader's documents take: its own sandboxed worker pool, its
/// own lazy geometry, parsed nowhere else. The handle that comes back is what
/// every tile, text and search request for one of these pages names, and it is
/// owned by the importing document's model --- the pending slot now, and
/// `edits::Open::sources` once placed --- not by the webview, which is told it
/// and never closes it. `close_document` does, whichever of the two holds it.
///
/// **One handle per importing document, not one per file across the session.**
/// Two tabs importing the same file open it twice. Sharing would need a count of
/// holders that outlives any one document, and the only thing that would buy is
/// one fewer worker pool in a case nobody has asked about; a second import into
/// the *same* document reuses the first handle, because the model reuses its
/// id for the same bytes and hands the new one back as `spare`.
///
/// Preparation hashes each chunk as it copies it into the private file handed
/// to the render service. A save compares that digest with the bytes handed to
/// the writer, including after an in-place change to the original file.
///
/// An encrypted file is refused here rather than at the save, which refuses it
/// too: arranging pages that can never be written is work a reader loses.
///
/// # Errors
///
/// The document is not open; the file will not open, is encrypted, cannot be
/// read to fingerprint it, or has more pages than a page number holds. Every
/// one of them releases the handle.
#[tauri::command]
pub async fn page_import_prepare(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    path: String,
) -> Result<edits::PreparedImport, String> {
    // Before anything is opened. A command for a document that is not open
    // would otherwise start a worker pool only to release it.
    if !edits.is_open(doc) {
        return Err(said!("no document is open under {doc}"));
    }
    let wanted = PathBuf::from(&path);
    let name = imports::display_name(&wanted);
    let source_path = wanted.clone();
    let (file, fingerprint) = tauri::async_runtime::spawn_blocking(move || {
        crate::fingerprint::capture_import(&source_path)
    })
    .await
    .map_err(|e| said!("Could not read {name}: {e}"))?
    .map_err(|e| said!("Could not open {name}: {e}"))?;

    let (reply, rx) = reply_channel();
    service.open_handed(wanted.clone(), Some(file), lazy_geometry(), None, reply);
    let info: DocumentInfo = await_reply("page_import_prepare", rx)
        .await
        .map_err(|refusal: progressive::Refusal| imports::open_refused(&refusal, &name))?;

    // From here every `?` drops this, and the drop is the release.
    let releasing = service.inner().clone();
    let held = imports::Held::new(info.id, move |id| release_sources(&releasing, vec![id]));

    let (reply, rx) = reply_channel();
    service.properties(held.id(), reply);
    let properties = await_reply("page_import_prepare", rx)
        .await
        .map_err(|why| said!("Could not insert pages from {name}: {why}"))?;
    if properties.encryption.is_some() {
        return Err(imports::locked(&name));
    }

    if properties.tagged == Some(true) {
        return Err(said!(
            "pages from a tagged PDF cannot be imported with their accessibility structure"
        ));
    }
    let pages = imports::page_count(info.page_count)?;
    let source = crate::docmodel::SourceFile {
        path: wanted,
        fingerprint,
        pages,
    };
    let prepared = edits.prepare_import(doc, source, held.id())?;
    // Held by the document's model now, which releases it at close.
    let _ = held.keep();
    if let Some(previous) = prepared.replaced {
        release_sources(&service, vec![previous]);
    }
    Ok(edits::PreparedImport {
        pending: prepared.pending,
        pages,
        name,
    })
}

/// Puts the pages `pages` of the file [`page_import_prepare`] opened into the
/// working document, after `after` (or first when `after` is `null`), as one
/// undoable step.
///
/// `pages` are pages of *that* file, zero-based, in the order they are to
/// appear; the model refuses an empty list, a page the file does not have and
/// a page named twice. **Every answer but a stale `pending` ends the wait**:
/// placed, or released on a refusal --- see `edits::Edits::commit_import` --- so
/// the webview has nothing to release after calling this.
///
/// # Errors
///
/// The document is not open; `pending` is not the import it is waiting on; or
/// the model refuses the placement.
#[tauri::command]
pub async fn page_import(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    pending: u64,
    after: Option<u64>,
    pages: Vec<u32>,
) -> Result<edits::EditState, String> {
    let releasing = service.inner().clone();
    edits.commit_import(doc, pending, after, pages, move |id| {
        release_sources(&releasing, vec![id]);
    })
}

/// Ends an import the reader decided against, releasing the file, and answers
/// whether there was one to end.
///
/// `false` is not an error: the palette reports a dismissal after a commit has
/// already ended the wait, and a close or a second prepare may have got there
/// first. Never ends a newer import than the one named. The answer is for the
/// import window check, which asks a second time after a dismissal and expects
/// `false` --- the one observable, from the webview, that the first reached here.
#[tauri::command]
pub async fn page_import_cancel(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    pending: u64,
) -> Result<bool, String> {
    let Some(handle) = edits.cancel_import(doc, pending) else {
        return Ok(false);
    };
    release_sources(&service, vec![handle]);
    Ok(true)
}

/// Closes the render handles a document held for the files it imported from.
///
/// **Posted, not awaited.** Nothing is waiting for these pools the way the
/// reader waits for their next file, and `close_document` already argues that a
/// teardown must not sit on that path; `Workers::close` drains a pool before
/// dropping it, so nothing outstanding loses its worker to this. A close that
/// fails is logged rather than raised --- there is nobody to raise it to, and
/// the service reuses nothing it still holds.
pub(crate) fn release_sources(service: &RenderService, handles: Vec<u32>) {
    for handle in handles {
        service.close(
            handle,
            Box::new(move |result| {
                if let Err(why) = result {
                    crate::diag::note(&format!(
                        "[open] could not release imported file {handle}: {why}"
                    ));
                }
            }),
        );
    }
}

/// Releases every document the backend still holds, for a webview that has just
/// started.
///
/// ## The leak this closes
///
/// `close_document` has exactly one caller in the application: `App.svelte`,
/// when a *successful* subsequent open replaces the current document. So the
/// backend's document table is owned entirely by webview state --- and a webview
/// reload resets that state to nothing while the backend keeps everything.
/// Every document opened before the reload is then unreachable, with its worker
/// pool alive, for the life of the process. `App.svelte`'s own comment names the
/// stake: *"without it a session that opens a dozen files holds a dozen sandboxed
/// children"*, and that reasoning holds only while the webview remembers.
///
/// Nothing else reclaims them. There is no timer, no backend-side owner and no
/// reference count; a document lives until somebody names its id.
///
/// ## Why "the webview started" means "nothing is referenced"
///
/// A freshly loaded page holds no document id, by construction --- ids come back
/// from `open_document`, and it has not called it yet. So every id the backend
/// holds at that moment is one nobody can name.
///
/// **That depends on there being one window, and it is worth stating rather than
/// assuming.** tpdf is single-window: a second launch is forwarded by
/// `tauri-plugin-single-instance` to the running process, which opens the file in
/// the window it already has. If tpdf ever grows a second window, this becomes
/// wrong in the worst way --- one window's startup would close the other's
/// document out from under a reader --- and the fix is a per-window table rather
/// than a guard here.
///
/// ## Why it is not silent
///
/// It answers with a count, and a non-zero one is logged. Zero is the ordinary
/// case and means the reader started the application; anything else means a
/// webview reloaded, which is a thing that happened to somebody and which nothing
/// else in the running system reports.
///
/// ## What it adds to the webview's reach: nothing
///
/// Worth stating rather than leaving to be worked out, because a command that
/// closes *every* document sounds like new authority. It is not. Anything able
/// to call this can already call `close_document` in a loop --- the ids are
/// small integers from zero --- so what this adds is one round trip, not a
/// capability. It writes no file, reads no path and touches no network, so it is
/// outside the five commands `docs/THREAT-MODEL.md` §T6.1 enumerates. The worst
/// a caller does with it is close documents, which is the same denial of service
/// already reachable.
///
/// # Errors
///
/// The render service not answering, which is the same failure any command has.
#[tauri::command]
pub async fn release_documents(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, edits::Edits>,
    web: tauri::State<'_, webopen::Registry>,
) -> Result<usize, String> {
    // Before the service call, for `close_document`'s reason: the models go
    // whether or not the service answers, so a failure below cannot leave a
    // journal held under ids nothing will close again. Not because an id could
    // name another file --- neither backend reuses one (`render.rs`'s
    // `release_all` says why it leaves holes).
    let models = edits.release_all();
    // The same argument over the web addresses: a list that outlived its
    // document would still answer a late click on an id that is gone. Not
    // counted into the line below --- a scan is not a
    // document, and two numbers that mean different things in one sentence read
    // as one number.
    web.forget_all();
    let (reply, rx) = reply_channel();
    service.release_all(reply);
    let held = await_reply("release_documents", rx).await?;
    if held > 0 || models > 0 {
        // Not `[render]`: this is not a render failing, and the tag is what a
        // reader greps for. A line here means a webview reloaded and the backend
        // was holding documents nobody could reach.
        crate::diag::note(&format!(
            "[open] a new webview released {held} document(s) and {models} model(s) \
             the previous one left behind"
        ));
    }
    Ok(held)
}

/// Releases a document the reader has finished with.
///
/// Called when the window moves to another file, and it matters more than it
/// looks: under the worker backend an unreleased document is a sandboxed
/// process, not a heap allocation, so a session that opens a dozen files would
/// otherwise be holding a dozen of them.
///
/// It waits for the render service's reply rather than returning as soon as the
/// job is posted, so the promise resolving means the process is really gone and
/// a refusal has somewhere to be reported. Whether the *caller* waits on that
/// promise is its own decision, and `App.svelte` does not: nothing outstanding
/// for the outgoing document can lose its worker to this call, and the guarantee
/// belongs to `Workers::close`, which drains the pool before dropping it. Read
/// the argument there rather than a copy of it here --- holding the reader on
/// this promise would put a process teardown on the path to the first page of
/// the file they asked for, and that is the only decision this end makes.
#[tauri::command]
pub async fn close_document(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, edits::Edits>,
    web: tauri::State<'_, webopen::Registry>,
    doc: u32,
) -> Result<(), String> {
    // Before the service call rather than after, so the model goes even when the
    // service refuses: an edit arriving late for this id then finds no journal
    // to change, rather than one whose pages the service no longer holds.
    // Document numbers are **not** reused --- both backends allocate
    // `docs.len()` and leave a hole where a closed document was --- so this
    // order protects this document's own state, not another file's.
    //
    // The files it imported from go with it, and first: they are documents of
    // the service like this one, and nothing else holds their handles. Undo
    // never released them, so this is the one place they end.
    let sources = edits.close(doc);
    // And every web address list, this document's and theirs, on the same
    // argument: a token is an index into a list, so a list that outlived its
    // document would still open an address for a click on a document that is
    // gone. An imported file's list exists once its links were scanned.
    web.forget(doc, &sources);
    release_sources(&service, sources);
    let (reply, rx) = reply_channel();
    service.close(doc, reply);
    await_reply("close_document", rx).await
}

/// Turns one page of the working document, without touching the file.
///
/// The page is named by the identity a state reply gave it, never by its
/// position --- see `edits.rs` on why. Returns the whole edit state rather than
/// an acknowledgement, so the frontend's copy is replaced by the answer rather
/// than advanced by its own arithmetic.
///
/// Synchronous work in an `async fn`, which the note on
/// [`super::print::print_document`] warns
/// about, and here it is right: this is a `HashMap` lookup, a journal push and a
/// walk of the page order. Nothing parses and nothing touches the disk.
#[tauri::command]
pub async fn page_rotate(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    page: u64,
    turns: i8,
) -> Result<edits::EditState, String> {
    edits.rotate(doc, page, turns)
}

/// Sets or clears one page's visible box, without touching the file.
///
/// Named by identity like [`page_rotate`]. `to` is `[llx, lly, urx, ury]` in the
/// page's own space, y upwards, or absent to put the file's own box back.
///
/// **The reader sees this through PDFium and saves it through `lopdf`, and the
/// two paths never meet.** Every render and every text extraction hands the box
/// to `RawDocument::page_cropped`, which sets it on the loaded page; a save
/// writes `/CropBox` out of the plan in `save.rs`. That is a real duplication and
/// it is the reason a check comparing what is on screen with what comes back out
/// of the saved file can fail at all.
#[tauri::command]
pub async fn page_crop(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    page: u64,
    to: Option<[f64; 4]>,
) -> Result<edits::EditState, String> {
    edits.crop(doc, page, to)
}

/// The box one page's ink occupies, in the page's own space, or `None` if blank.
///
/// `page` is a position in the **baseline file**, not a page id and not a slot:
/// this asks PDFium about the document on disk, which knows nothing about the
/// model's identities. The caller has the source index in the state reply.
///
/// Measured by rendering the page small and finding the bounding box of
/// everything that is not paper --- see `crate::content` for why the object
/// graph cannot answer this for a scan.
#[tauri::command]
pub async fn page_content_box(
    service: tauri::State<'_, RenderService>,
    doc: u32,
    page: u32,
    crop: Option<[f32; 4]>,
) -> Result<Option<[f64; 4]>, String> {
    let (reply, rx) = reply_channel();
    service.content(doc, page, crop, reply);
    await_reply("page_content_box", rx).await
}

/// Physical points per native coordinate unit on each named page.
#[tauri::command]
pub async fn page_units(
    service: tauri::State<'_, RenderService>,
    doc: u32,
    pages: Vec<u32>,
) -> Result<Vec<f32>, String> {
    let (reply, rx) = reply_channel();
    service.page_units(doc, pages, reply);
    await_reply("page_units", rx).await
}

/// One page's displayed size under a crop box, or under the file's own.
///
/// The frontend lays out from this and cannot compute it: a crop is in the
/// page's own space, the layout is in display space, and the turn between them
/// is the page's `/Rotate`, which the frontend is never told.
#[tauri::command]
pub async fn page_geometry(
    service: tauri::State<'_, RenderService>,
    doc: u32,
    page: u32,
    crop: Option<[f32; 4]>,
) -> Result<render::CropGeometry, String> {
    let (reply, rx) = reply_channel();
    service.geometry(doc, page, crop, reply);
    await_reply("page_geometry", rx).await
}

/// The crop box a rectangle the reader dragged out would produce.
///
/// The inverse of [`page_geometry`], and it exists for the same reason: the
/// frontend has the rectangle in the file's **display** space --- which is where
/// every rectangle in the frontend lives --- and a crop box is in the page's own
/// unrotated space. Turning between them needs the page's `/Rotate`, which the
/// frontend is deliberately never told, so a second copy of the rotation table
/// there is the thing this command exists to avoid.
///
/// The answer goes straight into [`page_crop`], which is why it is in exactly
/// the coordinates [`page_content_box`] answers in: a crop the reader dragged and
/// a crop measured from the ink have to be the same kind of thing, or *Reset
/// page crop* would mean two different amounts of undoing.
#[tauri::command]
pub async fn page_crop_box(
    service: tauri::State<'_, RenderService>,
    doc: u32,
    page: u32,
    rect: [f32; 4],
) -> Result<[f32; 4], String> {
    let (reply, rx) = reply_channel();
    service.crop_box(doc, page, rect, reply);
    await_reply("page_crop_box", rx).await
}

/// Starts the document open now, before anything can ask for it.
///
/// Returns `None` unless both a path and the opt-in are set, so the variant is
/// off by default and the baseline stays the baseline.
pub(crate) fn start_eager_open(service: &RenderService) -> Option<EagerOpen> {
    std::env::var_os("TPDF_EAGER_OPEN")?;
    let path = PathBuf::from(std::env::var("TPDF_STARTUP").ok()?);

    let opening = begin_open(service, path.clone(), None);
    startup::mark("eager open requested");
    Some(EagerOpen {
        path,
        pending: Mutex::new(Some(opening)),
    })
}

/// Keep the render request and its original fingerprint handle together, even
/// when the window collects an eager request after the path has been replaced.
fn begin_open(service: &RenderService, path: PathBuf, password: Option<String>) -> Opening {
    request_open(path, |path, file, reply| {
        service.open_handed(path, file, lazy_geometry(), password, reply);
    })
}

fn request_open(
    path: PathBuf,
    render: impl FnOnce(PathBuf, Option<std::fs::File>, render::ReplyRefusal<DocumentInfo>),
) -> Opening {
    let file = std::fs::File::open(&path).ok();
    let fingerprint = file
        .as_ref()
        .and_then(|file| file.try_clone().ok())
        .map(|handle| crate::fingerprint::Opened::new(handle, path.clone()));
    let (reply, rx) = reply_channel();
    render(path, file, reply);
    Opening {
        reply: rx,
        fingerprint,
    }
}

/// What a `stat` said about a document's file at open, and what it says now.
///
/// **The cheap half of noticing that another program rewrote the open file.**
/// The document's bytes are mapped at open, so a file replaced by rename leaves
/// every page on screen exactly as it was and nothing in the render path can
/// say so. The window asks this once a second and compares the two strings;
/// only when they differ does it ask [`document_differs`], which reads.
///
/// Two entries, `[at open, now]`. Either is `None` when it could not be read --- no model, no file at
/// open, or a path that names nothing at the moment --- and the window treats
/// that as "cannot tell" and says nothing.
///
/// On the blocking pool because the path may be on a network volume, where a
/// `stat` is a round trip.
#[tauri::command]
pub async fn document_stamp(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    path: String,
) -> Result<Vec<Option<String>>, String> {
    let opened = edits.stamp_at_open(doc);
    tauri::async_runtime::spawn_blocking(move || {
        let now = std::fs::metadata(&path)
            .ok()
            .map(|meta| crate::fingerprint::stamp(&meta));
        vec![opened, now]
    })
    .await
    .map_err(|e| said!("the file check did not run: {e}"))
}

/// Whether a document's file now holds different bytes than it was opened with.
///
/// The half that reads: it waits for the open-time fingerprint, which starts
/// the hash if nothing has, and hashes the path again. Asked only after
/// [`document_stamp`] reported a difference that stayed put for two checks, so
/// a document nobody rewrites never pays for it.
///
/// `None` when it could not tell: no fingerprint, or a file that cannot be
/// read at the moment.
#[tauri::command]
pub async fn document_differs(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    path: String,
) -> Result<Option<bool>, String> {
    let edits = edits.inner().clone();
    tauri::async_runtime::spawn_blocking(move || edits.file_differs(doc, Path::new(&path)))
        .await
        .map_err(|e| said!("the file check did not run: {e}"))
}

/// Compare against the render handle's opening fingerprint, even if the filename now resolves elsewhere.
#[tauri::command]
pub async fn redaction_output_matches(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    digest: [u8; 32],
) -> Result<bool, String> {
    let edits = edits.inner().clone();
    tauri::async_runtime::spawn_blocking(move || edits.matches_output(doc, digest))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod folder_tests {
    use super::pdfs_beside;
    use crate::testutil::TempDir;

    #[test]
    fn a_pending_open_keeps_the_fingerprint_of_the_revision_handed_to_render() {
        use crate::fingerprint::Fingerprint;
        use std::io::Read;
        let dir = TempDir::new("eager-replacement");
        let path = dir.join("pages.pdf");
        std::fs::write(&path, b"first revision").unwrap();
        let opening = super::request_open(path.clone(), |name, file, _reply| {
            assert_eq!(name, path);
            let mut seen = String::new();
            file.unwrap().read_to_string(&mut seen).unwrap();
            assert_eq!(seen, "first revision");
        });
        let replacement = dir.join("new.pdf");
        std::fs::write(&replacement, b"later revision").unwrap();
        std::fs::rename(replacement, &path).unwrap();
        let held = opening.fingerprint.unwrap();
        let opened = Fingerprint::of_open(&held.file, &path).unwrap();
        assert!(opened.agrees_with(&path).is_err());
    }

    #[test]
    fn lists_the_pdfs_beside_a_document_and_nothing_else() {
        let dir = TempDir::new("folder");
        for name in ["a.pdf", "b.PDF", "notes.txt", "c.pdf.bak"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        std::fs::create_dir(dir.join("d.pdf")).unwrap();
        let mut found: Vec<String> = pdfs_beside(&dir.join("a.pdf"))
            .unwrap()
            .into_iter()
            .map(|path| path.rsplit(['/', '\\']).next().unwrap().to_owned())
            .collect();
        found.sort();
        assert_eq!(found, ["a.pdf", "b.PDF"]);
    }

    #[test]
    fn refuses_a_path_with_no_folder() {
        assert!(pdfs_beside(std::path::Path::new("a.pdf")).is_err());
    }
}
