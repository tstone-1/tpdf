//! The edit journal: pages, marks, redaction regions, undo and redo.
//!
//! One state, `edits::Edits`, and every command here is a call into it followed
//! by the state it answers with. Nothing in this file touches the render
//! service or the filesystem --- an edit is a change to the plan, and the plan
//! is only written when a save asks for it.

use crate::{edits, save};

/// Removes one page from the working document, without touching the file.
///
/// Named by identity like [`super::document::page_rotate`], and here that is not a nicety: the
/// reply this id came from may already be one state behind, and a position would
/// then delete whichever page had moved into that slot. An id cannot mean the
/// wrong page --- it either names a live one, a deleted one, or nothing, and the
/// model tells the three apart.
#[tauri::command]
pub async fn page_delete(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    page: u64,
) -> Result<edits::EditState, String> {
    edits.delete(doc, page)
}

/// Moves one page of the working document, without touching the file.
///
/// `after` is the id of the page the moved one should end up behind, and `null`
/// means the front. Both ends are identities, for the reason [`page_delete`]
/// gives twice over: a destination *index* would be read against an order the
/// frontend may no longer have, and the page would land beside whatever had
/// taken that position.
#[tauri::command]
pub async fn page_move(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    page: u64,
    after: Option<u64>,
) -> Result<edits::EditState, String> {
    edits.move_page(doc, page, after)
}

/// Reverses the page order of the working document, without touching the file.
///
/// Names no page: the model reverses the order it holds, so there is no
/// position or neighbour the frontend could have read out of date.
#[tauri::command]
pub async fn page_reverse(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
) -> Result<edits::EditState, String> {
    edits.reverse(doc)
}

/// Puts a new blank page into the working document, without touching the file.
///
/// `after` is the id of the page it should sit behind, and `null` means the
/// front --- both ends identities, for the reason [`page_move`] gives.
///
/// `size` is `[width, height]` in points and comes from the frontend because
/// that is the side holding the page the reader is looking at. **A default here
/// would be wrong for one continent or the other**, and worse, wrong invisibly:
/// a letter-size blank in an A4 document lays out and prints without complaint.
#[tauri::command]
pub async fn page_insert(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    after: Option<u64>,
    size: [f64; 2],
) -> Result<edits::EditState, String> {
    edits.insert(doc, after, size)
}

/// Puts a mark on a page, over the rectangles a reader dragged across.
///
/// **One command for all three kinds rather than three commands.** The kind is
/// a field on [`edits::NewMark`], so a highlight, an underline and a strikeout
/// travel one path, are refused by one set of preconditions and are written by
/// one writer. Three commands would be three chances for the fourth kind to
/// reach only two of them. It was called `annot_highlight` while there was only
/// one kind; the name is part of the wire format, so renaming it is a protocol
/// change and is done here rather than left to read wrongly.
///
/// The page is named by identity, as [`super::document::page_rotate`] names it, and for the
/// sharper version of the same reason: a mark is placed by *coordinates*, so a
/// stale position would put a reader's highlight on a different page at the
/// place the words used to be.
///
/// **The timestamp is taken here and cannot be sent.** `edits::NewMark` has no
/// field for it: what a mark claims about when it was made is the application's
/// statement, not the frontend's, and a `made` on the wire would be one more
/// attacker-controlled string in a file tpdf signs its name to.
///
/// Synchronous work in an `async fn`, which is right for the same reason it is
/// right in [`super::document::page_rotate`]: a lock, a journal push and a page walk. The
/// coordinate mapping and the writing happen at save time, not here.
#[tauri::command]
pub async fn annot_mark(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: edits::NewMark,
    sweep: Option<u64>,
    unit: Option<f64>,
) -> Result<edits::EditState, String> {
    edits.annotate_at_scale(
        doc,
        mark,
        save::pdf_date(std::time::SystemTime::now()),
        sweep.unwrap_or(0),
        unit.unwrap_or(1.0),
    )
}

/// Applies a clipboard paste as a single transaction, including picture bytes.
#[tauri::command]
pub async fn annot_paste(
    edits: tauri::State<'_, edits::Edits>,
    request: tauri::ipc::Request<'_>,
) -> Result<edits::EditState, String> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err(said!("clipboard marks are sent as bytes"));
    };
    crate::picture::paste(body, &edits, save::pdf_date(std::time::SystemTime::now()))
}

#[tauri::command]
pub async fn annot_cut(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    marks: Vec<u64>,
    sweep: u64,
) -> Result<edits::EditState, String> {
    edits.cut_marks(doc, marks, sweep)
}

/// Takes one mark off the page it is on.
///
/// `sweep` names the gesture this belongs to, or is zero for a removal that
/// stands alone --- see [`edits::Edits::erase`]. One sweep of the eraser can
/// take several whole marks, and they go back together.
#[tauri::command]
pub async fn annot_remove(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    sweep: u64,
) -> Result<edits::EditState, String> {
    edits.unannotate(doc, mark, sweep)
}

/// Marks a region of one page for removal.
///
/// **Nothing is destroyed by this command.** It is `docs/PLAN.md` §6 step 1:
/// the region joins the review list and the overlay outlines it. Applying is a
/// separate command, and the whole point of the split is that a reader looks at
/// the list first.
///
/// Named `redact_mark` beside [`annot_mark`], and the pairing is deliberate ---
/// they are the same gesture producing two different things, and the names
/// should make the difference legible in a stack trace as well as in a menu.
///
/// The page is named by identity for [`annot_mark`]'s sharper reason: a region
/// is placed by coordinates, so a stale position would mark a different page at
/// the spot the words used to be --- and here that would be a reader certifying
/// the removal of something they never looked at.
#[tauri::command]
pub async fn redact_mark(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    page: u64,
    area: [f32; 4],
) -> Result<edits::EditState, String> {
    edits.redact(doc, page, area)
}

/// Adds all regions of a completed search as a single request.
#[tauri::command]
pub async fn redact_marks(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    regions: Vec<(u64, [f32; 4])>,
) -> Result<edits::EditState, String> {
    edits.redact_many(doc, &regions)
}

/// Takes one pending redaction back off its page.
#[tauri::command]
pub async fn redact_remove(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    redaction: u64,
) -> Result<edits::EditState, String> {
    edits.unredact(doc, redaction)
}

/// Rubs strokes out of one drawing.
///
/// `remove` is positions into the drawing's current stroke list, not points ---
/// see [`edits::Edits::erase`] for why the frontend does not get to send back
/// geometry through a command that only removes. One call per *drawing*, and
/// `sweep` is what makes a gesture that crossed several of them one undo; a
/// sweep that takes the last stroke takes the drawing with it.
#[tauri::command]
pub async fn annot_erase(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    remove: Vec<usize>,
    sweep: u64,
) -> Result<edits::EditState, String> {
    edits.erase(doc, mark, remove, sweep)
}

/// Replaces what one mark says.
///
/// The whole note, not an edit to it --- see [`docmodel::Command::Renote`]. The
/// text is the reader's own words rather than the document's, which is why
/// nothing sanitises it here: it goes into `/Contents` on the way out, and the
/// path that reads it back in is `annots.rs`, where a *stranger's* string
/// arrives and is treated as one.
#[tauri::command]
pub async fn annot_note(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    note: crate::comment_text::Body,
) -> Result<edits::EditState, String> {
    edits.renote(doc, mark, note)
}

/// The lines a text box would draw words in that are still being typed.
///
/// For the page, which shows a text box's words as the reader types them and
/// must not measure text itself. No document and no state: see
/// [`edits::draft_lines`], which wraps as the model does and stores nothing.
/// The journal hears the note from [`annot_note`], when the box closes.
#[tauri::command]
pub async fn annot_draft_lines(note: String, left: f32, right: f32) -> Result<Vec<String>, String> {
    edits::draft_lines(&note, left, right)
}

/// Replaces what a comment out of the file says.
///
/// [`annot_note`]'s counterpart for an annotation the reader did not make, and
/// the parameters are where the two part company. A mark is named by an id this
/// application issued; a foreign comment is named by the **object the file gave
/// it**, because `annots::Comment::id` is a position in one scan and every id
/// after an inserted comment moves. `object` is `annots::Comment::object`, sent
/// back exactly as it arrived.
///
/// `page` is the model's identity for the page it sits on, which the frontend
/// resolves from the comment's file page through the map it already holds. It is
/// what makes a deleted page take the edit with it --- see
/// [`docmodel::Command::Rewrite`].
///
/// The date is this application's clock, taken here, exactly as
/// [`annot_mark`]'s is: the caller does not get to choose what a comment claims
/// about when it was changed.
#[tauri::command]
pub async fn annot_rewrite(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    object: (u32, u16),
    page: u64,
    body: crate::comment_text::Body,
) -> Result<edits::EditState, String> {
    edits.rewrite(
        doc,
        object,
        page,
        body,
        save::pdf_date(std::time::SystemTime::now()),
    )
}

/// Takes a comment out of the file off the page it is on.
///
/// [`annot_rewrite`]'s counterpart, and its two parameters mean exactly what
/// they mean there: `object` is the name the **file** gave the annotation, and
/// `page` is the model's identity for the page, which is what makes a deleted
/// page take the deletion with it.
///
/// **No date**, unlike every other write command here. `/M` says when a comment
/// was last modified, and a comment that is gone has nothing to say it about ---
/// so there is no clock reading to take and nothing for a caller to choose.
///
/// ⚠ **This is the one edit that forces a full rewrite of the file on save.** An
/// incremental save only adds objects; a deletion has nothing it can add. See
/// `edits::Plan::is_appendable`.
#[tauri::command]
pub async fn annot_discard(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    object: (u32, u16),
    page: u64,
) -> Result<edits::EditState, String> {
    edits.discard(doc, object, page)
}

/// Replaces what one mark is drawn in.
///
/// The whole colour, not a channel --- see [`docmodel::Command::Recolor`]. Three
/// floats from the webview, clamped into `0..=1` at the `edits.rs` boundary the
/// same way a new mark's are, because this is the second route into `/C` and a
/// non-finite channel would be three letters in the middle of a content stream.
#[tauri::command]
pub async fn annot_recolor(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    color: [f32; 3],
) -> Result<edits::EditState, String> {
    edits.recolor(doc, mark, color)
}

/// Moves one mark by an offset, in the page's display space.
///
/// An offset rather than a new rectangle, which is what makes it a move --- see
/// [`docmodel::Doc::displace`]. The frontend clamps it against the page before
/// sending, because the page's size in points is not something the model holds.
///
/// One call per drag, so one undo puts the mark back where it was rather than
/// stepping it home a pointer event at a time.
#[tauri::command]
pub async fn annot_move(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    dx: f32,
    dy: f32,
) -> Result<edits::EditState, String> {
    edits.displace(doc, mark, dx, dy)
}

/// Gives a box, an ellipse, a text box or a form field a new rectangle.
///
/// One journal entry, undone like a move. See [`edits::Edits::reshape`].
#[tauri::command]
pub async fn annot_resize(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    rect: [f32; 4],
) -> Result<edits::EditState, String> {
    edits.reshape(doc, mark, rect)
}

/// Changes form fields the file already has: moves, resizes, renames,
/// removes or restores them, as one undoable edit.
///
/// See [`edits::Edits::refield`].
#[tauri::command]
pub async fn form_field_edit(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    targets: Vec<edits::FieldTarget>,
    sweep: u64,
) -> Result<edits::EditState, String> {
    edits.refield(doc, targets, sweep)
}

/// Asks for the form's fields to be tabbed through in reading order.
///
/// See [`edits::Edits::order_tabs`].
#[tauri::command]
pub async fn form_tab_order(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
) -> Result<edits::EditState, String> {
    edits.order_tabs(doc)
}

/// Changes the properties of a form field placed in this session.
///
/// See [`edits::Edits::refit_at_scale`].
#[tauri::command]
pub async fn annot_field_props(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    props: crate::formedit::Props,
    unit: f64,
) -> Result<edits::EditState, String> {
    edits.refit_at_scale(doc, mark, props, unit)
}

/// Gives several placed rectangles new rectangles as one undoable edit.
///
/// See [`edits::Edits::arrange`].
#[tauri::command]
pub async fn annot_arrange(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    moves: Vec<edits::Placement>,
    sweep: u64,
) -> Result<edits::EditState, String> {
    edits.arrange(doc, moves, sweep)
}

/// Sets a placed signature's width, keeping its proportions.
#[tauri::command]
pub async fn annot_resize_signature(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
    width: f32,
) -> Result<edits::EditState, String> {
    edits.resize_signature(doc, mark, width)
}

/// Puts a picture on a page: [`annot_mark`] for a mark whose pixels come as
/// bytes.
///
/// The body is raw, laid out as `picture.rs` describes, because a picture's
/// pixels as JSON would be four times their size and a number each in the
/// webview. Everything after the parse is [`annot_mark`]'s path, so the model
/// refuses a picture for exactly the reasons it refuses any other mark.
#[tauri::command]
pub async fn annot_picture(
    edits: tauri::State<'_, edits::Edits>,
    request: tauri::ipc::Request<'_>,
) -> Result<edits::EditState, String> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err(said!("a picture is sent as bytes"));
    };
    let upload = crate::picture::parse(body)?;
    edits.annotate_in(
        upload.doc,
        upload.mark,
        save::pdf_date(std::time::SystemTime::now()),
        upload.sweep,
    )
}

/// Reads the picture file a reader chose and decodes it in a worker: the
/// pixels a placed picture holds, upright and scaled to what a page holds.
///
/// The answer is bytes, [`picture_reply`]'s layout. Nothing is placed: the
/// webview arms the placement with these pixels, and the drag that follows
/// sends them back through [`annot_picture`].
#[tauri::command]
pub async fn picture_open(
    app: tauri::AppHandle,
    service: tauri::State<'_, crate::render::RenderService>,
    path: String,
) -> Result<tauri::ipc::Response, String> {
    let outside = super::outside_of(&app, service.backend());
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Read as _;
        let limit = crate::signature_import::PICTURE.bytes;
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
            .map_err(|e| said!("the picture could not be read: {e}"))?;
        decoded(&*outside, &bytes)
    })
    .await
    .map_err(|e| said!("the picture was not read: {e}"))?
}

/// Decodes a pasted picture in a worker: [`picture_open`] for bytes the
/// webview took from a paste event rather than for a file.
///
/// The body is the picture file's bytes, raw, as the web view handed them to
/// the page; WebKit gives a pasted picture to a page as PNG whatever the
/// pasteboard held. The same 50 MiB as a file, the same worker and decoders.
#[tauri::command]
pub async fn picture_decode(
    app: tauri::AppHandle,
    service: tauri::State<'_, crate::render::RenderService>,
    request: tauri::ipc::Request<'_>,
) -> Result<tauri::ipc::Response, String> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err(said!("a picture is sent as bytes"));
    };
    check_picture_length(body.len())?;
    let bytes = body.clone();
    let outside = super::outside_of(&app, service.backend());
    tauri::async_runtime::spawn_blocking(move || decoded(&*outside, &bytes))
        .await
        .map_err(|e| said!("the picture was not read: {e}"))?
}

/// Saves a region of a page as a PNG file at `path` (*Save a region as a
/// picture*): [`region_png`]'s render, written by `region::write_png`.
#[tauri::command]
pub async fn region_save(
    service: tauri::State<'_, crate::render::RenderService>,
    tile: String,
    path: String,
) -> Result<(), String> {
    let png = region_png(&service, &tile)
        .await
        .map_err(|why| said!("The picture was not saved: {why}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::region::write_png(std::path::Path::new(&path), &png)
    })
    .await
    .map_err(|e| said!("The picture was not saved: {why}", why = e))?
}

/// Copies a region of a page to the clipboard as a PNG (*Copy a region as a
/// picture*), on macOS: [`region_save`]'s render, put on the general
/// pasteboard as `public.png`.
///
/// **Here and not in the web view** because WebKit lets a page write a picture
/// to the clipboard only while it handles a user gesture: `ClipboardItem`
/// from the drag that chose the region was refused in the window checks,
/// whose drag is synthetic (measured 2026-10-16), and a WKWebView probe that
/// seemed to show otherwise had run its script through `evaluateJavaScript`,
/// which WebKit counts as a gesture. A write from here needs none, so what
/// the check drives is what a reader gets.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn region_copy(
    service: tauri::State<'_, crate::render::RenderService>,
    tile: String,
) -> Result<(), String> {
    let png = region_png(&service, &tile)
        .await
        .map_err(|why| said!("The region was not copied: {why}"))?;
    clipboard_png(&png).map_err(|why| said!("The region was not copied: {why}"))
}

/// Puts a PNG on the general pasteboard as `public.png`.
#[cfg(target_os = "macos")]
fn clipboard_png(png: &[u8]) -> Result<(), String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG};
    objc2::rc::autoreleasepool(|_| {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        let data = objc2_foundation::NSData::with_bytes(png);
        // SAFETY: an AppKit constant, initialised before any code of ours runs.
        let png_type = unsafe { NSPasteboardTypePNG };
        if board.setData_forType(Some(&data), png_type) {
            Ok(())
        } else {
            Err(said!("the clipboard refused it."))
        }
    })
}

/// The Linux answer: [`region_save`]'s render, put on GTK's clipboard on the
/// main thread.
///
/// For the macOS arm's reason. WebKitGTK refused the web view's
/// `ClipboardItem` in the window checks, whose drag is synthetic, with *The
/// request is not allowed by the user agent or the platform* (Ubuntu 24.04
/// under Xvfb, 2026-10-18), so the check could not see what a reader's real
/// drag gets. GTK's clipboard asks for no gesture. The PNG is decoded here by
/// gdk-pixbuf, which `set_image` needs; it is the worker's own encoding of a
/// rendered tile, not bytes from the document.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn region_copy(
    app: tauri::AppHandle,
    service: tauri::State<'_, crate::render::RenderService>,
    tile: String,
) -> Result<(), String> {
    let png = region_png(&service, &tile)
        .await
        .map_err(|why| said!("The region was not copied: {why}"))?;
    clipboard_png(&app, png)
        .await
        .map_err(|why| said!("The region was not copied: {why}"))
}

/// Puts a PNG on GTK's clipboard, on the main thread.
#[cfg(target_os = "linux")]
async fn clipboard_png(app: &tauri::AppHandle, png: Vec<u8>) -> Result<(), String> {
    let (sent, answer) = std::sync::mpsc::channel::<Result<(), String>>();
    app.run_on_main_thread(move || {
        use gtk::gdk_pixbuf::prelude::*;
        let copied = (|| {
            let loader =
                gtk::gdk_pixbuf::PixbufLoader::with_type("png").map_err(|e| e.to_string())?;
            loader.write(&png).map_err(|e| e.to_string())?;
            loader.close().map_err(|e| e.to_string())?;
            let picture = loader
                .pixbuf()
                .ok_or_else(|| said!("the picture could not be read"))?;
            gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_image(&picture);
            Ok(())
        })();
        let _ = sent.send(copied);
    })
    .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || answer.recv())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|_| said!("the main thread did not answer."))?
}

/// The Windows answer: the web view copies the region itself, with
/// `ClipboardItem`. See the macOS arm.
#[cfg(windows)]
#[tauri::command]
pub async fn region_copy(tile: String) -> Result<(), String> {
    let _ = tile;
    Err(said!(
        "The region is copied by the web view on this platform."
    ))
}

/// What the region in `request` holds (*Copy a graphic*, *Save a graphic*,
/// `graphic.rs`): how many pictures and drawings, whether one stored picture,
/// whether an SVG can be made, and the PNG's size. Nothing is exported.
///
/// A `hit` request is a click: the answer names the graphic under it and its
/// rectangle, for the window to outline. Any other format is described.
#[tauri::command]
pub async fn graphic_find(
    service: tauri::State<'_, crate::render::RenderService>,
    doc: u32,
    request: crate::graphic::GraphicRequest,
) -> Result<crate::graphic::GraphicFound, String> {
    use crate::graphic::GraphicFormat;
    let format = match request.format {
        GraphicFormat::Hit => GraphicFormat::Hit,
        _ => GraphicFormat::Describe,
    };
    let request = crate::graphic::GraphicRequest { format, ..request };
    Ok(graphic(&service, doc, request).await?.1)
}

/// Saves the graphic in `request`'s region at `path`, in the format the
/// request names, and answers what was saved. The webview names the region,
/// the format and the file; the bytes are the worker's.
#[tauri::command]
pub async fn graphic_save(
    service: tauri::State<'_, crate::render::RenderService>,
    doc: u32,
    request: crate::graphic::GraphicRequest,
    path: String,
) -> Result<crate::graphic::GraphicFound, String> {
    use crate::graphic::GraphicFormat;
    use crate::region::Kind;
    if request.format == GraphicFormat::Describe {
        return Err(said!("The graphic was not saved: no format was chosen."));
    }
    let (bytes, found) = graphic(&service, doc, request)
        .await
        .map_err(|why| said!("The graphic was not saved: {why}"))?;
    let kind = match found.extension.as_str() {
        "jpg" => Kind::Jpeg,
        "svg" => Kind::Svg,
        _ => Kind::Png,
    };
    tauri::async_runtime::spawn_blocking(move || {
        crate::region::write_picture(std::path::Path::new(&path), &bytes, kind)
    })
    .await
    .map_err(|e| said!("The graphic was not saved: {why}", why = e))??;
    Ok(found)
}

/// The graphic in `request`'s region as a PNG, for the web view to put on the
/// clipboard on Windows, as *Copy a region as a picture* does there. The
/// reply is the PNG's bytes, raw.
#[tauri::command]
pub async fn graphic_png(
    service: tauri::State<'_, crate::render::RenderService>,
    doc: u32,
    request: crate::graphic::GraphicRequest,
) -> Result<tauri::ipc::Response, String> {
    let request = crate::graphic::GraphicRequest {
        format: crate::graphic::GraphicFormat::Png,
        ..request
    };
    let (png, _) = graphic(&service, doc, request)
        .await
        .map_err(|why| said!("The graphic was not copied: {why}"))?;
    Ok(tauri::ipc::Response::new(png))
}

/// Copies the graphic in `request`'s region to the clipboard as a PNG, on
/// macOS and Linux, for [`region_copy`]'s reason, and answers what it held.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tauri::command]
pub async fn graphic_copy(
    #[cfg_attr(target_os = "macos", allow(unused_variables))] app: tauri::AppHandle,
    service: tauri::State<'_, crate::render::RenderService>,
    doc: u32,
    request: crate::graphic::GraphicRequest,
) -> Result<crate::graphic::GraphicFound, String> {
    let request = crate::graphic::GraphicRequest {
        format: crate::graphic::GraphicFormat::Png,
        ..request
    };
    let (png, found) = graphic(&service, doc, request)
        .await
        .map_err(|why| said!("The graphic was not copied: {why}"))?;
    #[cfg(target_os = "macos")]
    let copied = clipboard_png(&png);
    #[cfg(target_os = "linux")]
    let copied = clipboard_png(&app, png).await;
    copied.map_err(|why| said!("The graphic was not copied: {why}"))?;
    Ok(found)
}

/// The Windows answer: the web view copies the graphic, from [`graphic_png`].
#[cfg(windows)]
#[tauri::command]
pub async fn graphic_copy(
    doc: u32,
    request: crate::graphic::GraphicRequest,
) -> Result<crate::graphic::GraphicFound, String> {
    let _ = (doc, request);
    Err(said!(
        "The graphic is copied by the web view on this platform."
    ))
}

async fn graphic(
    service: &crate::render::RenderService,
    doc: u32,
    request: crate::graphic::GraphicRequest,
) -> Result<crate::render::Graphic, String> {
    let (reply, rx) = super::reply_channel();
    service.graphic(doc, request, reply);
    super::await_reply::<_, String>("graphic", rx).await
}

/// *Copy page for PowerPoint*: one page drawn in a worker as a Windows
/// metafile with its words as text (`pagecopy.rs`), put on the clipboard as
/// `CF_ENHMETAFILE`. PowerPoint pastes it as a picture that *Ungroup* turns
/// into shapes and text boxes. The reply is how many texts a clip or a cover hid and the
/// copy left out, which the window says when it is not 0.
#[cfg(windows)]
#[tauri::command]
pub async fn page_copy_powerpoint(
    window: tauri::WebviewWindow,
    edits: tauri::State<'_, edits::Edits>,
    service: tauri::State<'_, crate::render::RenderService>,
    doc: u32,
    page: u32,
    crop: Option<[f32; 4]>,
    turns: u8,
) -> Result<u32, String> {
    edits.require_saved_page_copy(doc)?;
    let (reply, rx) = super::reply_channel();
    service.page_copy(doc, page, crop, turns, reply);
    let (emf, left_out) = super::await_reply::<_, String>("page copy", rx)
        .await
        .map_err(|why| said!("The page was not copied: {why}"))?;
    let owner = window
        .hwnd()
        .map_err(|e| said!("The page was not copied: {why}", why = e))?
        .0 as isize;
    tauri::async_runtime::spawn_blocking(move || crate::pagecopy::clipboard(owner, &emf))
        .await
        .map_err(|e| said!("The page was not copied: {why}", why = e))?
        .map_err(|why| said!("The page was not copied: {why}"))?;
    Ok(left_out)
}

/// The other platforms have no metafile to put on a clipboard.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tauri::command]
pub async fn page_copy_powerpoint(
    doc: u32,
    page: u32,
    crop: Option<[f32; 4]>,
    turns: u8,
) -> Result<u32, String> {
    let _ = (doc, page, crop, turns);
    // windows-only: page-copy
    Err(said!("A page is copied for PowerPoint on Windows only."))
}

/// Saves the embedded file at `index` of the open document to `path`
/// (*Save an attachment*), and answers how many bytes it holds.
///
/// The selected index belongs to the open document. Only a snapshot that matches
/// its opening fingerprint can supply the bytes sent to the attachment worker.
#[tauri::command]
pub async fn attachment_save(
    app: tauri::AppHandle,
    edits: tauri::State<'_, edits::Edits>,
    service: tauri::State<'_, crate::render::RenderService>,
    doc: u32,
    source: String,
    index: usize,
    path: String,
) -> Result<usize, String> {
    let edits = edits.inner().clone();
    let password = super::password_for(&service, doc, "attachment_save").await;
    let outside = super::outside_of(&app, service.backend());
    tauri::async_runtime::spawn_blocking(move || {
        let expected = edits
            .opened_as(doc)
            .flatten()
            .ok_or_else(|| said!("Reopen the document before saving an attachment"))?;
        crate::attachments::save(
            std::path::Path::new(&source),
            &expected,
            index,
            std::path::Path::new(&path),
            password.as_deref(),
            &*outside,
        )
    })
    .await
    .map_err(|e| said!("The attachment was not saved: {e}"))?
}

/// A region rendered and PNG-encoded by a worker: one tile, named as the
/// `tile` scheme names one without the origin, and bounded by that scheme's
/// parser (`protocol::parse_spec`), so at most the 16 MiB the tile mapping
/// holds. The webview sends no pixels.
async fn region_png(service: &crate::render::RenderService, tile: &str) -> Result<Vec<u8>, String> {
    let mut request = crate::protocol::parse_spec(tile)?;
    request.format = crate::render::TileFormat::Png;
    request.rid = 0;
    let (reply, rx) = super::reply_channel();
    service.tile(request, reply);
    match super::await_reply::<_, String>("region", rx).await? {
        crate::render::TileOutcome::Rendered(tile) => Ok(tile.bytes),
        crate::render::TileOutcome::Abandoned => Err(said!("its render was abandoned.")),
    }
}

fn check_picture_length(length: usize) -> Result<(), String> {
    if length as u64 > crate::signature_import::PICTURE.bytes {
        return Err(said!(
            "the picture was not used: {why}",
            why = crate::signature_import::PICTURE.invalid
        ));
    }
    Ok(())
}

/// A file read one byte past the limit, or a paste preflighted before cloning.
fn decoded(outside: &dyn save::Outside, bytes: &[u8]) -> Result<tauri::ipc::Response, String> {
    check_picture_length(bytes.len())?;
    let (image, aspect) = outside
        .picture(bytes)
        .map_err(|why| said!("the picture was not used: {why}", why = why.message))?;
    Ok(tauri::ipc::Response::new(picture_reply(&image, aspect)))
}

/// A decoded picture as the webview reads it: width and height as four bytes
/// each, its display aspect as a little-endian f64, then the pixels.
fn picture_reply(image: &crate::signature::Image, aspect: f64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + image.rgba.len());
    out.extend_from_slice(&image.width.to_le_bytes());
    out.extend_from_slice(&image.height.to_le_bytes());
    out.extend_from_slice(&aspect.to_le_bytes());
    out.extend_from_slice(&image.rgba);
    out
}

/// A picture's pixels, as bytes: four per pixel, top row first. The size is
/// in the mark's view.
#[tauri::command]
pub async fn annot_picture_pixels(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
    mark: u64,
) -> Result<tauri::ipc::Response, String> {
    let image = edits.picture_pixels(doc, mark)?;
    Ok(tauri::ipc::Response::new(image.rgba.clone()))
}

/// Steps the edit journal back one command.
#[tauri::command]
pub async fn edit_undo(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
) -> Result<edits::EditState, String> {
    edits.undo(doc)
}

/// Steps the edit journal forward one command.
#[tauri::command]
pub async fn edit_redo(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
) -> Result<edits::EditState, String> {
    edits.redo(doc)
}

/// The edit state of an open document.
///
/// Asked for once after an open, so the frontend starts from the model's answer
/// rather than from an assumption that a freshly opened document is unedited.
/// Those are the same thing today and will not be once a session can carry
/// edits, and the difference is invisible until it is wrong.
#[tauri::command]
pub async fn edit_state(
    edits: tauri::State<'_, edits::Edits>,
    doc: u32,
) -> Result<edits::EditState, String> {
    edits.state(doc)
}
