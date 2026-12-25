//! Reading a document rather than changing it: text, search, and the panels.
//!
//! Two routes, and which one a command takes is a measurement rather than a
//! preference. Text and search go through the render service, because the
//! answer is PDFium's. Comments, links, properties and the character mapping
//! are read from the object graph, because the question is about the whole
//! document and a page load per page costs more than the one parse the file
//! already needs.

use super::{await_reply, reply_channel};
use crate::render::RenderService;
use crate::webopen::{Registry, Source};
use crate::{annots, compare, docinfo, encoding, links, opener, outline, search, text};

/// Extracts one page's characters and their positions.
///
/// Selection, search and the accessibility tree all read this, and they read
/// the same one deliberately --- three extractions would disagree in ways no
/// test catches, each being self-consistent. Cached on the frontend rather than
/// here: what a page's text costs to *re-request* is an IPC round trip, and what
/// it costs to re-extract is measured in `examples/text_probe.rs`.
#[tauri::command]
pub async fn page_text(
    service: tauri::State<'_, RenderService>,
    doc: u32,
    page: u32,
    crop: Option<[f32; 4]>,
) -> Result<text::PageText, String> {
    let (reply, rx) = reply_channel();
    service.text(doc, page, crop, reply);
    await_reply("page_text", rx).await
}

/// Finds a query in one page, or in a short run of them.
///
/// **Not the whole document in one call**, because the render thread is FIFO and
/// a scan of 775 pages would sit in front of every tile --- see
/// `RenderService::search`. The caller walks the document in runs and stops
/// asking when it wants to cancel; a run is what makes the walk cost one round
/// trip per sixteen pages instead of one per page, and short enough that a
/// reader scrolling during a search still gets tiles.
///
/// `pages` is that run, in walk order, and `page` is its first entry. Omitted or
/// empty is the single-page request this was before runs existed, and the reply
/// is byte-identical to the one it gave then --- the rest of a run's answers
/// arrive in `PageMatches::more`, which is skipped when empty. **The worker may
/// answer fewer pages than were asked for**: a reply is bounded, so the caller
/// reads how many came back and continues from there rather than assuming.
///
/// `carry` is the previous page's tail, handed back by the previous call. It is
/// how a phrase that runs over a page break is found without either side
/// holding two pages at once --- see `search::Carry`. Inside a run the worker
/// chains it itself, between listed pages that are neighbours.
#[tauri::command]
pub async fn search_page(
    service: tauri::State<'_, RenderService>,
    doc: u32,
    page: u32,
    pages: Option<Vec<u32>>,
    query: String,
    options: search::Options,
    carry: Option<search::Carry>,
) -> Result<search::PageMatches, String> {
    let (reply, rx) = reply_channel();
    // One list, never empty: an omitted `pages` is the run of one that `page`
    // names. A caller that sends both is taken at its `pages`, because a run's
    // first entry is the page the reply is about and two statements of that
    // could disagree.
    let run = pages
        .filter(|pages| !pages.is_empty())
        .unwrap_or_else(|| vec![page]);
    service.search(doc, run, query, options, carry, reply);
    await_reply("search_page", rx).await
}

/// Searches temporary OCR text with the same matcher as the document's text.
#[tauri::command]
pub async fn search_text(
    page: u32,
    codes: Vec<u32>,
    query: String,
    options: search::Options,
    carry: Option<search::Carry>,
) -> Result<search::PageMatches, String> {
    if codes.len() > 1_000_000 {
        return Err(said!("The recognised text exceeds the page limit."));
    }
    tauri::async_runtime::spawn_blocking(move || {
        search::search_codes(&codes, page, &query, options, carry.as_ref())
    })
    .await
    .map_err(|e| said!("Recognised text search stopped: {e}"))
}

/// Compares the words of two documents, page by page as the caller read them.
///
/// **No document is opened here.** The window already holds each page's
/// characters --- `page_text`, the extraction everything else reads --- and
/// sends them in its own page order, which is what lets a comparison of a
/// document with pages moved or inserted be painted on the pages the reader
/// sees. So this is arithmetic over integers, in the app process, with no
/// parse in it. On a blocking thread rather than the async runtime's: two long
/// documents are a second of work that would otherwise hold a runtime thread.
#[tauri::command]
pub async fn compare_texts(
    left: Vec<compare::PageCodes>,
    right: Vec<compare::PageCodes>,
) -> Result<compare::Comparison, String> {
    tauri::async_runtime::spawn_blocking(move || compare::compare(&left, &right))
        .await
        .map_err(|e| said!("the comparison stopped: {e}"))?
}

/// Reads a document's outline --- its bookmarks --- as a bounded tree.
///
/// Bounded is the operative word: the outline of a malformed document can be
/// infinite, and PDFium documents that it is our job to notice. See
/// `outline.rs`.
#[tauri::command]
pub async fn document_outline(
    service: tauri::State<'_, RenderService>,
    web: tauri::State<'_, Registry>,
    doc: u32,
) -> Result<outline::Outline, String> {
    let (reply, rx) = reply_channel();
    service.outline(doc, reply);
    let mut answer: outline::Outline = await_reply("document_outline", rx).await?;
    web.adopt(
        doc,
        Source::Outline,
        &mut answer.urls,
        outline::targets_mut(&mut answer.items),
    );
    Ok(answer)
}

/// Reads every comment in a document --- notes, highlights, replies.
///
/// Document-level rather than per page, because the answer comes from one
/// `lopdf` parse of the whole file: asking per page would repeat that parse
/// once per page to return a slice of the same list. Lazy for the reason
/// `document_mapping` is --- it is off the startup path, and a reader who never
/// opens the comments panel never pays for it.
///
/// A failure is an error rather than an empty list. "This document has no
/// comments" and "this document could not be read" are different things to tell
/// a reader, and the frontend shows them differently. See `annots.rs`.
#[tauri::command]
pub async fn document_comments(
    service: tauri::State<'_, RenderService>,
    doc: u32,
) -> Result<annots::Comments, String> {
    let (reply, rx) = reply_channel();
    service.comments(doc, reply);
    await_reply("document_comments", rx).await
}

/// Reads every link in a document --- the rectangles a reader clicks.
///
/// Document-level for the same reason `document_comments` is, and asked for
/// once just after first paint rather than on demand: nothing opens a panel
/// before clicking a cross-reference, so a lazy version would mean the first
/// click on any document goes nowhere.
///
/// A failure is an error rather than an empty list. A document whose links
/// could not be read is one whose cross-references silently do nothing, which
/// is worth telling a reader rather than leaving them to click.
#[tauri::command]
pub async fn document_links(
    service: tauri::State<'_, RenderService>,
    web: tauri::State<'_, Registry>,
    doc: u32,
) -> Result<links::Links, String> {
    let (reply, rx) = reply_channel();
    service.links(doc, reply);
    let mut answer: links::Links = await_reply("document_links", rx).await?;
    // Before the answer is returned, and that ordering is the whole guarantee:
    // `adopt` **drains** the addresses, so what serializes to the webview is an
    // empty list rather than every URL in the document, and each web target's
    // display halves are the parsed address's rather than the worker's. See
    // `webopen.rs`.
    web.adopt(
        doc,
        Source::Links,
        &mut answer.urls,
        answer.items.iter_mut().map(|link| &mut link.target),
    );
    Ok(answer)
}

/// Opens a web link the reader has confirmed.
///
/// **Takes a token, never an address.** The URL is not a parameter and cannot
/// be: it lives in `webopen::Registry`, which the webview has no route to, and
/// `token` is an index into the scan named by `source`. So the widest thing a
/// caller can ask for is "open the link that was at position N of this
/// document's links", which is an address the document already contained ---
/// and `docs/THREAT-MODEL.md` §T9.1 is the worked-out version of why that
/// matters.
///
/// **The confirmation is the frontend's and is not enforced here**, which is
/// worth stating rather than leaving to be discovered: a script in the webview
/// can reach this command without showing anybody a dialog. That is residual
/// risk 7's shape and not a new hole --- the same script can already print and
/// save --- and it is why the *allowlist* is on this side of the boundary
/// rather than beside the dialog.
///
/// Blocking, on a pool thread. `ShellExecuteW` starting a cold browser takes
/// long enough to be worth keeping off the async runtime's threads, and the
/// macOS arm is a window-server round trip.
#[tauri::command]
pub async fn open_web_link(
    web: tauri::State<'_, Registry>,
    doc: u32,
    source: Source,
    token: u32,
) -> Result<(), String> {
    let Some(address) = web.address(doc, source, token) else {
        // One message for every way a token can name nothing --- see
        // `Registry::address`. A reader who clicks a link in a document that
        // has just been closed and one who meets an entry the boundary check
        // rejected are in the same position: there is nothing to open, and the
        // difference between the two is not theirs to act on.
        return Err(said!("this link is no longer available"));
    };
    tauri::async_runtime::spawn_blocking(move || opener::open(&address))
        .await
        .map_err(|e| said!("could not reach the system opener: {e}"))?
}

/// Reads what a document says about itself: properties, encryption, signatures.
///
/// Document-level like `document_comments`, and asked for only when a reader
/// opens the dialog --- it is the one `lopdf` parse nothing on the reading path
/// ever needs, so a reader who never asks never pays for it.
///
/// A failure is an error rather than an empty readout. `crate::docinfo` reports
/// what it could not read through its own limits, so an error here means the
/// document could not be parsed at all, which is worth saying.
#[tauri::command]
pub async fn document_properties(
    service: tauri::State<'_, RenderService>,
    doc: u32,
) -> Result<docinfo::Properties, String> {
    let (reply, rx) = reply_channel();
    service.properties(doc, reply);
    await_reply("document_properties", rx).await
}

/// Lets Windows fetch the roots this document's signatures need, then reads the
/// document again and answers what it says now. Only ever from the reader's own
/// press of the properties dialog's button: `docs/THREAT-MODEL.md` §T10.
///
/// A new worker reads it, because the one holding the document answers from what
/// it read the first time (`docgraph`). The file read is the one that was opened,
/// or nothing is read.
///
/// # Errors
///
/// Every refusal as a sentence. The dialog then still shows the first answer.
#[tauri::command]
pub async fn fetch_signature_roots(
    app: tauri::AppHandle,
    edits: tauri::State<'_, crate::edits::Edits>,
    doc: u32,
    source: String,
) -> Result<docinfo::Properties, String> {
    let opened_as = edits.plan(doc)?.opened_as.ok_or_else(|| {
        said!(
            "tpdf could not record what this file looked like when it was opened, so its \
             signatures were not read again"
        )
    })?;
    let worker = crate::save::InWorker::at(crate::pdfium_library_dir(&app));
    tauri::async_runtime::spawn_blocking(move || {
        let unread = |why: String| said!("the signatures could not be read again: {why}");
        let source = std::path::PathBuf::from(source);
        let original = crate::save::read_opened(&source, &opened_as).map_err(|why| {
            if why.changed {
                said!(
                    "the file on disk is not the one that was opened, so its signatures were \
                     not read again"
                )
            } else {
                unread(why.message)
            }
        })?;
        worker
            .refresh_signature_properties(&original)
            .map_err(|declined| {
                use crate::save_outside::Declined;
                match declined {
                    Declined::Refused(why) | Declined::Locked(why) | Declined::Failed(why) => {
                        unread(why)
                    }
                }
            })
    })
    .await
    .map_err(|e| said!("asking Windows for the root did not run: {e}"))?
}

/// Reports, per page, whether the text means anything or PDFium is guessing.
///
/// A CID font with no `/ToUnicode` makes PDFium read glyph ids as character
/// codes, so a page comes back with text of the right length, in the right
/// places, that means nothing --- and the reader searching for a word they can
/// plainly see is told there are no matches. `encoding.rs` has the rule.
///
/// **Asked for lazily, and the cost is measured rather than assumed.** 0.1 ms on
/// a small document, 5.8 ms on the 775-page one, 11.9 ms on the 337 MB scan ---
/// `lopdf` reads the xref and object headers, not every stream, so this tracks
/// object count and not file size. Cheap, and still not free: warm startup has
/// ~25 ms of margin against its target, so this is deliberately kept off the
/// critical path rather than done at open. Cached for the document's lifetime.
///
/// In practice the frontend asks on the first frame after open, from the
/// accessibility layer, rather than only after a fruitless search --- a
/// screen-reader user may never search and is the reader least able to tell that
/// what they are being read is nonsense.
#[tauri::command]
pub async fn document_mapping(
    service: tauri::State<'_, RenderService>,
    doc: u32,
) -> Result<Vec<encoding::PageMapping>, String> {
    let (reply, rx) = reply_channel();
    service.mapping(doc, reply);
    await_reply("document_mapping", rx).await
}

/// Reads the form through the document worker; the coordinator parses no bytes.
#[tauri::command]
pub async fn document_form(
    service: tauri::State<'_, RenderService>,
    doc: u32,
) -> Result<crate::forms::Form, String> {
    let (reply, rx) = reply_channel();
    service.form(doc, reply);
    await_reply("document_form", rx).await
}

/// Validates a shared field answer before recording it in the document journal.
#[tauri::command]
pub async fn form_fill(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, crate::edits::Edits>,
    doc: u32,
    object: (u32, u16),
    value: crate::forms::Value,
) -> Result<crate::edits::EditState, String> {
    let (reply, rx) = reply_channel();
    service.form(doc, reply);
    let form: crate::forms::Form = await_reply("form_fill", rx).await?;
    let widgets: Vec<_> = form.widgets.iter().filter(|w| w.object == object).collect();
    if widgets.is_empty() {
        return Err(said!("This field is no longer available"));
    }
    for widget in widgets {
        crate::forms::validate(widget, &value)?;
    }
    edits.fill(doc, object, value)
}

/// Supported text operands on one stable journal page.
#[tauri::command]
pub async fn document_text_runs(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, crate::edits::Edits>,
    doc: u32,
    page: u64,
    change: Option<crate::textedit::Change>,
) -> Result<crate::textedit::PageRuns, String> {
    let at = text_address(&edits, doc, page)?;
    let mut changes = at.mine(edits.text_changes(doc));
    // No draft is a request for the page's runs as the pending edits leave
    // them, which is what the editor outlines; a draft is a preview.
    let outlines = change.is_none();
    if let Some(change) = change {
        if change.page != at.page {
            return Err(said!("Text no longer belongs to this page"));
        }
        changes = crate::sysfont::batch(changes, change).0;
    }
    let (mut runs, _) = crate::sysfont::ask_with_installed(
        changes,
        |changes| ask_runs("document_text_runs", &service, &at, changes, outlines),
        crate::sysfont::find,
    )
    .await?;
    // Said by the side that knows. The worker answered about the document it
    // holds and cannot name it; this is the layer that chose which document to
    // ask, so it is the layer that can say which one the page number is of.
    runs.source = at.source;
    Ok(runs)
}

/// One text request to the worker that answers for `at`.
async fn ask_runs(
    label: &'static str,
    service: &RenderService,
    at: &TextAddress,
    changes: Vec<crate::textedit::Change>,
    outlines: bool,
) -> Result<crate::textedit::PageRuns, String> {
    let (reply, rx) = reply_channel();
    service.text_runs(at.doc, at.page, changes, outlines, reply);
    await_reply(label, rx).await
}

/// Which worker answers for a page's text, and the page number it answers by.
///
/// **The frontend's `addressOf`, on this side of the boundary** --- and it is
/// this side that decides, because the webview names a *journal page id* and
/// the handle a request goes to is the model's answer, never the caller's. A
/// page of the opened file is read by its own worker under its baseline
/// number; a page inserted from another file is read by *that* file's worker,
/// which is already what draws and searches it, under its number there.
#[cfg_attr(test, derive(Debug))]
struct TextAddress {
    /// The render handle to ask.
    doc: u32,
    /// The page of that document, zero-based.
    page: u32,
    /// The model's id for the other file, or `None` for the opened document.
    source: Option<u32>,
}

impl TextAddress {
    /// The replacements already pending **in the document this addresses**.
    ///
    /// Filtered by file, not merely fetched: the worker is about to be handed
    /// these as edits of the bytes it holds, and a replacement belonging to
    /// another file would be applied to whatever that file has at the same
    /// page number --- the wrong-page picture `PageAddress` exists to refuse,
    /// arriving as text.
    fn mine(&self, all: Vec<crate::textedit::Edit>) -> Vec<crate::textedit::Change> {
        all.into_iter()
            .filter(|edit| edit.source == self.source)
            .map(|edit| edit.change)
            .collect()
    }
}

fn text_address(edits: &crate::edits::Edits, doc: u32, page: u64) -> Result<TextAddress, String> {
    let state = edits.state(doc)?;
    let source = state
        .pages
        .iter()
        .find(|p| p.id == page)
        .map(|p| p.source)
        .ok_or_else(|| said!("This page is no longer in the document"))?;
    page_text_address(doc, source, &state.sources)
}

/// The worker and page number a replacement on `source` is addressed by.
///
/// A match with an arm per variant rather than a catch-all, so the next kind of
/// page is a compile error here rather than a sentence that is true of one kind
/// and shown for another --- the shape `docs/TRAPS.md` records for
/// `is_appendable`.
///
/// ⚠ **The imported arm used to be a refusal**, whose sentence said the
/// replacement is validated against the opened document's content streams and
/// that an imported page has no page number there. Both halves were true and
/// the conclusion was not: the other file is open in a sandboxed worker pool
/// of its own, which is what every tile, extraction and search for one of its
/// pages already names, and asking it the same question is the whole of what
/// the edit needed. What is refused now is a page whose file the state does
/// not list a handle for --- the same `undefined` `addressOf` answers, which
/// draws nothing rather than the wrong file's page.
fn page_text_address(
    doc: u32,
    source: crate::docmodel::PageSource,
    sources: &[crate::edits::SourceView],
) -> Result<TextAddress, String> {
    use crate::docmodel::PageSource;
    match source {
        PageSource::Baseline(index) => Ok(TextAddress {
            doc,
            page: index,
            source: None,
        }),
        PageSource::Imported { source, page } => {
            let file = source.get();
            let held = match sources.iter().find(|view| view.source == file) {
                Some(view) => view.doc,
                // **Refused rather than answered with `doc`**, which is the
                // same choice `addressOf` makes for a page whose handle the
                // state does not carry: reading the opened document's page of
                // the same number would answer a question about a different
                // page and look like an answer about this one.
                None => return Err(said!("The file this page came from is no longer open")),
            };
            Ok(TextAddress {
                doc: held,
                page,
                source: Some(file),
            })
        }
        PageSource::Blank(_) => Err(said!("This page has no editable original text")),
    }
}

/// Builds the proposed rendering in a worker before recording the replacement.
#[tauri::command]
pub async fn text_replace(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, crate::edits::Edits>,
    doc: u32,
    page: u64,
    change: crate::textedit::Change,
) -> Result<crate::edits::EditState, String> {
    let at = text_address(&edits, doc, page)?;
    if change.page != at.page {
        return Err(said!("Text no longer belongs to this page"));
    }
    let change = crate::sysfont::replacement(
        change,
        at.mine(edits.text_changes(doc)),
        |changes| ask_runs("text_replace", &service, &at, changes, false),
        crate::sysfont::find,
    )
    .await?;
    edits.replace_text(doc, page, change)
}

/// Replaces what a search found, on the pages and at the places it names.
///
/// Each line with a hit in it is one replacement, checked by a worker as one a
/// reader typed is, and all of them are journalled as one step under `sweep`.
/// What could not be replaced is counted with its reason rather than failing
/// the rest. See [`crate::findreplace`].
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn text_replace_found(
    service: tauri::State<'_, RenderService>,
    edits: tauri::State<'_, crate::edits::Edits>,
    doc: u32,
    query: String,
    options: search::Options,
    replacement: String,
    found: Vec<crate::findreplace::FoundOn>,
    sweep: u64,
) -> Result<crate::findreplace::Replaced, String> {
    use crate::findreplace::{check, plan, Shown, Tally};
    if options.regex {
        return Err(said!("a regular expression cannot be replaced"));
    }
    if !edits.state(doc)?.redactions.is_empty() {
        return Err(said!("save or undo redactions before editing text"));
    }
    let prepared = search::Prepared::new(&query, options)?;
    let journalled = edits.text_changes(doc);
    let mut room = crate::textedit::MAX_CHANGES.saturating_sub(journalled.len());
    let mut tally = Tally::default();
    let mut accepted = Vec::new();
    for on in found {
        let page = async {
            let at = text_address(&edits, doc, on.page)?;
            let pending = at.mine(journalled.clone());
            if room == 0 && !pending.iter().any(|change| change.page == at.page) {
                return Err(said!("too many text replacements"));
            }
            let (reply, rx) = reply_channel();
            service.text(at.doc, at.page, None, reply);
            let text = await_reply("text_replace_found", rx).await?;
            let runs = ask_runs("text_replace_found", &service, &at, pending.clone(), true).await?;
            Ok((
                at,
                Shown {
                    text,
                    runs,
                    pending,
                },
            ))
        };
        let (at, shown) = match page.await {
            Ok(page) => page,
            Err(reason) => {
                tally.keep(on.hits.len(), reason);
                continue;
            }
        };
        let drafts = plan(&shown, &prepared, &replacement, &on.hits, &mut tally);
        let drafts = check(
            drafts,
            shown.pending,
            &mut room,
            |changes| ask_runs("text_replace_found", &service, &at, changes, false),
            crate::sysfont::find,
            &mut tally,
        )
        .await;
        accepted.extend(drafts.into_iter().map(|draft| (on.page, draft)));
    }
    let hits: Vec<usize> = accepted.iter().map(|(_, draft)| draft.hits).collect();
    let changes = accepted
        .into_iter()
        .map(|(page, draft)| (page, draft.change))
        .collect();
    let (state, taken) = edits.replace_texts(doc, changes, sweep)?;
    for (hits, taken) in hits.into_iter().zip(taken) {
        match taken {
            Ok(()) => tally.replace(hits),
            Err(reason) => tally.keep(hits, reason),
        }
    }
    Ok(crate::findreplace::Replaced {
        state,
        replaced: tally.replaced,
        kept: tally.kept,
    })
}

#[cfg(test)]
mod tests {
    use super::page_text_address;
    use crate::docmodel::{PageSource, Size, SourceId};
    use crate::edits::SourceView;

    /// An imported page is read through the handle its own file is open
    /// under, by its page number in that file --- not through the opened
    /// document's, which holds a different page of the same number.
    #[test]
    fn an_imported_page_is_read_through_its_own_files_handle() {
        let at = page_text_address(
            7,
            PageSource::Imported {
                source: SourceId::from_raw(1),
                page: 5,
            },
            &[SourceView { source: 1, doc: 40 }],
        )
        .expect("addressed");
        assert_eq!((at.doc, at.page, at.source), (40, 5, Some(1)));
    }

    /// A file with no handle in the state draws nothing and is not silently
    /// read out of the opened document.
    #[test]
    fn an_imported_page_whose_file_is_not_open_is_refused() {
        let said = page_text_address(
            7,
            PageSource::Imported {
                source: SourceId::from_raw(2),
                page: 0,
            },
            &[SourceView { source: 1, doc: 40 }],
        )
        .expect_err("refused");
        assert!(said.contains("no longer open"), "{said}");
    }

    /// The worker is handed the replacements addressed **in the document it
    /// holds**, and no others.
    ///
    /// The premise is the collision again: both entries are page 0 operator 3,
    /// so a filter that passed everything would hand the other file's worker a
    /// replacement of the opened document's page 0 --- applied to whatever
    /// that file has at the same number, which is the wrong-page picture
    /// `PageAddress` exists to refuse arriving as text.
    #[test]
    fn a_worker_is_handed_only_the_replacements_addressed_in_its_own_document() {
        let change = |replacement: &str| crate::textedit::Change {
            layout: None,
            page: 0,
            revision: vec![1; 32],
            operator: 3,
            original: "SYNTHETIC ORIGINAL".into(),
            replacement: replacement.into(),
        };
        let all = vec![
            crate::textedit::Edit::opened(change("OPENED")),
            crate::textedit::Edit::imported(1, change("IMPORTED")),
            crate::textedit::Edit::imported(2, change("ANOTHER")),
        ];
        let opened = page_text_address(7, PageSource::Baseline(0), &[]).expect("addressed");
        assert_eq!(
            opened
                .mine(all.clone())
                .iter()
                .map(|change| change.replacement.as_str())
                .collect::<Vec<_>>(),
            vec!["OPENED"]
        );
        let imported = page_text_address(
            7,
            PageSource::Imported {
                source: SourceId::from_raw(1),
                page: 0,
            },
            &[SourceView { source: 1, doc: 40 }],
        )
        .expect("addressed");
        assert_eq!(
            imported
                .mine(all)
                .iter()
                .map(|change| change.replacement.as_str())
                .collect::<Vec<_>>(),
            vec!["IMPORTED"]
        );
    }

    #[test]
    fn a_page_of_the_file_is_its_baseline_number() {
        let at = page_text_address(7, PageSource::Baseline(4), &[]).expect("addressed");
        assert_eq!((at.doc, at.page, at.source), (7, 4, None));
        assert!(page_text_address(
            7,
            PageSource::Blank(Size {
                width: 1.0,
                height: 1.0
            }),
            &[]
        )
        .is_err());
    }
}
