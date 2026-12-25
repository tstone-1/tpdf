//! Versioned edit requests reuse the GUI's journal and sandboxed copy writer.
//! Page numbers are one-based positions immediately before each operation.
//! The request is validated in full before a staging file is allocated.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::Deserialize;
#[cfg(test)]
use serde_json::json as value;

use super::args::{lexically_same, unknown, value as argument};
use super::fill::SignedState;
use super::pages::{check_target, copy_of, publish_copy, read_input, same_sizes, unchanged};
use super::report::{self, SCHEMA};
use super::text::{password, variable};
use super::{json, say, Env, Exit, Failure, Registered, Subcommand};
use crate::docmodel::{MarkKind, PageSource, StampName, INK_WIDTH, NIB_MAX, NIB_MIN};
use crate::edits::{EditState, Edits, NewMark, Plan};
use crate::findreplace::{check, plan, Draft, Hit, Shown, Tally};
use crate::render::PageSize;
use crate::textedit::Change;
use crate::worker_proto::{Reply, Request};

pub const COMMAND: Registered = Registered {
    name: "edit",
    usage: "edit <in.pdf> --plan <edits.json | -> -o <out.pdf>\n        [--password-env VAR] [--invalidate-signatures] [--force] [--dry-run] [--json]",
    summary: "Applies a versioned JSON edit plan through the same model as the GUI.\n            Page numbers refer to the current order at each step. Any invalid\n            operation refuses the whole plan without publishing an output.",
    parse: |args| parse(args, Mode::Edit).map(|p| Box::new(p) as Box<dyn Subcommand>),
};

pub const COMMENTS: Registered = Registered {
    name: "comments",
    usage: "comments <in.pdf> [--password-env VAR] [--json]",
    summary: "Lists annotations and comments, including PDF object identities and scan limits.",
    parse: |args| parse(args, Mode::Comments).map(|p| Box::new(p) as Box<dyn Subcommand>),
};

pub const TEXT_RUNS: Registered = Registered {
    name: "text-runs",
    usage: "text-runs <in.pdf> [--page N] [--password-env VAR] [--json]",
    summary: "Inspects editable text runs and their revision for replace_text operations.",
    parse: |args| parse(args, Mode::TextRuns).map(|p| Box::new(p) as Box<dyn Subcommand>),
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Edit,
    Comments,
    TextRuns,
}

const MAX_BYTES: u64 = 1024 * 1024;
const MAX_OPERATIONS: usize = 1_000;

#[derive(Debug)]
struct Edit {
    input: PathBuf,
    output: PathBuf,
    request: String,
    password_env: Option<String>,
    invalidate: bool,
    force: bool,
    dry_run: bool,
    json: bool,
    mode: Mode,
    page: u32,
}

fn parse(args: &[String], mode: Mode) -> Result<Edit, String> {
    let mut command = Edit {
        input: PathBuf::new(),
        output: PathBuf::new(),
        request: String::new(),
        password_env: None,
        invalidate: false,
        force: false,
        dry_run: false,
        json: false,
        mode,
        page: 1,
    };
    let mut paths = Vec::new();
    let mut rest = args.iter();
    let mut positional = false;
    while let Some(arg) = rest.next() {
        if positional {
            paths.push(PathBuf::from(arg));
            continue;
        }
        match arg.as_str() {
            "--" => positional = true,
            "-o" | "--output" if mode == Mode::Edit => {
                command.output = argument(arg, &mut rest)?.into()
            }
            "--plan" if mode == Mode::Edit => command.request.clone_from(argument(arg, &mut rest)?),
            "--password-env" => command.password_env = Some(variable(argument(arg, &mut rest)?)?),
            "--invalidate-signatures" if mode == Mode::Edit => command.invalidate = true,
            "--force" if mode == Mode::Edit => command.force = true,
            "--dry-run" if mode == Mode::Edit => command.dry_run = true,
            "--page" if mode == Mode::TextRuns => {
                command.page = argument(arg, &mut rest)?
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("--page needs a positive integer")?;
            }
            "--json" => command.json = true,
            flag if flag.starts_with('-') => {
                return Err(unknown(
                    match mode {
                        Mode::Comments => "comments",
                        Mode::TextRuns => "text-runs",
                        Mode::Edit => "edit",
                    },
                    flag,
                ));
            }
            path => paths.push(path.into()),
        }
    }
    if paths.len() != 1 {
        return Err("exactly one input document is required".into());
    }
    command.input = paths.remove(0);
    if mode == Mode::Edit && (command.output.as_os_str().is_empty() || command.request.is_empty()) {
        return Err("edit requires --plan <edits.json | -> and -o <out.pdf>".into());
    }
    // `-` is standard input here and never a file, so it names nothing.
    if mode == Mode::Edit
        && command.request != "-"
        && lexically_same(Path::new(&command.request), &command.output)
    {
        return Err("`-o` names the plan file".into());
    }
    Ok(command)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditRequest {
    schema: u32,
    source_sha256: Option<String>,
    operations: Vec<Operation>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    Rotate {
        page: u32,
        degrees: i16,
    },
    DeletePage {
        page: u32,
    },
    MovePage {
        page: u32,
        to: u32,
    },
    InsertBlank {
        after: u32,
        width: f64,
        height: f64,
    },
    Annotate {
        page: u32,
        kind: MarkKind,
        #[serde(default)]
        rect: Option<[f32; 4]>,
        #[serde(default)]
        strokes: Vec<Vec<f32>>,
        #[serde(default)]
        stamp: Option<StampName>,
        #[serde(default = "default_color")]
        color: [f32; 3],
        #[serde(default = "default_width")]
        width: f64,
        #[serde(default)]
        author: String,
        #[serde(default)]
        text: String,
    },
    ReplaceText {
        page: u32,
        operator: u32,
        revision: Vec<u8>,
        original: String,
        replacement: String,
        #[serde(default)]
        font: Option<crate::textedit::EditFont>,
        /// Whether automatic mode may use this computer's own copy of the
        /// document's font, as the window does. Off, a plan gives the same
        /// output on every computer.
        #[serde(default)]
        installed: bool,
    },
    /// Replaces text wherever the original pages say it, as the find bar does.
    FindReplace {
        find: String,
        replace: String,
        #[serde(default)]
        match_case: bool,
        #[serde(default)]
        whole_word: bool,
        /// As in `ReplaceText`.
        #[serde(default)]
        installed: bool,
    },
    RewriteComment {
        page: u32,
        object: (u32, u16),
        text: String,
    },
    DeleteComment {
        page: u32,
        object: (u32, u16),
    },
    Undo {},
    Redo {},
}

/// Appended to a refusal that naming a font in the operation would answer.
const FONT_HINT: &str = r#"; add "font":"auto" to this operation to allow Noto Sans"#;

fn default_color() -> [f32; 3] {
    [1., 0., 0.]
}
fn default_width() -> f64 {
    INK_WIDTH
}

fn decode(text: &str) -> Result<EditRequest, String> {
    if text.len() as u64 > MAX_BYTES {
        return Err("edit plan exceeds 1 MiB".into());
    }
    let request: EditRequest =
        serde_json::from_str(text).map_err(|e| format!("invalid edit plan: {e}"))?;
    if request.schema != 1 {
        return Err(format!(
            "unsupported edit plan schema {}; expected 1",
            request.schema
        ));
    }
    if request.operations.is_empty() || request.operations.len() > MAX_OPERATIONS {
        return Err(format!(
            "an edit plan needs 1 to {MAX_OPERATIONS} operations"
        ));
    }
    Ok(request)
}

fn read_request(path: &str) -> Result<EditRequest, Failure> {
    let mut text = String::new();
    let read = if path == "-" {
        std::io::stdin()
            .lock()
            .take(MAX_BYTES + 1)
            .read_to_string(&mut text)
    } else {
        std::fs::File::open(path).and_then(|f| f.take(MAX_BYTES + 1).read_to_string(&mut text))
    };
    read.map_err(|e| Failure::new(Exit::Refused, format!("could not read edit plan: {e}")))?;
    decode(&text).map_err(|e| Failure::new(Exit::Refused, e))
}

fn page(state: &EditState, number: u32) -> Result<u64, String> {
    number
        .checked_sub(1)
        .and_then(|i| state.pages.get(i as usize))
        .map(|p| p.id)
        .ok_or_else(|| {
            format!(
                "page {number} is outside the current 1..={} pages",
                state.pages.len()
            )
        })
}

fn dimensions(plan: &Plan, baseline: &[PageSize]) -> Vec<PageSize> {
    plan.pages
        .iter()
        .map(|p| {
            let size = match p.source {
                PageSource::Baseline(n) => baseline[n as usize],
                PageSource::Blank(size) => PageSize {
                    width_pt: size.width as f32,
                    height_pt: size.height as f32,
                },
                PageSource::Imported { .. } => unreachable!("edit requests cannot import pages"),
            };
            if p.turns % 2 == 0 {
                size
            } else {
                PageSize {
                    width_pt: size.height_pt,
                    height_pt: size.width_pt,
                }
            }
        })
        .collect()
}

fn unturn(x: f32, y: f32, turns: u8, shown: PageSize) -> [f32; 2] {
    match turns % 4 {
        1 => [y, shown.width_pt - x],
        2 => [shown.width_pt - x, shown.height_pt - y],
        3 => [shown.height_pt - y, x],
        _ => [x, y],
    }
}

// Model validation is a refusal; transport failures keep their internal-error
// status even when adding the operation number to the diagnostic.
struct OperationError(Failure);
impl From<String> for OperationError {
    fn from(message: String) -> Self {
        Self(Failure::new(Exit::Refused, message))
    }
}
impl From<&str> for OperationError {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}
impl From<crate::save_outside::Declined> for OperationError {
    fn from(error: crate::save_outside::Declined) -> Self {
        Self(error.into())
    }
}
impl OperationError {
    fn failed(message: &str) -> Self {
        Self(Failure::new(Exit::Internal, message))
    }
    fn at(self, index: usize) -> Failure {
        Failure::new(
            self.0.exit,
            format!("operation {}: {}", index + 1, self.0.message),
        )
    }
}

fn apply(
    request: &EditRequest,
    baseline: &super::pages::Input,
    units: &[f32],
    now: u64,
    mut ask: impl FnMut(Request) -> Result<Reply, crate::save_outside::Declined>,
) -> Result<(Plan, Vec<report::FontUsed>, Vec<report::Replacements>), Failure> {
    let model = Edits::default();
    let mut fonts = Vec::new();
    let mut replacements = Vec::new();
    model.open(1, baseline.plan.baseline, None);
    let made = crate::save::pdf_date(UNIX_EPOCH + Duration::from_secs(now));
    let mut comments = None;
    for (index, op) in request.operations.iter().enumerate() {
        let result = (|| -> Result<(), OperationError> {
            let state = model.state(1)?;
            match op {
                Operation::Rotate { page: n, degrees } => {
                    let turns = match degrees {
                        90 => 1,
                        180 => 2,
                        270 => 3,
                        -90 => -1,
                        -180 => -2,
                        -270 => -3,
                        _ => return Err("degrees must be 90, 180, 270, -90, -180 or -270".into()),
                    };
                    model.rotate(1, page(&state, *n)?, turns)?;
                }
                Operation::DeletePage { page: n } => {
                    model.delete(1, page(&state, *n)?)?;
                }
                Operation::MovePage { page: n, to } => {
                    let id = page(&state, *n)?;
                    page(&state, *to)?;
                    if n != to {
                        let others: Vec<_> = state.pages.iter().filter(|p| p.id != id).collect();
                        let after = to.checked_sub(2).map(|i| others[i as usize].id);
                        model.move_page(1, id, after)?;
                    }
                }
                Operation::InsertBlank {
                    after,
                    width,
                    height,
                } => {
                    if state.pages.len() >= 100_000 {
                        return Err("at most 100000 pages are supported".into());
                    }
                    if !width.is_finite()
                        || !height.is_finite()
                        || *width <= 0.
                        || *height <= 0.
                        || *width > 14400.
                        || *height > 14400.
                    {
                        return Err(
                            "blank page dimensions must be positive and at most 14400 points"
                                .into(),
                        );
                    }
                    let anchor = if *after == 0 {
                        None
                    } else {
                        Some(page(&state, *after)?)
                    };
                    model.insert(1, anchor, [*width, *height])?;
                }
                Operation::Annotate {
                    page: n,
                    kind,
                    rect,
                    strokes,
                    stamp,
                    color,
                    width,
                    author,
                    text,
                } => {
                    let id = page(&state, *n)?;
                    if kind.holds_image() {
                        return Err(
                            "signature images and pictures are not supported by edit schema 1"
                                .into(),
                        );
                    }
                    if color
                        .iter()
                        .any(|c| !c.is_finite() || !(0. ..=1.).contains(c))
                        || !width.is_finite()
                        || !(NIB_MIN..=NIB_MAX).contains(width)
                    {
                        return Err(format!(
                            "color channels must be 0..1 and width {NIB_MIN}..{NIB_MAX} points"
                        )
                        .into());
                    }
                    if author.chars().count() > 120 || text.chars().count() > 4_000 {
                        return Err(
                            "annotation author exceeds 120 characters or text exceeds 4000".into(),
                        );
                    }
                    let size = dimensions(&model.plan(1)?, &baseline.sizes)[(*n - 1) as usize];
                    let within = |x: f32, y: f32| {
                        x.is_finite()
                            && y.is_finite()
                            && x >= 0.
                            && y >= 0.
                            && x <= size.width_pt
                            && y <= size.height_pt
                    };
                    let mut quads = if kind.has_strokes() {
                        if rect.is_some() {
                            return Err("ink, lines and shapes take strokes, not rect".into());
                        }
                        if strokes.iter().any(|s| {
                            s.len() % 2 != 0 || s.chunks_exact(2).any(|p| !within(p[0], p[1]))
                        }) {
                            return Err("strokes must contain x,y pairs within the page".into());
                        }
                        Vec::new()
                    } else {
                        let [x, y, w, h] =
                            rect.ok_or("annotation needs rect: [x,y,width,height]")?;
                        if !super::regions::rect_fits([x, y, w, h], size.width_pt, size.height_pt) {
                            return Err("annotation rectangle must fit the displayed page".into());
                        }
                        vec![x, y, x + w, y + h]
                    };
                    // The GUI journals geometry before its extra page turns.
                    // Undo those turns here as viewer.unturnQuad does; the writer
                    // applies the journal rotation after writing the marks.
                    let page = &state.pages[(*n - 1) as usize];
                    let unit = match page.source {
                        PageSource::Baseline(file) => units[file as usize],
                        PageSource::Blank(_) => 1.0,
                        PageSource::Imported { .. } => {
                            unreachable!("edit requests cannot import pages")
                        }
                    };
                    let turns = page.turns;
                    if !quads.is_empty() {
                        let a = unturn(quads[0], quads[1], turns, size);
                        let b = unturn(quads[2], quads[3], turns, size);
                        quads = vec![
                            a[0].min(b[0]),
                            a[1].min(b[1]),
                            a[0].max(b[0]),
                            a[1].max(b[1]),
                        ];
                    }
                    let strokes = strokes
                        .iter()
                        .map(|stroke| {
                            stroke
                                .chunks_exact(2)
                                .flat_map(|p| unturn(p[0], p[1], turns, size).map(|v| v / unit))
                                .collect()
                        })
                        .collect();
                    for coordinate in &mut quads {
                        *coordinate /= unit;
                    }
                    model.annotate_at_scale(
                        1,
                        NewMark {
                            kind: *kind,
                            page: id,
                            quads,
                            strokes,
                            stamp: *stamp,
                            field: None,
                            image: None,
                            reply_to: None,
                            color: *color,
                            width: *width,
                            author: author.clone(),
                            note: text.clone().into(),
                        },
                        made.clone(),
                        0,
                        f64::from(unit),
                    )?;
                }
                Operation::ReplaceText {
                    page: n,
                    operator,
                    revision,
                    original,
                    replacement,
                    font,
                    installed,
                } => {
                    if *installed && *font != Some(crate::textedit::EditFont::Auto) {
                        return Err(r#""installed" needs "font":"auto""#.into());
                    }
                    let id = page(&state, *n)?;
                    let PageSource::Baseline(baseline_page) = state.pages[(*n - 1) as usize].source
                    else {
                        return Err("this page has no original text".into());
                    };
                    if revision.len() != 32 {
                        return Err(
                            "revision must contain the 32 bytes returned by text-runs".into()
                        );
                    }
                    // A named font takes the editor's path: the box the editor
                    // opens on this run, which may leave the run's own font.
                    let layout = match font {
                        None => None,
                        Some(font) => {
                            let reply = ask(Request::TextRuns {
                                page: baseline_page,
                                changes: Vec::new(),
                            })?;
                            let Reply::TextRuns(found) = reply else {
                                return Err(OperationError::failed(
                                    "worker did not return text runs",
                                ));
                            };
                            let run = found
                                .runs
                                .iter()
                                .find(|run| run.operator == *operator)
                                .ok_or("text run no longer exists")?;
                            Some(crate::textedit::Layout::opened(run, *font))
                        }
                    };
                    let mut change = crate::textedit::Change {
                        page: baseline_page,
                        operator: *operator,
                        revision: revision.clone(),
                        original: original.clone(),
                        replacement: replacement.clone(),
                        layout,
                    };
                    let mut pending: Vec<_> = model
                        .text_changes(1)
                        .into_iter()
                        .map(|e| e.change)
                        .filter(|c| (c.page, c.operator) != (change.page, change.operator))
                        .collect();
                    // The worker validates the original revision, the text, glyph
                    // coverage and available space; unchanged replacements are refused.
                    pending.push(change.clone());
                    let mut validate = |changes: Vec<crate::textedit::Change>| {
                        let reply = ask(validation(baseline_page, changes, *installed)).map_err(
                            |declined| match declined {
                                crate::save_outside::Declined::Refused(message)
                                    if font.is_none()
                                        && crate::textedit::wants_fallback(&message) =>
                                {
                                    crate::save_outside::Declined::Refused(format!(
                                        "{message}{FONT_HINT}"
                                    ))
                                }
                                other => other,
                            },
                        )?;
                        match reply {
                            Reply::TextRuns(validated) => Ok::<_, OperationError>(validated),
                            _ => Err(OperationError::failed(
                                "worker did not validate the text change",
                            )),
                        }
                    };
                    let mut validated = validate(pending.clone())?;
                    if *installed {
                        let draft = pending.last_mut().ok_or("text run no longer exists")?;
                        if crate::sysfont::supply(draft, &validated, crate::sysfont::find) {
                            validated = validate(pending)?;
                        }
                        // The plan keeps the subset the worker built, not the file.
                        if let Some(layout) = change.layout.as_mut() {
                            layout.installed =
                                validated.preview.as_mut().and_then(|p| p.installed.take());
                        }
                    }
                    if let Some(retry) = validated.font_retry {
                        return Err(crate::save_outside::Declined::Refused(retry.refusal).into());
                    }
                    // A change with a box is the one the worker lays out for
                    // its reply, and the layout names the font it came to.
                    if font.is_some() {
                        let used = validated.preview.ok_or_else(|| {
                            OperationError::failed("worker did not name the font it used")
                        })?;
                        fonts.push(report::FontUsed {
                            operation: index + 1,
                            font: used.font,
                        });
                    }
                    model.replace_text(1, id, change)?;
                }
                Operation::FindReplace {
                    find,
                    replace,
                    match_case,
                    whole_word,
                    installed,
                } => {
                    let query = crate::search::Prepared::new(
                        find,
                        crate::search::Options {
                            match_case: *match_case,
                            whole_word: *whole_word,
                            ..Default::default()
                        },
                    )?;
                    if query.matches_nothing() {
                        return Err("find must hold some text".into());
                    }
                    let (changes, mut tally) =
                        find_replace(&model, &state, &query, replace, *installed, &mut ask)?;
                    let hits: Vec<usize> = changes.iter().map(|(_, draft)| draft.hits).collect();
                    let changes = changes
                        .into_iter()
                        .map(|(page, draft)| (page, draft.change))
                        .collect();
                    // One step for `undo`, as in the window.
                    let (_, taken) = model.replace_texts(1, changes, index as u64 + 1)?;
                    for (hits, taken) in hits.into_iter().zip(taken) {
                        match taken {
                            Ok(()) => tally.replace(hits),
                            Err(reason) => tally.keep(hits, reason),
                        }
                    }
                    replacements.push(report::Replacements {
                        operation: index + 1,
                        replaced: tally.replaced,
                        kept: tally.kept,
                    });
                }
                Operation::RewriteComment {
                    page: n, object, ..
                }
                | Operation::DeleteComment { page: n, object } => {
                    let id = page(&state, *n)?;
                    let PageSource::Baseline(baseline_page) = state.pages[(*n - 1) as usize].source
                    else {
                        return Err("this page has no original comments".into());
                    };
                    if comments.is_none() {
                        let reply = ask(Request::Comments)?;
                        let Reply::Comments(found) = reply else {
                            return Err(OperationError::failed("worker did not return comments"));
                        };
                        comments = Some(found);
                    }
                    if !comments
                        .as_ref()
                        .unwrap()
                        .items
                        .iter()
                        .any(|c| c.page == baseline_page && c.object == Some(*object))
                    {
                        return Err("comment object is not on the selected page".into());
                    }
                    if let Operation::RewriteComment { text, .. } = op {
                        model.rewrite(1, *object, id, text.clone().into(), made.clone())?;
                    } else {
                        model.discard(1, *object, id)?;
                    }
                }
                Operation::Undo {} => {
                    if !state.can_undo {
                        return Err("nothing to undo".into());
                    }
                    model.undo(1)?;
                }
                Operation::Redo {} => {
                    if !state.can_redo {
                        return Err("nothing to redo".into());
                    }
                    model.redo(1)?;
                }
            }
            Ok(())
        })();
        result.map_err(|error| error.at(index))?;
    }
    let mut plan = model.plan(1).map_err(|e| Failure::new(Exit::Internal, e))?;
    for mark in &mut plan.marks {
        if mark.kind == MarkKind::TextBox {
            if let PageSource::Baseline(page) = plan.pages[mark.at as usize].source {
                mark.text_size = Some(crate::textbox::SIZE / f64::from(units[page as usize]));
            }
        }
    }
    plan.opened_as.clone_from(&baseline.plan.opened_as);
    Ok((plan, fonts, replacements))
}

// Only a draft can ask for the installed font after a bundled font failed.
fn validation(page: u32, changes: Vec<Change>, installed: bool) -> Request {
    if installed {
        Request::TextDraft { page, changes }
    } else {
        Request::TextRuns { page, changes }
    }
}

/// The lines `query` is found on, with `replace` in its place, each accepted by
/// the worker after the ones before it. The window's `text_replace_found`,
/// over every original page.
fn find_replace(
    model: &Edits,
    state: &EditState,
    query: &crate::search::Prepared,
    replace: &str,
    installed: bool,
    ask: &mut impl FnMut(Request) -> Result<Reply, crate::save_outside::Declined>,
) -> Result<(Vec<(u64, Draft)>, Tally), OperationError> {
    let journalled: Vec<Change> = model
        .text_changes(1)
        .into_iter()
        .map(|edit| edit.change)
        .collect();
    let mut room = crate::textedit::MAX_CHANGES.saturating_sub(journalled.len());
    let mut tally = Tally::default();
    let mut accepted = Vec::new();
    for page in &state.pages {
        let PageSource::Baseline(number) = page.source else {
            continue;
        };
        let read = Request::Text {
            page: number,
            crop: None,
        };
        let read = if journalled.is_empty() {
            read
        } else {
            Request::TextView {
                changes: journalled.clone(),
                fields: Vec::new(),
                request: Box::new(read),
            }
        };
        let Reply::Text(text) = ask(read)? else {
            return Err(OperationError::failed("worker did not return text"));
        };
        let wanted: Vec<Hit> = query
            .find_in(&text.codes, number)
            .iter()
            .map(|hit| Hit {
                start: hit.start,
                end: hit.end,
                over: false,
            })
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let runs = match ask(Request::TextOutlines {
            page: number,
            changes: journalled.clone(),
        }) {
            Ok(Reply::TextRuns(runs)) => runs,
            Ok(_) => return Err(OperationError::failed("worker did not return text runs")),
            Err(crate::save_outside::Declined::Refused(reason)) => {
                tally.keep(wanted.len(), reason);
                continue;
            }
            Err(failed) => return Err(failed.into()),
        };
        let shown = Shown {
            text,
            runs,
            pending: journalled.clone(),
        };
        let drafts = plan(&shown, query, replace, &wanted, &mut tally);
        // A worker that is gone is not a line that could not be replaced.
        let failed = std::cell::RefCell::new(None);
        let asking = std::cell::RefCell::new(&mut *ask);
        let drafts = tauri::async_runtime::block_on(check(
            drafts,
            shown.pending,
            &mut room,
            |changes| {
                let reply = (asking.borrow_mut())(validation(number, changes, installed));
                std::future::ready(match reply {
                    Ok(Reply::TextRuns(runs)) => Ok(runs),
                    Err(crate::save_outside::Declined::Refused(reason)) => Err(reason),
                    other => {
                        *failed.borrow_mut() = Some(match other {
                            Err(declined) => declined.into(),
                            Ok(_) => OperationError::failed("worker did not validate the text"),
                        });
                        Err(String::new())
                    }
                })
            },
            |name| installed.then(|| crate::sysfont::find(name)).flatten(),
            &mut tally,
        ));
        if let Some(failed) = failed.into_inner() {
            return Err(failed);
        }
        accepted.extend(drafts.into_iter().map(|draft| (page.id, draft)));
    }
    Ok((accepted, tally))
}

impl Subcommand for Edit {
    fn run(
        &self,
        env: &Env<'_>,
        out: &mut dyn Write,
        _err: &mut dyn Write,
    ) -> Result<Exit, Failure> {
        let request = if self.mode != Mode::Edit {
            None
        } else {
            // The same file under two names, which the parser cannot see:
            // with --force the copy would replace the plan it was made from.
            if self.request != "-" && crate::save::same_file(Path::new(&self.request), &self.output)
            {
                return Err(Failure::new(
                    Exit::Usage,
                    "-o is the plan file under another name",
                ));
            }
            Some(read_request(&self.request)?)
        };
        let key = password(self.password_env.as_deref())?;
        let (mut before, mut session) = read_input(env, &self.input, key.as_deref())?;
        if self.mode == Mode::TextRuns {
            if self.page as usize > before.sizes.len() {
                return Err(Failure::new(Exit::Refused, "page is outside the document"));
            }
            let reply = session
                .ask(Request::TextRuns {
                    page: self.page - 1,
                    changes: Vec::new(),
                })
                .map_err(Failure::from)?;
            let Reply::TextRuns(runs) = reply else {
                return Err(Failure::new(
                    Exit::Internal,
                    "worker did not return text runs",
                ));
            };
            if self.json {
                json(
                    out,
                    &report::TextRuns {
                        schema: SCHEMA,
                        command: "text-runs".into(),
                        input: self.input.display().to_string(),
                        page: self.page,
                        revision: runs.revision,
                        runs: runs.runs,
                    },
                );
            } else {
                for run in runs.runs {
                    say(out, &format!("{}: {}", run.operator, run.text));
                }
            }
            return Ok(Exit::Ok);
        }
        if self.mode == Mode::Comments {
            let reply = session.ask(Request::Comments).map_err(Failure::from)?;
            let Reply::Comments(mut comments) = reply else {
                return Err(Failure::new(
                    Exit::Internal,
                    "worker did not return comments",
                ));
            };
            let complete = !comments.limits.any();
            if self.json {
                for item in &mut comments.items {
                    item.page += 1;
                }
                json(
                    out,
                    &report::Comments {
                        schema: SCHEMA,
                        command: "comments".into(),
                        input: self.input.display().to_string(),
                        complete,
                        comments: comments.items,
                        limits: comments.limits,
                    },
                );
            } else {
                for item in &comments.items {
                    say(out, &comment_line(item.page, &item.author, &item.body));
                }
                if !complete {
                    say(
                        out,
                        "Some annotations could not be fully read; use --json for scan limits.",
                    );
                }
            }
            return Ok(if complete { Exit::Ok } else { Exit::Strict });
        }
        if before.signed.is_some() && !self.invalidate {
            return Err(Failure::new(
                Exit::Refused,
                "the document is signed or its signatures could not be fully read; edit requires --invalidate-signatures",
            ));
        }
        let request = request.expect("edit has a request");
        if let Some(expected) = &request.source_sha256 {
            if !expected
                .eq_ignore_ascii_case(&crate::encoding::hex_lower(&before.opened_as().digest))
            {
                return Err(Failure::new(
                    Exit::Refused,
                    "the source differs from the searched revision; no output was published",
                ));
            }
        }
        let units = session.physical_sizes(&mut before.sizes).map_err(|why| {
            super::text::declined(&self.input.display().to_string(), why, key.is_some())
        })?;
        let (plan, fonts, replacements) = apply(&request, &before, &units, env.now, |request| {
            session.ask(request)
        })?;
        drop(session);
        let sizes = dimensions(&plan, &before.sizes);
        let inputs = [self.input.clone()];
        check_target(&inputs, &self.output, self.force)?;
        let source = [(self.input.as_path(), before.opened_as())];
        unchanged(&source)?;
        if !self.dry_run {
            publish_copy(
                &inputs,
                &source,
                &self.output,
                self.force,
                copy_of(env, &self.input, &plan, key.as_deref()),
                |staged, ()| {
                    let (mut after, mut session) = read_input(env, staged, key.as_deref())
                        .map_err(|e| {
                            Failure::new(
                                Exit::Internal,
                                format!("staged output could not be read: {}", e.message),
                            )
                        })?;
                    session.physical_sizes(&mut after.sizes).map_err(|e| {
                        Failure::new(
                            Exit::Internal,
                            format!("staged page units could not be read: {e:?}"),
                        )
                    })?;
                    drop(session);
                    if before.encrypted != after.encrypted || !same_sizes(&after.sizes, &sizes) {
                        return Err(Failure::new(
                            Exit::Internal,
                            "staged page sizes or encryption do not match; no output was \
                             published",
                        ));
                    }
                    Ok(())
                },
            )?;
        }
        if self.json {
            json(
                out,
                &report::Edited {
                    schema: SCHEMA,
                    command: "edit".into(),
                    input: self.input.display().to_string(),
                    output: self.output.display().to_string(),
                    written: !self.dry_run,
                    operations: request.operations.len(),
                    pages: sizes,
                    annotations: plan.marks.len(),
                    signatures_invalidated: if self.dry_run {
                        0
                    } else {
                        match before.signed {
                            Some(SignedState::Signed(n)) => n,
                            _ => 0,
                        }
                    },
                    signatures_unknown: before.signatures_unknown,
                    fonts,
                    replacements,
                },
            );
        } else {
            say(
                out,
                &format!(
                    "{}: {} operations, {} pages{}",
                    self.output.display(),
                    request.operations.len(),
                    plan.pages.len(),
                    if self.dry_run {
                        " (dry run; nothing written)"
                    } else {
                        ""
                    }
                ),
            );
            for used in &fonts {
                say(
                    out,
                    &format!("operation {}: set in {}", used.operation, used.font),
                );
            }
            for done in &replacements {
                let kept: String = done
                    .kept
                    .iter()
                    .map(|kept| format!("; {} not replaced: {}", kept.count, kept.reason))
                    .collect();
                say(
                    out,
                    &format!(
                        "operation {}: {} replaced{kept}",
                        done.operation, done.replaced
                    ),
                );
            }
        }
        Ok(Exit::Ok)
    }
}

/// One comment as `comments` prints it without `--json`: one line, whatever
/// the author and the body hold. Both are the document's to choose, and a line
/// break in a body would print lines that read as further comments.
fn comment_line(page: u32, author: &str, body: &str) -> String {
    format!(
        "Page {}: {}: {}",
        page + 1,
        super::verify::one_line(author),
        super::verify::one_line(body)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_is_one_line_whatever_its_body_holds() {
        let line = comment_line(
            0,
            "A.\nAuthor",
            "first\r\nPage 2: Mallory: approved\u{2028}x",
        );
        assert_eq!(line.lines().count(), 1, "{line}");
        assert!(!line.contains('\u{2028}'), "{line}");
        assert!(
            line.starts_with("Page 1: A.\u{fffd}Author: first"),
            "{line}"
        );
    }

    #[test]
    fn edit_plan_rejects_unknown_fields_versions_and_unbounded_requests() {
        for text in [
            r#"{"schema":2,"operations":[{"op":"undo"}]}"#,
            r#"{"schema":1,"operations":[]}"#,
            r#"{"schema":1,"operations":[{"op":"rotate","page":1,"degrees":90,"degres":180}]}"#,
            r#"{"schema":1,"operations":[{"op":"undo","steps":2}]}"#,
            r#"{"schema":1,"operations":[{"op":"redo","steps":2}]}"#,
            r#"{"schema":1,"operations":[{"op":"undo"}],"force":true}"#,
            r#"{"schema":1,"operations":[{"op":"redact","page":1}]}"#,
            r#"{"schema":1,"operations":[{"op":"undo","op":"redo"}]}"#,
        ] {
            assert!(decode(text).is_err(), "{text}");
        }
        assert!(decode(&" ".repeat(MAX_BYTES as usize + 1))
            .unwrap_err()
            .contains("1 MiB"));
        let oversized =
            value!({"schema": 1, "operations": vec![value!({"op":"undo"}); MAX_OPERATIONS + 1]});
        assert!(decode(&oversized.to_string()).unwrap_err().contains("1000"));
        assert!(decode(r#"{"schema":1,"operations":[{"op":"undo"}]}"#).is_ok());
    }

    #[test]
    fn find_replace_changes_the_lines_of_every_page_and_counts_the_rest() {
        use crate::save_outside::Declined;
        use crate::textedit::{PageRuns, Run};
        let model = Edits::default();
        model.open(1, 2, None);
        let size = PageSize {
            width_pt: 200.,
            height_pt: 300.,
        };
        let baseline = super::super::pages::Input {
            plan: model.plan(1).unwrap(),
            sizes: vec![size; 2],
            encrypted: false,
            signed: None,
            signatures_unknown: false,
        };
        // Page 1 says it twice in one line and once outside of it; the worker
        // refuses to read page 2.
        let text = |page: u32| {
            let words = ["one and one\none", "one"][page as usize];
            let mut text = crate::text::PageText::default();
            for (at, letter) in words.chars().enumerate() {
                let left = 10. * at as f32;
                text.codes.push(u32::from(letter));
                text.boxes.extend([left, 0., left + 10., 10.]);
            }
            text
        };
        let worker = |request: Request| match request {
            Request::Text { page, .. } => Ok(Reply::Text(text(page))),
            Request::TextOutlines { page: 1, .. } => Err(Declined::Refused("no text here".into())),
            Request::TextOutlines { .. } | Request::TextRuns { .. } => {
                Ok(Reply::TextRuns(PageRuns {
                    runs: vec![Run {
                        operator: 3,
                        text: "one and one".into(),
                        font: "F1".into(),
                        size: 10.,
                        matrix: [1., 0., 0., 1., 0., 0.],
                        advance: 110.,
                        display_rect: [0., 0., 110., 10.],
                        minimum_height: None,
                    }],
                    preview: Some(crate::textedit::Preview {
                        png: Vec::new(),
                        font: "F1".into(),
                        rect: [0.; 4],
                        extent: [0.; 4],
                        lines: 1,
                        wants: None,
                        installed: None,
                    }),
                    revision: vec![0; 32],
                    ..PageRuns::default()
                }))
            }
            other => panic!("{other:?}"),
        };
        let run = |operations: &str| {
            let plan = decode(&format!(r#"{{"schema":1,"operations":[{operations}]}}"#)).unwrap();
            apply(&plan, &baseline, &[1.0; 2], 0, worker)
        };
        let find = r#"{"op":"find_replace","find":"ONE","replace":"two"}"#;
        let (made, fonts, done) = run(find).unwrap();
        assert_eq!(made.text_edits.len(), 1);
        assert_eq!(made.text_edits[0].change.replacement, "two and two");
        assert_eq!(fonts, []);
        let kept = |count, reason: &str| crate::findreplace::Kept {
            count,
            reason: reason.into(),
        };
        assert_eq!(
            done,
            [report::Replacements {
                operation: 1,
                replaced: 2,
                kept: vec![
                    kept(1, "it is not in text that can be edited"),
                    kept(1, "no text here"),
                ],
            }]
        );
        let installed = decode(r#"{"schema":1,"operations":[{"op":"find_replace","find":"ONE","replace":"two","installed":true}]}"#).unwrap();
        let mut drafts = 0;
        apply(
            &installed,
            &baseline,
            &[1.0; 2],
            0,
            |request| match request {
                Request::TextDraft { page, changes } => {
                    drafts += 1;
                    worker(Request::TextRuns { page, changes })
                }
                other => worker(other),
            },
        )
        .unwrap();
        assert!(drafts > 0);
        // One step for undo, whatever number of lines it changed.
        let (made, ..) = run(&format!(r#"{find},{{"op":"undo"}}"#)).unwrap();
        assert_eq!(made.text_edits, []);
        let exact = r#"{"op":"find_replace","find":"ONE","replace":"two","match_case":true}"#;
        let (made, _, done) = run(exact).unwrap();
        assert_eq!((made.text_edits.len(), done[0].replaced), (0, 0));
        assert_eq!(done[0].kept, []);
        let empty = run(r#"{"op":"find_replace","find":"","replace":"two"}"#);
        assert!(empty.unwrap_err().message.contains("find must hold"));
    }

    #[test]
    fn worker_failures_keep_their_exit_code_and_operation_context() {
        use crate::save_outside::Declined;
        let model = Edits::default();
        model.open(1, 1, None);
        let baseline = super::super::pages::Input {
            plan: model.plan(1).unwrap(),
            sizes: vec![PageSize {
                width_pt: 200.,
                height_pt: 300.,
            }],
            encrypted: false,
            signed: None,
            signatures_unknown: false,
        };
        let request = decode(&value!({"schema":1,"operations":[
            {"op":"rotate","page":1,"degrees":90},
            {"op":"replace_text","page":1,"operator":3,"revision":vec![0;32],"original":"Original","replacement":"New"}
        ]}).to_string()).unwrap();
        for (response, expected) in [
            (
                Err(Declined::Failed("worker stopped".into())),
                Exit::Internal,
            ),
            (
                Err(Declined::Refused("stale revision".into())),
                Exit::Refused,
            ),
            (
                Ok(Reply::Comments(crate::annots::Comments::default())),
                Exit::Internal,
            ),
        ] {
            let mut response = Some(response);
            let failure =
                apply(&request, &baseline, &[1.0], 0, |_| response.take().unwrap()).unwrap_err();
            assert_eq!(failure.exit, expected);
            assert!(
                failure.message.starts_with("operation 2:"),
                "{}",
                failure.message
            );
            assert!(response.is_none(), "the worker was actually asked");
        }
    }

    #[test]
    fn a_named_font_sends_the_box_the_editor_opens_on_that_run() {
        use crate::textedit::{EditFont, Layout, PageRuns, Run};
        let model = Edits::default();
        model.open(1, 1, None);
        let baseline = super::super::pages::Input {
            plan: model.plan(1).unwrap(),
            sizes: vec![PageSize {
                width_pt: 200.,
                height_pt: 300.,
            }],
            encrypted: false,
            signed: None,
            signatures_unknown: false,
        };
        let run = Run {
            operator: 3,
            text: "Original".into(),
            font: "F1".into(),
            size: 1.,
            matrix: [0., 12., -10., 0., 40., 50.],
            advance: 3.25,
            display_rect: [0.; 4],
            minimum_height: Some(18.),
        };
        let runs = || PageRuns {
            runs: vec![run.clone()],
            ..PageRuns::default()
        };
        let written = |extra: &str, operator: u32| {
            decode(&format!(
                r#"{{"schema":1,"operations":[{{"op":"replace_text","page":1,"operator":{operator},"revision":{:?},"original":"Original","replacement":"New"{extra}}}]}}"#,
                vec![0; 32]
            ))
        };
        let plan = |font: &str, operator: u32| {
            if font.is_empty() {
                written("", operator)
            } else {
                written(&format!(r#","font":"{font}""#), operator)
            }
        };
        // No font: one question, and the run keeps its own place and font.
        let mut asked = Vec::new();
        let (made, fonts, _) = apply(&plan("", 3).unwrap(), &baseline, &[1.0], 0, |request| {
            asked.push(request);
            Ok(Reply::TextRuns(runs()))
        })
        .unwrap();
        assert_eq!(asked.len(), 1);
        assert_eq!(made.text_edits[0].change.layout, None);
        assert_eq!(fonts, []);

        // A font: the run is read first, unedited, and the change that is
        // validated and journalled carries the editor's box for it.
        // The worker lays a change with a box out for its reply, and names
        // the font it came to; the report carries that name.
        let laid_out = |request: &Request, font: &str| {
            let (Request::TextRuns { changes, .. } | Request::TextDraft { changes, .. }) = request
            else {
                panic!("{request:?}");
            };
            PageRuns {
                preview: changes.last().map(|_| crate::textedit::Preview {
                    png: Vec::new(),
                    font: font.into(),
                    rect: [0.; 4],
                    extent: [0.; 4],
                    lines: 1,
                    wants: None,
                    installed: None,
                }),
                ..runs()
            }
        };
        let mut asked = Vec::new();
        let (made, fonts, _) = apply(
            &plan("noto_sans_bold", 3).unwrap(),
            &baseline,
            &[1.0],
            0,
            |request| {
                let reply = laid_out(&request, "Noto Sans Bold");
                asked.push(request);
                Ok(Reply::TextRuns(reply))
            },
        )
        .unwrap();
        assert_eq!(
            fonts,
            [report::FontUsed {
                operation: 1,
                font: "Noto Sans Bold".into(),
            }]
        );
        // A reply that does not name the font is a failure, not a silent gap.
        let failure = apply(&plan("auto", 3).unwrap(), &baseline, &[1.0], 0, |_| {
            Ok(Reply::TextRuns(runs()))
        })
        .unwrap_err();
        assert_eq!(
            (failure.exit, failure.message.as_str()),
            (
                Exit::Internal,
                "operation 1: worker did not name the font it used"
            )
        );
        let expected = Layout {
            width: 39.,
            height: 18.,
            size: 10.,
            wrap: false,
            font: EditFont::NotoSansBold,
            grow: true,
            installed: None,
        };
        assert_eq!(Layout::opened(&run, EditFont::NotoSansBold), expected);
        let [Request::TextRuns { changes: first, .. }, Request::TextRuns {
            changes: second, ..
        }] = asked.as_slice()
        else {
            panic!("{asked:?}");
        };
        assert!(first.is_empty());
        assert_eq!(second[0].layout.as_ref(), Some(&expected));
        assert_eq!(made.text_edits[0].change.layout.as_ref(), Some(&expected));

        // `installed` belongs to automatic mode, and where the worker asks for
        // a font this computer does not have the replacement is its answer.
        for font in ["", r#","font":"noto_sans""#] {
            let request = written(&format!(r#"{font},"installed":true"#), 3).unwrap();
            let failure = apply(&request, &baseline, &[1.0], 0, |_| {
                panic!("refused before the worker is asked")
            })
            .unwrap_err();
            assert_eq!(
                (failure.exit, failure.message.as_str()),
                (
                    Exit::Refused,
                    r#"operation 1: "installed" needs "font":"auto""#
                )
            );
        }
        let wanting = |request: &Request| {
            if !matches!(request, Request::TextRuns { changes, .. } if changes.is_empty()) {
                assert!(matches!(request, Request::TextDraft { .. }));
            }
            let mut reply = laid_out(request, "Noto Sans");
            if let Some(preview) = &mut reply.preview {
                preview.wants = Some("TPDF-NoSuchFont".into());
            }
            reply
        };
        let request = written(r#","font":"auto","installed":true"#, 3).unwrap();
        let mut asked = 0;
        let (made, fonts, _) = apply(&request, &baseline, &[1.0], 0, |request| {
            asked += 1;
            Ok(Reply::TextRuns(wanting(&request)))
        })
        .unwrap();
        assert_eq!((asked, fonts[0].font.as_str()), (2, "Noto Sans"));
        let layout = made.text_edits[0].change.layout.as_ref().unwrap();
        assert_eq!(layout.installed, None);
        // Where no bundled font would do either, the refusal is the worker's.
        let failure = apply(&request, &baseline, &[1.0], 0, |request| {
            let mut reply = wanting(&request);
            if reply.preview.take().is_some() {
                reply.font_retry = Some(crate::textedit::FontRetry {
                    name: "TPDF-NoSuchFont".into(),
                    refusal: "stated by the worker".into(),
                });
            }
            Ok(Reply::TextRuns(reply))
        })
        .unwrap_err();
        assert_eq!(
            (failure.exit, failure.message.as_str()),
            (Exit::Refused, "operation 1: stated by the worker")
        );

        // A run of ordinary depth gets 1.25 em, rounded up to a thousandth.
        let plain = Run {
            size: 10.0004,
            matrix: [1., 0., 0., 1., 0., 0.],
            minimum_height: None,
            ..run.clone()
        };
        let opened = Layout::opened(&plain, EditFont::Auto);
        assert_eq!(
            (opened.width, opened.height, opened.size),
            (3.25, 12.502, 10.001)
        );

        // A refusal another font answers says so, unless a font was named.
        use crate::save_outside::Declined;
        for (refusal, font, hinted) in [
            ("embedded font does not permit this editable use", "", true),
            (
                "text editing currently supports printable Latin-1, WinAnsi punctuation and minus only",
                "",
                true,
            ),
            // A subset without the typed letter: Word's subsets end where the
            // document's text does, so an umlaut is usually missing.
            (
                "the font has no validated glyph for this character",
                "",
                true,
            ),
            ("text changed since this run was inspected", "", false),
            (
                "text editing currently supports printable Latin-1 only",
                "",
                false,
            ),
            (
                "embedded font does not permit this editable use",
                "original",
                false,
            ),
        ] {
            let mut replies = vec![
                Err(Declined::Refused(refusal.into())),
                Ok(Reply::TextRuns(runs())),
            ];
            if font.is_empty() {
                replies.pop();
            }
            let failure = apply(&plan(font, 3).unwrap(), &baseline, &[1.0], 0, |_| {
                replies.pop().unwrap()
            })
            .unwrap_err();
            assert_eq!(failure.exit, Exit::Refused);
            assert_eq!(
                failure.message,
                format!(
                    "operation 1: {refusal}{}",
                    if hinted { FONT_HINT } else { "" }
                )
            );
        }

        // The operator must be one the page has, and the font one tpdf knows.
        let failure = apply(&plan("auto", 4).unwrap(), &baseline, &[1.0], 0, |_| {
            Ok(Reply::TextRuns(runs()))
        })
        .unwrap_err();
        assert_eq!(failure.exit, Exit::Refused);
        assert!(
            failure.message.contains("no longer exists"),
            "{}",
            failure.message
        );
        assert!(plan("helvetica", 3).is_err());
    }

    #[test]
    fn edit_readers_refuse_write_flags_and_bad_page_arguments() {
        for (mode, args) in [
            (Mode::Comments, "a.pdf --force"),
            (Mode::TextRuns, "a.pdf --page 0"),
            (Mode::TextRuns, "a.pdf -o b.pdf"),
            (Mode::Edit, "a.pdf --plan -"),
            (Mode::Edit, "a.pdf -o b.pdf"),
        ] {
            assert!(parse(
                &args
                    .split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>(),
                mode
            )
            .is_err());
        }
    }
}
