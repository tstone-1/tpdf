//! Replacing what a search found in a page's own text.
//!
//! The find bar searches the text PDFium extracts, and the text editor changes
//! runs of a content stream (`textedit`). The two number their characters
//! separately and see different pieces: a word can be split over several
//! drawing operations that the editor offers as one line, and the space between
//! two of them may be a gap rather than a character. So a hit is not translated
//! by its index. It is given to the run its characters are drawn in, and that
//! run's own text is searched with the same [`Prepared`] query; the n-th hit of
//! the page in a run is the n-th hit of its text. Where the two do not find the
//! same number, neither is trusted and the text is left alone.
//!
//! **A match is replaced only when it is whole letters.** The search folds
//! case, and one letter can fold to two characters: `Ä°` is an `i` and a dot
//! above, so a search for `i` marks it. Replacing it would take the dot with
//! it, so such a hit is counted among the ones that were kept.
//!
//! Nothing here writes to the document. Each line becomes one [`Change`], put
//! through the same worker checks as one a reader typed, and the caller
//! journals the accepted ones as one step.

use crate::search::Prepared;
use crate::sysfont::Found;
use crate::text::PageText;
use crate::textedit::{self, Change, EditFont, Layout, PageRuns};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One hit of the search, as scalar positions in its page's text.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Hit {
    pub start: u32,
    pub end: u32,
    /// The hit goes on at the top of the next page.
    #[serde(default)]
    pub over: bool,
}

/// The hits to replace on one page, named by its id in the journal.
#[derive(Clone, Debug, Deserialize)]
pub struct FoundOn {
    pub page: u64,
    pub hits: Vec<Hit>,
}

/// Hits left as they are, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub count: u32,
    pub reason: String,
}

/// What a replacement did, with the document's state after it.
#[derive(Clone, Debug, Serialize)]
pub struct Replaced {
    pub state: crate::edits::EditState,
    pub replaced: u32,
    /// One entry per reason, in the order the reasons came up.
    pub kept: Vec<Kept>,
}

/// The running count behind a [`Replaced`].
#[derive(Debug, Default)]
pub(crate) struct Tally {
    pub replaced: u32,
    pub kept: Vec<Kept>,
}

impl Tally {
    pub fn keep(&mut self, count: usize, reason: String) {
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        if count == 0 {
            return;
        }
        match self.kept.iter_mut().find(|kept| kept.reason == reason) {
            Some(kept) => kept.count = kept.count.saturating_add(count),
            None => self.kept.push(Kept { count, reason }),
        }
    }

    pub fn replace(&mut self, count: usize) {
        self.replaced = self
            .replaced
            .saturating_add(u32::try_from(count).unwrap_or(u32::MAX));
    }
}

/// One run's new text, and how many hits it answers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Draft {
    pub change: Change,
    pub hits: usize,
}

fn not_editable() -> String {
    said!("it is not in text that can be edited")
}

fn over_lines() -> String {
    said!("it runs over more than one line")
}

/// The run a hit is drawn in, or why there is not exactly one.
fn run_of(text: &PageText, runs: &PageRuns, start: u32, end: u32) -> Result<usize, String> {
    let mut found = None;
    for index in start as usize..end as usize {
        let blank = text
            .codes
            .get(index)
            .and_then(|code| char::from_u32(*code))
            .is_none_or(char::is_whitespace);
        let Some(&[left, top, right, bottom]) = text.boxes.get(index * 4..index * 4 + 4) else {
            continue;
        };
        if blank || (right - left).abs() + (bottom - top).abs() <= 0. {
            continue;
        }
        let (x, y) = ((left + right) / 2., (top + bottom) / 2.);
        // Lines set tightly have boxes that overlap; the nearer middle is the
        // line the character is on.
        let off = |rect: &[f32; 4]| {
            let (across, down) = (rect[2] - rect[0], rect[3] - rect[1]);
            if across >= down {
                ((rect[1] + rect[3]) / 2. - y).abs()
            } else {
                ((rect[0] + rect[2]) / 2. - x).abs()
            }
        };
        let mut candidates = runs
            .runs
            .iter()
            .enumerate()
            .filter(|(_, run)| {
                let [l, t, r, b] = run.display_rect;
                (l..=r).contains(&x) && (t..=b).contains(&y)
            })
            .map(|(at, run)| (at, off(&run.display_rect)));
        let (mut closest, mut distance) = candidates.next().ok_or_else(not_editable)?;
        let mut tied = false;
        for (at, delta) in candidates {
            if delta < distance {
                closest = at;
                distance = delta;
                tied = false;
            } else if delta.total_cmp(&distance).is_eq() {
                tied = true;
            }
        }
        if tied {
            return Err(not_editable());
        }
        if found.is_some_and(|run| run != closest) {
            return Err(over_lines());
        }
        found = Some(closest);
    }
    found.ok_or_else(not_editable)
}

/// One page as the reader sees it: its text and its runs with the replacements
/// that are already journalled, and those replacements.
pub(crate) struct Shown {
    pub text: PageText,
    pub runs: PageRuns,
    pub pending: Vec<Change>,
}

/// How many characters times runs one page may cost. A page of prose is under
/// a million; this is what a hostile one is held to.
const MAX_COMPARED: usize = 100_000_000;

/// The changes that replace `wanted` on one page, one per run, and in `tally`
/// the hits no change can answer.
pub(crate) fn plan(
    shown: &Shown,
    query: &Prepared,
    replacement: &str,
    wanted: &[Hit],
    tally: &mut Tally,
) -> Vec<Draft> {
    let Shown {
        text,
        runs,
        pending,
    } = shown;
    let on_page = query.find_in(&text.codes, runs.page);
    let covered: usize = on_page
        .iter()
        .map(|hit| (hit.end - hit.start) as usize)
        .sum();
    if covered.saturating_mul(runs.runs.len()) > MAX_COMPARED {
        tally.keep(wanted.len(), not_editable());
        return Vec::new();
    }
    // Which run each of the page's hits is in, and the place it has there.
    let mut in_run: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    let mut whose: BTreeMap<(u32, u32), Result<usize, String>> = BTreeMap::new();
    for hit in &on_page {
        let run = run_of(text, runs, hit.start, hit.end);
        if let Ok(run) = run {
            in_run.entry(run).or_default().push(hit.start);
        }
        whose.insert((hit.start, hit.end), run);
    }
    let mut chosen: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for hit in wanted {
        if hit.over {
            tally.keep(1, over_lines());
            continue;
        }
        // Text recognised on a scan, and a page changed since it was searched,
        // both name a place this text does not have.
        match whose.get(&(hit.start, hit.end)) {
            Some(Ok(run)) => {
                let place = in_run[run].iter().position(|start| *start == hit.start);
                let places = chosen.entry(*run).or_default();
                if let Some(place) = place.filter(|place| !places.contains(place)) {
                    places.push(place);
                }
            }
            Some(Err(reason)) => tally.keep(1, reason.clone()),
            None => tally.keep(1, not_editable()),
        }
    }

    // Bound the expansion before copying even a single replacement. The
    // input may be much longer than a line, and every hit repeats it.
    let inserted = replacement.chars().take(textedit::MAX_TEXT + 1).count();
    let mut drafts = Vec::new();
    for (run, mut places) in chosen {
        places.sort_unstable();
        let on = in_run[&run].len();
        let run = &runs.runs[run];
        let earlier = pending
            .iter()
            .find(|change| (change.page, change.operator) == (runs.page, run.operator));
        let current = earlier.map_or(&run.text, |change| &change.replacement);
        let letters: Vec<char> = current.chars().collect();
        let codes: Vec<u32> = letters.iter().map(|letter| u32::from(*letter)).collect();
        let hits = query.find_in(&codes, runs.page);
        if hits.len() != on {
            tally.keep(places.len(), not_editable());
            continue;
        }
        let mut ranges = Vec::new();
        let mut remaining = letters.len();
        for place in places {
            let (start, end) = (hits[place].start as usize, hits[place].end as usize);
            let found: String = letters[start..end].iter().collect();
            if !query.is_all_of(&found) {
                tally.keep(1, said!("only part of a letter matched"));
                continue;
            }
            remaining -= end - start;
            ranges.push((start, end));
        }
        let answered = ranges.len();
        if answered == 0 {
            continue;
        }
        if remaining.saturating_add(inserted.saturating_mul(answered)) > textedit::MAX_TEXT {
            tally.keep(answered, said!("text replacement exceeds its limit"));
            continue;
        }
        let mut next = String::new();
        let mut done = 0;
        for (start, end) in ranges {
            next.extend(&letters[done..start]);
            next.push_str(replacement);
            done = end;
        }
        next.extend(&letters[done..]);
        if next == *current {
            tally.replace(answered);
            continue;
        }
        let mut layout = Some(match earlier.and_then(|change| change.layout.clone()) {
            Some(layout) => layout,
            None => Layout::opened(run, EditFont::Auto),
        });
        let original = earlier.map_or(&run.text, |change| &change.original);
        // Back to what the file says, in a box nobody sized: no edit at all.
        if next == *original
            && layout
                .as_ref()
                .is_some_and(|box_| box_.grow && box_.font == EditFont::Auto)
        {
            layout = None;
        }
        drafts.push(Draft {
            change: Change {
                page: runs.page,
                operator: run.operator,
                revision: runs.revision.clone(),
                original: original.clone(),
                replacement: next,
                layout,
            },
            hits: answered,
        });
    }
    drafts
}

/// `pending` with `change` in it, in place of an earlier one on its run.
fn with(pending: &mut Vec<Change>, change: &Change) {
    pending.retain(|old| (old.page, old.operator) != (change.page, change.operator));
    if change.replacement != change.original || change.layout.is_some() {
        pending.push(change.clone());
    }
}

/// Puts the drafts of one page through the worker's checks and returns the
/// changes it accepted together. `room` is how many more lines the document may
/// have changed; a refusal costs only the line it is about.
///
/// Each draft is asked about on its own first, which is where it gets its font
/// and its own refusal, and then all of them at once. Only where the page
/// refuses them together --- it takes a limited number of added fonts --- are
/// they halved until what fits is in. Adding them one after another would ask
/// about every earlier line again for each one.
pub(crate) async fn check<A, F>(
    drafts: Vec<Draft>,
    mut pending: Vec<Change>,
    room: &mut usize,
    ask: A,
    lookup: impl Fn(&str) -> Option<Found>,
    tally: &mut Tally,
) -> Vec<Draft>
where
    A: Fn(Vec<Change>) -> F,
    F: std::future::Future<Output = Result<PageRuns, String>>,
{
    let journalled: Vec<_> = pending.iter().map(|old| (old.page, old.operator)).collect();
    let known = |change: &Change| journalled.contains(&(change.page, change.operator));
    let mut alone = Vec::new();
    for Draft { change, hits } in drafts {
        if change.replacement.chars().nth(textedit::MAX_TEXT).is_some() {
            tally.keep(hits, said!("text replacement exceeds its limit"));
            continue;
        }
        if !known(&change) && *room == 0 {
            tally.keep(hits, said!("too many text replacements"));
            continue;
        }
        match crate::sysfont::replacement(change, pending.clone(), &ask, &lookup).await {
            Ok(change) => {
                if !known(&change) {
                    *room -= 1;
                }
                alone.push(Draft { change, hits });
            }
            Err(reason) => tally.keep(hits, reason),
        }
    }
    if alone.len() < 2 {
        return alone;
    }
    let mut accepted = Vec::new();
    let mut waiting = vec![alone];
    while let Some(mut batch) = waiting.pop() {
        let mut together = pending.clone();
        for draft in &batch {
            with(&mut together, &draft.change);
        }
        let refused = match ask(together.clone()).await {
            Ok(PageRuns {
                font_retry: None, ..
            }) => None,
            Ok(PageRuns {
                font_retry: Some(retry),
                ..
            }) => Some(retry.refusal),
            Err(reason) => Some(reason),
        };
        match refused {
            None => {
                pending = together;
                accepted.append(&mut batch);
            }
            Some(reason) if batch.len() == 1 => {
                for draft in batch {
                    if !known(&draft.change) {
                        *room += 1;
                    }
                    tally.keep(draft.hits, reason.clone());
                }
            }
            Some(_) => {
                let later = batch.split_off(batch.len() / 2);
                waiting.push(later);
                waiting.push(batch);
            }
        }
    }
    accepted
}

#[cfg(test)]
mod tests;
