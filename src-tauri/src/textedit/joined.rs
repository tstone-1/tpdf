//! A line its producer broke into pieces, offered as the one text a reader sees.
//!
//! Word writes a justified line as thirty shows of one to four letters, each in
//! its own text object with a scale of its own, and changes to a second subset of
//! the same face for the letters the first one's encoding does not hold. Quartz
//! does the last of these inside one text object. Every show is a run to the scan
//! and `grouping` joins only shows that one `Td` separates, so what a reader
//! clicked was "Tü" and what they could type over it was as wide as "Tü".
//!
//! A joined line is one `Run` at its first show, the anchor, with the others as
//! that anchor's group. Nothing on the page changes until it is edited: then the
//! whole line is drawn once at the anchor (`layout::prepare`) and the others are
//! emptied where they stand, so that their marked content, their clips and the
//! cursor any later show continues from are what they were.
//!
//! The pieces have to be one line to the eye and one text to the document: one
//! baseline, one face at nearly one size, one paint, one clip, one block of the
//! structure tree, a word space apart at most, and nothing drawn between them.
//! On a page the strict reader takes, a run per word is text that could be edited
//! before, so there the line also has to be broken inside its words: once where
//! the font changes to another subset of its face, or in several places.
use super::*;

/// Baselines of one line agree to this, in ems. Word rounds each piece's to a
/// device pixel; a superscript is five times as far off.
const LEVEL_EM: f64 = 0.06;
/// How far a piece may start before the one it follows ends, in ems, as `grouping`.
const OVERLAP_EM: f64 = 0.25;
/// The widest gap between two pieces, in ems: a word space, stretched.
const GAP_EM: f64 = 0.6;
/// The share of a space's own width under which it separates nothing.
const STRAY: f64 = 0.6;
/// The most letters a word's own piece in another style has.
const ODD: usize = 2;
/// The widest distance between two words with shows of nothing but spaces
/// between them, in ems. Wider is a tab, or the next column.
const BLANK_EM: f64 = 1.;
/// A gap wider than this, in ems, reads as a space, as `grouping` has it.
const SPACE_EM: f64 = 0.18;
/// How far a piece's size may be from the line's own, as a ratio, the line's
/// being its characters' mean. Word fits a piece to its place by its size as well
/// as its scale: letters of one word are 9.5, 10.6 and 11.5 points.
const SIZE_RATIO: f64 = 1.18;
/// Two clips are one where their edges agree to this, in points.
const CLIP_TOL: f64 = 0.5;
/// How many words have to be broken before a line whose font never changes is
/// joined on a page the strict reader takes. Producers do set one word in two
/// shows, and those runs stay the two they were.
const BROKEN: usize = 3;
/// Paths drawn between the pieces of one line, past which it is not joined.
const MAX_DRAWN: usize = 64;

/// What the writer has to know of a joined line besides its run.
pub(super) struct Joined {
    /// The piece the line is set in: its font, its spacing and its word gap.
    pub lead: u32,
    /// Where the line is drawn, in the space of the transform at its anchor.
    pub shown: [f64; 6],
    /// The line's advance up to its last glyph (`layout::drawn_advance`).
    pub drawn: f64,
    /// Whether the anchor is all of the text, and the rest blank.
    pub alone: bool,
    /// For each piece a later show takes its position from, the displacement
    /// that puts the cursor where the piece's text left it.
    cursors: BTreeMap<u32, Vec<Object>>,
}

/// What the scan knows of each show that decides which are one line.
pub(super) struct Shows<'a> {
    pub paints: &'a BTreeMap<u32, inspect::Paint>,
    /// What each path painted outside a text object covers, by the operator
    /// that paints it.
    pub drawn: &'a BTreeMap<usize, [f32; 4]>,
    /// Shows a structure Span describes with ActualText of its own.
    pub described: BTreeSet<u32>,
    /// Whether the page is displayed a quarter turn from its own space.
    pub turned: bool,
}

/// One run placed along the line that starts at the chain's first.
struct Piece {
    run: Run,
    blank: bool,
    /// Whether the gap before it reads as a space.
    space: bool,
    /// Whether it is set in another style and belongs to the word before it all
    /// the same (`Chain::next`), so that the line's style is not its own.
    odd: bool,
    start: f64,
    end: f64,
    offset: f64,
    /// Page points per unit of the run's text space, along the line.
    scale: f64,
    em: f64,
}

/// The show a run's font, spacing and word gap are read from.
pub(super) fn set_by(page: &Inspection, operator: u32) -> u32 {
    page.joined
        .get(&operator)
        .map_or(operator, |joined| joined.lead)
}

/// Whether a run is several shows' text, whose own kerns no longer say anything.
pub(super) fn merged(page: &Inspection, operator: u32) -> bool {
    page.groups.contains_key(&operator)
        && !page
            .joined
            .get(&operator)
            .is_some_and(|joined| joined.alone)
}

/// The codes of a run's shows that are in the font it is set in.
pub(super) fn codes(page: &Inspection, operator: u32) -> Vec<u8> {
    let Some(joined) = page.joined.get(&operator) else {
        return shown(&page.content, &page.groups, operator);
    };
    let name = |show: &u32| {
        let at = *page.font_operators.get(show)?;
        page.content.operations[at].operands.first()?.as_name().ok()
    };
    let lead = name(&joined.lead);
    layout::shows_of(page, operator)
        .iter()
        .filter(|show| name(show) == lead)
        .flat_map(|show| shown(&page.content, &BTreeMap::new(), *show))
        .collect()
}

/// Empties the shows whose text is now in their run's first, each keeping the
/// cursor a later show starts from.
pub(super) fn empty_members(page: &mut Inspection, operator: u32) {
    for member in page.groups.get(&operator).cloned().unwrap_or_default() {
        let cursor = page
            .joined
            .get(&operator)
            .and_then(|joined| joined.cursors.get(&member))
            .cloned();
        let show = &mut page.content.operations[member as usize];
        let empty = Object::string_literal(Vec::new());
        if let Some(cursor) = cursor {
            show.operator = "TJ".into();
            let items = std::iter::once(empty).chain(cursor).collect();
            show.operands[0] = led(page.leads.get(&member), items);
        } else if show.operator == "TJ" {
            show.operands[0] = Object::Array(vec![empty]);
        } else {
            show.operands[0] = empty;
        }
        page.patched.insert(member as usize);
    }
}

/// The layout an edit without one is given on a joined line: its own font and
/// size, in the room its own text had.
pub(super) fn opened(run: &Run) -> Layout {
    Layout {
        grow: false,
        ..Layout::opened(run, EditFont::Original)
    }
}

/// Joins the runs of every broken line.
pub(super) fn collect(doc: &Document, page: &mut Inspection, shows: &Shows) {
    let mut faces: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    if let Ok(resources) = resources(doc, page.id) {
        for run in &page.runs.runs {
            if !faces.contains_key(&run.font) {
                faces.insert(run.font.clone(), face(doc, resources, page, run));
            }
        }
    }
    let mut done = Vec::new();
    let mut chain = Chain::default();
    for run in std::mem::take(&mut page.runs.runs) {
        if !chain.takes(page, shows, &faces, &run) {
            chain.finish(page, &mut done);
            chain.characters = run.text.chars().count();
            chain.pieces.push(Piece::first(run));
        }
    }
    chain.finish(page, &mut done);
    page.runs.runs = done;
}

/// A font's face, without the tag a subset's name opens with: two subsets of
/// one face are one style, and its bold is another.
fn face(doc: &Document, resources: &Dictionary, page: &Inspection, run: &Run) -> Vec<u8> {
    let own = || {
        let mut name = b"/".to_vec();
        name.extend_from_slice(run.font.as_bytes());
        name
    };
    let base = page
        .font_operators
        .get(&run.operator)
        .and_then(|at| {
            page.content.operations[*at]
                .operands
                .first()?
                .as_name()
                .ok()
        })
        .and_then(|name| {
            let fonts = dictionary(doc, resources.get(b"Font").ok()?).ok()?;
            let font = dictionary(doc, fonts.get(name).ok()?).ok()?;
            font.get(b"BaseFont").and_then(Object::as_name).ok()
        });
    let Some(base) = base else { return own() };
    let tagged = base.len() > 7 && base[6] == b'+' && base[..6].iter().all(u8::is_ascii_uppercase);
    let base = if tagged { &base[7..] } else { base };
    // ISO 32000-1, 9.7.6.1: a Type 0 font may name its CMap after its face.
    let base = base.strip_suffix(b"-Identity-H").unwrap_or(base);
    base.to_ascii_lowercase()
}

/// A colour two operators can both name: gray as the RGB it is.
fn colour(content: &Content, paint: &inspect::Tint) -> (Vec<u8>, Vec<f64>) {
    let operands = |at: usize| content.operations.get(at).map(|op| op.operands.as_slice());
    let numbers = |at: usize| -> Vec<f64> {
        operands(at)
            .unwrap_or_default()
            .iter()
            .filter_map(|value| number(value).ok())
            .collect()
    };
    let space = paint
        .space
        .and_then(operands)
        .and_then(|values| values.first()?.as_name().ok());
    let Some(at) = paint.colour else {
        // The page's initial colour is black, and so is a device space's.
        return match space {
            None | Some(b"DeviceGray" | b"DeviceRGB") => (b"rgb".to_vec(), vec![0.; 3]),
            Some(name) => (name.to_vec(), Vec::new()),
        };
    };
    let values = numbers(at);
    let operator = content.operations.get(at).map_or("", |op| &op.operator);
    match (operator, space, values.as_slice()) {
        ("g" | "G", _, &[v]) | (_, Some(b"DeviceGray"), &[v]) => (b"rgb".to_vec(), vec![v; 3]),
        ("rg" | "RG", ..) | (_, Some(b"DeviceRGB"), _) => (b"rgb".to_vec(), values),
        ("k" | "K", ..) | (_, Some(b"DeviceCMYK"), _) => (b"cmyk".to_vec(), values),
        (_, Some(name), _) => (name.to_vec(), values),
        // A component operator on a space an earlier g, rg or k chose.
        _ => (format!("/{at}").into_bytes(), values),
    }
}

/// Whether two shows are painted alike, as far as their mode paints at all.
fn alike(content: &Content, a: &inspect::Paint, b: &inspect::Paint) -> bool {
    let same = |a: &inspect::Tint, b: &inspect::Tint| {
        let (one, other) = (colour(content, a), colour(content, b));
        a.alpha == b.alpha
            && one.0 == other.0
            && one.1.len() == other.1.len()
            && one
                .1
                .iter()
                .zip(&other.1)
                .all(|(a, b)| (a - b).abs() < 0.002)
    };
    a.render == b.render
        && (!matches!(a.render, 0 | 2) || same(&a.fill, &b.fill))
        && (!matches!(a.render, 1 | 2)
            || same(&a.stroke, &b.stroke) && (a.width - b.width).abs() < 0.001)
}

fn union<T: Copy + PartialOrd>(a: [T; 4], b: [T; 4]) -> [T; 4] {
    let least = |a: T, b: T| if a < b { a } else { b };
    let most = |a: T, b: T| if a > b { a } else { b };
    [
        least(a[0], b[0]),
        least(a[1], b[1]),
        most(a[2], b[2]),
        most(a[3], b[3]),
    ]
}

impl Piece {
    fn first(run: Run) -> Self {
        let scale = run.matrix[0].hypot(run.matrix[1]);
        Piece {
            blank: run.text.trim().is_empty(),
            space: false,
            odd: false,
            start: 0.,
            end: run.advance * scale,
            offset: 0.,
            scale,
            em: run.size * run.matrix[2].hypot(run.matrix[3]),
            run,
        }
    }

    /// The run placed against `first`, where the two are set the same way up.
    fn beside(first: &Run, run: &Run) -> Option<Self> {
        let piece = Piece::first(run.clone());
        let own = first.matrix[0].hypot(first.matrix[1]);
        let along = [first.matrix[0] / own, first.matrix[1] / own];
        let theirs = [run.matrix[0] / piece.scale, run.matrix[1] / piece.scale];
        let turn = along[0] * theirs[1] - along[1] * theirs[0];
        if !turn.is_finite()
            || turn.abs() > 1e-6
            || along[0] * theirs[0] + along[1] * theirs[1] <= 0.
        {
            return None;
        }
        let by = [
            run.matrix[4] - first.matrix[4],
            run.matrix[5] - first.matrix[5],
        ];
        let start = by[0] * along[0] + by[1] * along[1];
        Some(Piece {
            start,
            end: start + piece.end,
            offset: by[1] * along[0] - by[0] * along[1],
            ..piece
        })
    }
}

/// The pieces of the line being read, in the order the page shows them.
#[derive(Default)]
struct Chain {
    pieces: Vec<Piece>,
    /// How many words are broken across two of them, a change of font counting
    /// for as many as it takes (`BROKEN`).
    broken: usize,
    /// The characters so far, the spaces the gaps read as included.
    characters: usize,
    /// What the page drew since the first of them, where the line will be.
    drawn: Vec<[f32; 4]>,
}

impl Chain {
    /// Takes `run` as the line's next piece, or answers that it starts another.
    fn takes(
        &mut self,
        page: &Inspection,
        shows: &Shows,
        faces: &BTreeMap<String, Vec<u8>>,
        run: &Run,
    ) -> bool {
        let Some((piece, drawn, broken)) = self.next(page, shows, faces, run) else {
            return false;
        };
        self.characters += piece.run.text.chars().count() + usize::from(piece.space);
        self.broken += broken;
        self.drawn.extend(drawn);
        self.pieces.push(piece);
        true
    }

    /// `run` as the line's next piece, with what the page drew before it and
    /// how a word is broken where it starts.
    fn next(
        &self,
        page: &Inspection,
        shows: &Shows,
        faces: &BTreeMap<String, Vec<u8>>,
        run: &Run,
    ) -> Option<(Piece, Vec<[f32; 4]>, usize)> {
        let first = self.pieces.first().filter(|first| !first.blank)?;
        let last = self.pieces.last()?;
        let word = self.pieces.iter().rev().find(|piece| !piece.blank)?;
        let mut piece = Piece::beside(&first.run, run)?;
        let em = if piece.blank {
            word.em
        } else {
            word.em.min(piece.em)
        };
        let gap = piece.start - last.end;
        if gap < -OVERLAP_EM * em
            || gap > GAP_EM * em
            || piece.start < last.start
            || piece.offset.abs() > LEVEL_EM * em
        {
            return None;
        }
        let set = |run: &Run| {
            layout::shows_of(page, run.operator).iter().any(|show| {
                shows.described.contains(show)
                    || page.actual_text.contains_key(show)
                    || page.compound_run_clips.contains_key(show)
                    || page.centred.contains(show)
            })
        };
        if set(&first.run) || set(run) {
            return None;
        }
        let owner = |run: &Run| {
            let show = &run.operator;
            (page.blocks.get(show), page.labels.contains(show))
        };
        if owner(&first.run) != owner(run) {
            return None;
        }
        let clip = |run: &Run| page.contexts.get(&run.operator).map(|context| context.clip);
        match (clip(&first.run)?, clip(run)?) {
            (None, None) => {}
            (Some(a), Some(b)) if a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= CLIP_TOL) => {}
            _ => return None,
        }
        let drawn = drawn_between(page, shows, last, run)?;
        if piece.blank {
            return Some((piece, drawn, 0));
        }
        let count = |piece: &Piece| piece.run.text.trim().chars().count() as f64;
        let size = self.pieces.iter().map(|p| p.em * count(p)).sum::<f64>()
            / self.pieces.iter().map(count).sum::<f64>();
        if piece.start - word.end > BLANK_EM * em
            || size.max(piece.em) > SIZE_RATIO * size.min(piece.em)
            || ruled(page, shows.turned, &word.run, run)
        {
            return None;
        }
        let (before, after) = (last.run.text.chars().last(), run.text.chars().next());
        let is = |edge: Option<char>, kind: fn(char) -> bool| edge.is_some_and(kind);
        let inside = gap <= SPACE_EM * em
            && is(before, char::is_alphanumeric)
            && is(after, char::is_alphanumeric);
        let style = &self.pieces.iter().rev().find(|p| !p.blank && !p.odd)?.run;
        if faces.get(&style.font)? != faces.get(&run.font)?
            || !alike(
                &page.content,
                shows.paints.get(&style.operator)?,
                shows.paints.get(&run.operator)?,
            )
        {
            // A letter the line's encoding does not hold, set by whatever style
            // the producer fell back to: a bold word's dotless i in the regular
            // face. It is part of the word it is in, and a styled word is not.
            piece.odd = inside
                && run.text.chars().count() <= ODD
                && run.text.chars().all(|ch| character_slot(ch).is_none());
            if !piece.odd {
                return None;
            }
        }
        // The line is drawn where its first piece is, under whatever the page
        // draws after that. A rule along the baseline covers nothing.
        let middle = middle(run.display_rect, shows.turned == upright(run));
        if self.drawn.len() + drawn.len() > MAX_DRAWN
            || self.drawn.iter().chain(&drawn).any(|rect| {
                rect[0] < middle[2]
                    && rect[2] > middle[0]
                    && rect[1] < middle[3]
                    && rect[3] > middle[1]
            })
        {
            return None;
        }
        piece.space = gap > SPACE_EM * em
            && !is(before, char::is_whitespace)
            && !is(after, char::is_whitespace);
        if self.characters + run.text.chars().count() + usize::from(piece.space) > MAX_TEXT {
            return None;
        }
        let weight = if word.run.font == run.font { 1 } else { BROKEN };
        Some((piece, drawn, usize::from(inside) * weight))
    }

    /// Files the line under its first show, or each of its pieces as it was.
    fn finish(&mut self, page: &mut Inspection, done: &mut Vec<Run>) {
        let Chain { pieces, broken, .. } = std::mem::take(self);
        let run = if pieces.len() > 1 && broken >= BROKEN {
            merge(page, &pieces)
        } else {
            None
        };
        match run {
            Some(run) => done.push(run),
            None => done.extend(pieces.into_iter().map(|piece| piece.run)),
        }
    }
}

/// Whether a run is written along its page's own horizontal.
fn upright(run: &Run) -> bool {
    run.matrix[0].abs() > run.matrix[1].abs()
}

/// The part of a hit rectangle its letters' bodies are in: from above an
/// underline to below a line over them. `tall` is a line that runs up the page.
fn middle(rect: [f32; 4], tall: bool) -> [f32; 4] {
    let cross = usize::from(!tall);
    let height = rect[cross + 2] - rect[cross];
    let mut middle = rect;
    middle[cross] += 0.3 * height;
    middle[cross + 2] -= 0.3 * height;
    middle
}

/// What the page paints between two shows, or `None` where that is not only
/// paths: another show, a picture, a shading.
fn drawn_between(
    page: &Inspection,
    shows: &Shows,
    last: &Piece,
    next: &Run,
) -> Option<Vec<[f32; 4]>> {
    let from = layout::shows_of(page, last.run.operator)
        .into_iter()
        .max()?;
    let mut drawn = Vec::new();
    let between = page
        .content
        .operations
        .get(from as usize + 1..next.operator as usize)?;
    for (index, op) in between.iter().enumerate() {
        match op.operator.as_str() {
            "Tj" | "TJ" | "Do" => return None,
            "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "S" | "s" => {
                drawn.extend(shows.drawn.get(&(from as usize + 1 + index)));
            }
            _ => {}
        }
    }
    Some(drawn)
}

/// Whether the page draws a rule across the line between two runs: the edge of
/// a table's cell, which is all that tells two cells apart where nothing is
/// tagged and the padding is a word space wide.
fn ruled(page: &Inspection, turned: bool, a: &Run, b: &Run) -> bool {
    let along = usize::from(turned == upright(a));
    let cross = 1 - along;
    let (mut a, mut b) = (a.display_rect, b.display_rect);
    if a[along] > b[along] {
        std::mem::swap(&mut a, &mut b);
    }
    let height = a[cross + 2] - a[cross];
    page.graphics.iter().any(|rule| {
        let at = (rule[along] + rule[along + 2]) / 2.;
        let shared = rule[cross + 2].min(a[cross + 2]) - rule[cross].max(a[cross]);
        rule[along + 2] - rule[along] < height / 4.
            && at > a[along + 2] - height / 8.
            && at < b[along] + height / 8.
            && shared > height / 2.
    })
}

/// The one run several pieces are, with what the writer needs of them filed
/// under the first. `None` leaves every piece as it was.
fn merge(page: &mut Inspection, pieces: &[Piece]) -> Option<Run> {
    let first = pieces.first()?;
    let words: Vec<&Piece> = pieces.iter().filter(|piece| !piece.blank).collect();
    let last = words.last()?;
    // What most of the line's characters are set in.
    let kind = |piece: &Piece| (piece.run.font.clone(), (piece.em * 100.).round() as i64);
    let mut weights: BTreeMap<(String, i64), usize> = BTreeMap::new();
    for piece in words.iter().filter(|piece| !piece.odd) {
        *weights.entry(kind(piece)).or_default() += piece.run.text.trim().chars().count();
    }
    let most = *weights.values().max()?;
    let lead = words
        .iter()
        .find(|piece| !piece.odd && weights.get(&kind(piece)) == Some(&most))?;
    // The scale that sets the line's own text as wide as its producer did, piece
    // by piece: a line drawn at one piece's scale ends somewhere else.
    let across: f64 = words
        .iter()
        .map(|piece| piece.run.advance * piece.scale)
        .sum();
    let natural: f64 = words
        .iter()
        .map(|piece| piece.run.advance * lead.run.size / piece.run.size)
        .sum();
    let mut ratio = across / natural / lead.scale;
    if (ratio - 1.).abs() < 1e-9 {
        ratio = 1.;
    }
    if !ratio.is_finite() || !(0.5..=2.).contains(&ratio) {
        return None;
    }
    let scale = lead.scale * ratio;
    let anchor = first.run.operator;
    let context = page.contexts.get(&anchor)?;
    let own = lead.run.matrix;
    let matrix = [
        own[0] * ratio,
        own[1] * ratio,
        own[2],
        own[3],
        first.run.matrix[4] - own[1] / lead.scale * lead.offset,
        first.run.matrix[5] + own[0] / lead.scale * lead.offset,
    ];
    let shown = if lead.run.operator == anchor && ratio == 1. {
        context.shown
    } else {
        let [x, _, _, y, dx, dy] = context.transform;
        [
            matrix[0] / x,
            matrix[1] / y,
            matrix[2] / x,
            matrix[3] / y,
            (matrix[4] - dx) / x,
            (matrix[5] - dy) / y,
        ]
    };
    if shown.iter().chain(&matrix).any(|value| !value.is_finite()) {
        return None;
    }
    let mut cursors = BTreeMap::new();
    for piece in &pieces[1..] {
        if page.continued.contains(&piece.run.operator) {
            cursors.insert(
                piece.run.operator,
                continuation_adjustment(&piece.run, 0.).ok()?,
            );
        }
    }
    let mut text = String::new();
    let mut ink = [f64::INFINITY, f64::NEG_INFINITY];
    let mut display_rect = first.run.display_rect;
    let mut full = display_rect;
    let mut clipped = false;
    let mut table = context.table;
    let mut minimum_height = first.run.minimum_height;
    // The spaces shown since the last word, how wide they are, and where it ended.
    let (mut spaces, mut wide, mut end) = (String::new(), 0., 0.);
    for piece in pieces {
        if piece.blank {
            spaces.push_str(&piece.run.text);
            wide += piece.end - piece.start;
            continue;
        }
        // Word leaves a space behind a letter it had to set in another font, and
        // sets the rest of the word back over it: nobody sees it, and it is in
        // the middle of a word. Two words are never set that close.
        let other = |ch: Option<char>| ch.is_some_and(|ch| character_slot(ch).is_none());
        let beside = other(text.chars().last()) || other(piece.run.text.chars().next());
        if !beside || piece.start - end >= STRAY * wide {
            text.push_str(&spaces);
        }
        spaces.clear();
        (wide, end) = (0., piece.end);
        if piece.space {
            text.push(' ');
        }
        text.push_str(&piece.run.text);
        let show = piece.run.operator;
        let bounds = page.horizontal_bounds.get(&show)?;
        ink[0] = ink[0].min((piece.start + bounds[0] * piece.scale) / scale);
        ink[1] = ink[1].max((piece.start + bounds[1] * piece.scale) / scale);
        display_rect = union(display_rect, piece.run.display_rect);
        let whole = page.unclipped.get(&show);
        clipped |= whole.is_some();
        full = union(full, *whole.unwrap_or(&piece.run.display_rect));
        table = match (table, page.contexts.get(&show)?.table) {
            (Some(a), Some(b)) => Some(union(a, b)),
            _ => None,
        };
        minimum_height = minimum_height
            .into_iter()
            .chain(piece.run.minimum_height)
            .reduce(f64::max);
    }
    let run = Run {
        operator: anchor,
        text,
        font: lead.run.font.clone(),
        size: lead.run.size,
        matrix,
        advance: last.end / scale,
        display_rect,
        minimum_height,
    };
    let drawn = (last.start + layout::drawn_advance(page, &last.run) * last.scale) / scale;
    let joined = Joined {
        lead: lead.run.operator,
        shown,
        drawn,
        alone: words.len() == 1,
        cursors,
    };
    let mut members = Vec::new();
    for piece in pieces {
        members.extend(layout::shows_of(page, piece.run.operator));
        page.groups.remove(&piece.run.operator);
    }
    members.retain(|show| *show != anchor);
    page.groups.insert(anchor, members);
    page.horizontal_bounds.insert(anchor, ink);
    if clipped {
        page.unclipped.insert(anchor, full);
    }
    if let Some(context) = page.contexts.get_mut(&anchor) {
        context.table = table;
    }
    page.joined.insert(anchor, joined);
    Some(run)
}

#[cfg(test)]
#[path = "joined_tests.rs"]
mod tests;
