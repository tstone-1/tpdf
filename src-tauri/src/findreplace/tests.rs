//! The hits of a page's text against the runs the editor offers, on pages made
//! up here, and the checks a worker would make, from the real writer.
use super::*;
use crate::search::Options;
use crate::textedit::Run;
use std::cell::Cell;
use std::future::ready;

/// A run of `text` on the line `line`, ten points to a letter.
fn run(operator: u32, line: usize, text: &str) -> Run {
    let top = 20. * line as f32;
    Run {
        operator,
        text: text.into(),
        font: "F1".into(),
        size: 12.,
        matrix: [1., 0., 0., 1., 0., 0.],
        advance: 10. * text.chars().count() as f64,
        display_rect: [0., top, 10. * text.chars().count() as f32, top + 14.],
        minimum_height: None,
    }
}

/// The text a page of `lines` gives, a line break after each.
fn text(lines: &[&str]) -> PageText {
    let mut text = PageText::default();
    for (line, words) in lines.iter().enumerate() {
        for (at, letter) in words.chars().enumerate() {
            let (left, top) = (10. * at as f32, 20. * line as f32);
            text.codes.push(u32::from(letter));
            text.boxes
                .extend([left + 1., top + 3., left + 9., top + 11.]);
        }
        text.codes.push(u32::from('\n'));
        text.boxes.extend([0.; 4]);
    }
    text
}

fn shown(lines: &[&str], runs: Vec<Run>) -> Shown {
    Shown {
        text: text(lines),
        runs: PageRuns {
            revision: vec![7; 32],
            runs,
            ..PageRuns::default()
        },
        pending: Vec::new(),
    }
}

/// A page whose runs are its lines.
fn lines(lines: &[&str]) -> Shown {
    let runs = lines
        .iter()
        .enumerate()
        .map(|(at, text)| run(at as u32 + 3, at, text))
        .collect();
    shown(lines, runs)
}

fn query(text: &str) -> Prepared {
    Prepared::new(text, Options::default()).unwrap()
}

/// Every hit on the page, as the find bar's list has them.
fn all(shown: &Shown, query: &Prepared) -> Vec<Hit> {
    query
        .find_in(&shown.text.codes, 0)
        .iter()
        .map(|hit| Hit {
            start: hit.start,
            end: hit.end,
            over: false,
        })
        .collect()
}

/// The new text of each changed line with its hits, and what was kept.
fn planned(shown: &Shown, find: &str, replace: &str) -> (Vec<(String, usize)>, Vec<Kept>) {
    let query = query(find);
    let mut tally = Tally::default();
    let drafts = plan(shown, &query, replace, &all(shown, &query), &mut tally);
    let made = drafts
        .into_iter()
        .map(|draft| (draft.change.replacement, draft.hits))
        .collect();
    (made, tally.kept)
}

fn kept(count: u32, reason: &str) -> Kept {
    Kept {
        count,
        reason: reason.into(),
    }
}

#[test]
fn every_hit_in_a_line_is_replaced_by_one_change() {
    let page = lines(&["one two One", "two", "someone"]);
    let (made, left) = planned(&page, "one", "three");
    assert_eq!(
        made,
        [("three two three".into(), 2), ("somethree".into(), 1)]
    );
    assert_eq!(left, []);

    // Only the hit that was asked for, as `Replace` sends it.
    let one = query("one");
    let mut tally = Tally::default();
    let drafts = plan(&page, &one, "three", &all(&page, &one)[1..2], &mut tally);
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].change.replacement, "one two three");
    assert_eq!(drafts[0].change.original, "one two One");
    assert_eq!(drafts[0].change.revision, [7; 32]);
    let layout = drafts[0].change.layout.as_ref().unwrap();
    assert_eq!((layout.font, layout.grow), (EditFont::Auto, true));
}

#[test]
fn a_gap_the_line_reads_as_a_space_does_not_move_the_next_hit() {
    // PDFium gives no space between two pieces; the joined line has one.
    let runs = vec![run(3, 0, "son yıl son"), run(9, 1, "son")];
    let page = shown(&["sonyıl  son", "son"], runs);
    let (made, left) = planned(&page, "son", "ilk");
    assert_eq!(made, [("ilk yıl ilk".into(), 2), ("ilk".into(), 1)]);
    assert_eq!(left, []);
}

#[test]
fn a_match_on_part_of_a_letter_is_left_alone() {
    let page = lines(&["İki ilçe", "ışık IŞIK"]);
    let part = "only part of a letter matched";
    // `İ` folds to an i and a dot, so the search marks it. A dotless ı is
    // another letter, and a capital I is what the search takes an i for.
    let (made, left) = planned(&page, "i", "e");
    assert_eq!(made, [("İke elçe".into(), 2), ("ışık eŞeK".into(), 2)]);
    assert_eq!(left, [kept(1, part)]);
    let (made, left) = planned(&page, "ı", "u");
    assert_eq!(made, [("uşuk IŞIK".into(), 2)]);
    assert_eq!(left, []);
    let (made, _) = planned(&page, "İki", "Üç");
    assert_eq!(made, [("Üç ilçe".into(), 1)]);
    let (made, left) = planned(&lines(&["Straße"]), "s", "z");
    assert_eq!(made, [("ztraße".into(), 1)]);
    assert_eq!(left, [kept(1, part)]);
}

#[test]
fn what_no_line_can_answer_is_counted_with_its_reason() {
    let runs = vec![run(3, 0, "a word"), run(4, 1, "and more")];
    let page = shown(&["a word", "and more", "a picture of a word"], runs);
    let over = "it runs over more than one line";
    let none = "it is not in text that can be edited";
    assert_eq!(
        planned(&page, "word and", "x"),
        (vec![], vec![kept(1, over)])
    );
    let (made, left) = planned(&page, "word", "x");
    assert_eq!(made, [("a x".into(), 1)]);
    assert_eq!(left, [kept(1, none)]);

    // A hit that goes on over the page's end, and one that is not there.
    let mut tally = Tally::default();
    let hit = |start, over| Hit {
        start,
        end: start + 4,
        over,
    };
    let word = query("word");
    let made = plan(
        &page,
        &word,
        "x",
        &[hit(2, true), hit(3, false)],
        &mut tally,
    );
    assert_eq!(made, []);
    assert_eq!(tally.kept, [kept(1, over), kept(1, none)]);

    // The page shows a word the run does not say as often: not guessed at.
    let mut page = shown(&["wordword"], vec![run(3, 0, "word")]);
    page.runs.runs[0].display_rect[2] = 80.;
    assert_eq!(planned(&page, "word", "x"), (vec![], vec![kept(2, none)]));
}

#[test]
fn a_changed_line_is_changed_again_and_back() {
    let mut page = lines(&["one"]);
    page.pending = vec![Change {
        layout: Some(Layout::opened(&page.runs.runs[0], EditFont::Auto)),
        page: 0,
        revision: vec![7; 32],
        operator: 3,
        original: "one".into(),
        replacement: "two two".into(),
    }];
    page.text = text(&["two two"]);
    page.runs.runs[0].display_rect[2] = 70.;
    let query = query("two");
    let hits = all(&page, &query);
    let mut tally = Tally::default();
    let drafts = plan(&page, &query, "one", &hits, &mut tally);
    assert_eq!(drafts[0].change.original, "one");
    assert_eq!(drafts[0].change.replacement, "one one");
    assert_eq!(drafts[0].change.layout, page.pending[0].layout);

    // Back to the file's own words in a box nobody sized: no edit is left.
    page.pending[0].replacement = "two".into();
    page.text = text(&["two"]);
    let drafts = plan(&page, &query, "one", &all(&page, &query), &mut tally);
    assert_eq!(drafts[0].change.replacement, "one");
    assert_eq!(drafts[0].change.layout, None);
    // A size the reader chose is still their edit.
    page.pending[0].layout.as_mut().unwrap().grow = false;
    let drafts = plan(&page, &query, "one", &all(&page, &query), &mut tally);
    assert!(drafts[0].change.layout.is_some());
    // The same words again are done without a change.
    let drafts = plan(&page, &query, "two", &all(&page, &query), &mut tally);
    assert_eq!((drafts.len(), tally.replaced), (0, 1));
    assert_eq!(tally.kept, []);
}

fn drafts(count: usize) -> Vec<Draft> {
    let words: Vec<String> = (0..count).map(|at| format!("one {at}")).collect();
    let page = lines(&words.iter().map(String::as_str).collect::<Vec<_>>());
    let query = query("one");
    plan(
        &page,
        &query,
        "two",
        &all(&page, &query),
        &mut Tally::default(),
    )
}

#[test]
fn a_page_that_takes_only_so_many_changes_keeps_the_ones_that_fit() {
    let asked = Cell::new(0);
    let ask = |changes: Vec<Change>| {
        asked.set(asked.get() + 1);
        ready(if changes.len() > 5 {
            Err("the page is full".to_owned())
        } else {
            Ok(PageRuns::default())
        })
    };
    let run = |drafts, room: &mut usize, tally: &mut Tally| {
        tauri::async_runtime::block_on(check(drafts, Vec::new(), room, ask, |_| None, tally))
    };
    let (mut room, mut tally) = (128, Tally::default());
    assert_eq!(run(drafts(5), &mut room, &mut tally).len(), 5);
    // Each on its own, and all of them together.
    assert_eq!((asked.get(), room), (6, 123));
    assert_eq!(tally.kept, []);
    let made = run(drafts(8), &mut room, &mut tally);
    assert_eq!((made.len(), room), (5, 118));
    assert_eq!(tally.kept, [kept(3, "the page is full")]);

    // The document takes two more changed lines, and says so for the others.
    let (mut room, mut tally) = (2, Tally::default());
    assert_eq!(run(drafts(4), &mut room, &mut tally).len(), 2);
    assert_eq!(tally.kept, [kept(2, "too many text replacements")]);
}

#[test]
fn a_line_with_no_room_costs_only_itself() {
    // The second line ends at the edge of the page.
    let mut doc = crate::textedit::tests::fixture();
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let content = doc.add_object(lopdf::Stream::new(
        lopdf::Dictionary::new(),
        b"BT /F1 12 Tf 40 180 Td (WORD ONE) Tj ET \
          BT /F1 12 Tf 255 140 Td (WORD) Tj ET \
          BT /F1 12 Tf 40 100 Td (LAST WORD) Tj ET"
            .to_vec(),
    ));
    doc.get_dictionary_mut(page)
        .unwrap()
        .set("Contents", content);
    let runs = crate::textedit::scan(&doc, 0).unwrap();
    // The page's letters, spread over what each run draws.
    let mut text = PageText::default();
    for run in &runs.runs {
        let [left, top, right, bottom] = run.display_rect;
        let step = (right - left) / run.text.chars().count() as f32;
        for (at, letter) in run.text.chars().enumerate() {
            let left = left + step * at as f32;
            text.codes.push(u32::from(letter));
            text.boxes.extend([left, top, left + step, bottom]);
        }
        text.codes.push(u32::from('\n'));
        text.boxes.extend([0.; 4]);
    }
    let shown = Shown {
        text,
        runs,
        pending: Vec::new(),
    };
    let query = query("word");
    let mut tally = Tally::default();
    let drafts = plan(&shown, &query, "SENTENCE", &all(&shown, &query), &mut tally);
    let ask = |changes: Vec<Change>| {
        let last = changes.last().unwrap().clone();
        ready(
            crate::textedit::preview_batch(&doc, &changes, &last).map(|preview| PageRuns {
                preview: Some(preview),
                ..PageRuns::default()
            }),
        )
    };
    let made = tauri::async_runtime::block_on(check(
        drafts,
        Vec::new(),
        &mut 128,
        ask,
        |_| None,
        &mut tally,
    ));
    let words: Vec<&str> = made
        .iter()
        .map(|draft| draft.change.replacement.as_str())
        .collect();
    assert_eq!(words, ["SENTENCE ONE", "LAST SENTENCE"]);
    let [left] = tally.kept.as_slice() else {
        panic!("{:?}", tally.kept)
    };
    assert_eq!(left.count, 1);
    assert!(
        left.reason.contains("the edge of the page"),
        "{}",
        left.reason
    );
}

#[test]
fn the_expanded_line_is_bounded_before_it_becomes_a_draft() {
    let half = "ş".repeat(textedit::MAX_TEXT / 2);
    let (changes, kept_hits) = planned(&lines(&["xx", "xyx", "x"]), "x", &half);
    assert_eq!(changes, [(half.repeat(2), 2), (half, 1)]);
    assert_eq!(kept_hits, [kept(2, "text replacement exceeds its limit")]);
    let (changes, kept_hits) = planned(&lines(&["xx"]), "x", &"a".repeat(100_000));
    assert!(changes.is_empty());
    assert_eq!(kept_hits, [kept(2, "text replacement exceeds its limit")]);
}

#[test]
fn ambiguous_and_partly_unmapped_matches_cannot_change_a_line() {
    let a = run(1, 0, "word");
    let b = run(2, 0, "word");
    let overlap = shown(&["word"], vec![a.clone(), b]);
    let mut partial = shown(&["word"], vec![a]);
    partial.runs.runs[0].display_rect[2] = 29.;
    for page in [overlap, partial] {
        assert_eq!(
            planned(&page, "word", "new"),
            (vec![], vec![kept(1, &not_editable())])
        );
    }
}
