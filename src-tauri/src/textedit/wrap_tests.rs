//! Wrapping an edit onto a new line of its own paragraph, on a tagged page.
//!
//! The fixtures are the synthetic font `layout_tests` uses, whose every glyph is
//! 600/1000 wide: at 12 pt a character is exactly 7.2 pt. The page is 300 x 240,
//! so a run starting at x 20 has 280 pt of room -- 38 characters -- before the
//! page edge stops it, and anything longer is what a wrap is for.
//!
//! The standard paragraph is three lines at a 14 pt pitch, the second the
//! widest at 24 characters, so the paragraph's measure is 172.8 pt from x 20;
//! and a second paragraph 52 pt below the last line. Everything is one text
//! object positioned by relative `Td`, which is the case a moved line has to be
//! most careful with: every line after it, in the paragraph or not, is placed
//! from the line matrix the moved one leaves behind.
use super::layout_tests::{in_default_box, reader_line_starts, shows};
use super::*;
use lopdf::dictionary;

pub(super) const FIRST: &str = "FIRST ONE SECOND THIRD";
pub(super) const WIDEST: &str = "FIFTY NINE ONCE AND DONE";
pub(super) const LAST: &str = "TEN";
pub(super) const NEXT: &str = "SECOND BRANCH";
/// 47 characters: 338.4 pt, past the 280 pt the line has, and 24 + 21 at the
/// paragraph's measure, breaking at the space after DONE.
pub(super) const LONGER: &str = "FIFTY NINE ONCE AND DONE THEN FIRST AND SECOND";

/// A page whose structure tree gives `blocks[i]` the MCIDs of paragraph `i`.
pub(super) fn tagged(content: &str, blocks: &[&[i64]]) -> Document {
    let (mut doc, _, _, _) = fonts::tests::fixture();
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let pages = doc
        .get_dictionary(page)
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    let pages = doc.get_dictionary_mut(pages).unwrap();
    pages.set("Kids", vec![Object::Reference(page)]);
    pages.set("Count", 1);
    let stream = doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()));
    let root = doc.new_object_id();
    let document = doc.new_object_id();
    let paragraphs: Vec<ObjectId> = blocks.iter().map(|_| doc.new_object_id()).collect();
    let mut slots = vec![Object::Null; blocks.iter().map(|b| b.len()).sum()];
    for (id, mcids) in paragraphs.iter().zip(blocks) {
        for mcid in *mcids {
            slots[*mcid as usize] = Object::Reference(*id);
        }
        doc.objects.insert(
            *id,
            dictionary! {
                "Type" => "StructElem", "S" => "P", "P" => document, "Pg" => page,
                "K" => mcids.iter().map(|m| Object::Integer(*m)).collect::<Vec<_>>(),
            }
            .into(),
        );
    }
    let parents =
        doc.add_object(dictionary! { "Nums" => vec![Object::Integer(0), Object::Array(slots)] });
    doc.objects.insert(
        root,
        dictionary! { "Type" => "StructTreeRoot", "K" => vec![Object::Reference(document)], "ParentTree" => parents }
            .into(),
    );
    doc.objects.insert(
        document,
        dictionary! { "Type" => "StructElem", "S" => "Document", "P" => root, "Pg" => page,
        "K" => paragraphs.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>() }
        .into(),
    );
    let dict = doc.get_dictionary_mut(page).unwrap();
    dict.set("Contents", stream);
    dict.set("StructParents", 0);
    let catalog = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    doc.get_dictionary_mut(catalog)
        .unwrap()
        .set("StructTreeRoot", root);
    doc
}

/// The standard paragraph's lines, then whatever `after` adds to the text
/// object, with the next paragraph `gap` points below the last line.
pub(super) fn content(gap: f64, after: &str) -> String {
    format!(
        "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC \
         0 -14 Td /P <</MCID 1>> BDC ({WIDEST}) Tj EMC \
         0 -14 Td /P <</MCID 2>> BDC ({LAST}) Tj EMC \
         0 -{gap} Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC {after}ET"
    )
}

pub(super) fn paragraph(gap: f64) -> Document {
    tagged(&content(gap, ""), &[&[0, 1, 2], &[3]])
}

/// `content` with the next paragraph's line left untagged: on a tagged page that
/// is text the editor keeps read-only, so nothing can move it out of the way.
fn untagged_next(content: &str) -> String {
    let tagged = format!("/P <</MCID 3>> BDC ({NEXT}) Tj EMC");
    assert!(content.contains(&tagged));
    content.replace(&tagged, &format!("({NEXT}) Tj"))
}

/// [`paragraph`] with [`untagged_next`].
fn fixed_below(gap: f64) -> Document {
    tagged(&untagged_next(&content(gap, "")), &[&[0, 1, 2]])
}

fn index_of(doc: &Document, text: &str) -> usize {
    scan(doc, 0)
        .unwrap()
        .runs
        .iter()
        .position(|run| run.text == text)
        .unwrap_or_else(|| panic!("no run {text}"))
}

fn run(doc: &Document, text: &str) -> Run {
    scan(doc, 0).unwrap().runs[index_of(doc, text)].clone()
}

pub(super) fn refusal(doc: &Document, text: &str, replacement: &str) -> String {
    let mut copy = doc.clone();
    let before = copy.objects.clone();
    let error = write(
        &mut copy,
        &[in_default_box(doc, index_of(doc, text), replacement)],
    )
    .expect_err("the edit was accepted");
    assert_eq!(copy.objects, before, "{replacement} changed the document");
    error
}

pub(super) fn wrapped(doc: &Document, text: &str, replacement: &str) -> Document {
    let mut copy = doc.clone();
    write(
        &mut copy,
        &[in_default_box(doc, index_of(doc, text), replacement)],
    )
    .unwrap_or_else(|error| panic!("{replacement}: {error}"));
    copy
}

// The edit is laid out at the paragraph's measure, its second line goes where
// the paragraph's next line was, and that line moves down one pitch. Nothing
// else on the page moves, down to the bit: the next paragraph is placed by a
// Td chained through every moved line, and it lands exactly where it did.
#[test]
fn an_edit_past_the_page_edge_wraps_and_moves_the_rest_of_its_paragraph_down() {
    let doc = paragraph(52.);
    // Unwrapped, the text needs 338.4 pt and the line has 280.
    let saved = wrapped(&doc, WIDEST, LONGER);
    let runs = scan(&saved, 0).unwrap().runs;
    // The blank runs are the cursor restorations every replacement ends with.
    let texts: Vec<&str> = runs
        .iter()
        .map(|run| run.text.trim_end())
        .filter(|text| !text.is_empty())
        .collect();
    assert_eq!(
        texts,
        [
            FIRST,
            "FIFTY NINE ONCE AND DONE",
            "THEN FIRST AND SECOND",
            LAST,
            NEXT
        ]
    );
    let at = |text: &str| {
        let run = runs.iter().find(|run| run.text.trim_end() == text).unwrap();
        (run.matrix[4], run.matrix[5])
    };
    assert_eq!(at(FIRST), (20., 200.));
    assert_eq!(at("FIFTY NINE ONCE AND DONE"), (20., 186.));
    // The continuation starts at the paragraph's left edge, one pitch down.
    let (x, y) = at("THEN FIRST AND SECOND");
    assert!(
        (x - 20.).abs() < 0.0001 && (y - 172.).abs() < 0.0001,
        "{x} {y}"
    );
    // The last line moved down by the one line the edit added.
    let (x, y) = at(LAST);
    assert!(
        (x - 20.).abs() < 0.0001 && (y - 158.).abs() < 0.0001,
        "{x} {y}"
    );
    assert_eq!(at(NEXT), (20., 120.));
    // Its own bytes are the source's; only where it is drawn changed.
    assert!(shows(&saved).contains(&Object::string_literal(LAST)));
    // And every line a reader places from the line matrix -- the one after
    // the moved line above all -- starts at the bits it always did.
    let source = reader_line_starts(&doc);
    let after = reader_line_starts(&saved);
    let next = |starts: &[(Object, Option<[u32; 2]>)]| {
        starts
            .iter()
            .find(|(show, _)| *show == Object::string_literal(NEXT))
            .unwrap()
            .1
    };
    assert_eq!(next(&after), next(&source));
    // The structure is untouched: the tags still own the same content.
    assert!(scan(&saved, 0).is_ok());
}

// A paragraph with no room below it is refused, and says why: the lines it
// would move have nowhere to go.
#[test]
fn a_paragraph_with_no_room_below_is_refused_with_the_reason() {
    // Text 14 pt below that cannot move: it is the paragraph's own pitch, so
    // the last line would land on it.
    let error = refusal(&fixed_below(14.), WIDEST, LONGER);
    assert!(
        error.contains("its lines would move onto what is below it"),
        "{error}"
    );
    // 28 pt below is one blank line, a paragraph break, which the wrap keeps;
    // 42 pt below leaves room for a line and the break after it. 35 pt leaves
    // 6 of the break's 13, which is the half a break gives up when the page
    // has no other room (`BREAK_GIVE`), and no less.
    let error = refusal(&fixed_below(28.), WIDEST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
    wrapped(&fixed_below(42.), WIDEST, LONGER);
    wrapped(&fixed_below(35.), WIDEST, LONGER);
}

// The next paragraph set one pitch below is in the way, and moves down with
// the paragraph's lines by the line the edit added, keeping the gap it had.
#[test]
fn the_next_paragraph_moves_down_when_the_lines_would_land_on_it() {
    let doc = paragraph(14.);
    assert_eq!(at(&placed_runs(&doc), NEXT), (20., 158.));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    assert!(near(at(&runs, NEXT), (20., 144.)), "{runs:?}");
    // The paragraph's last line wrapping: nothing of it moves, and its own
    // new line is what lands on the next paragraph.
    let runs = placed_runs(&wrapped(&doc, LAST, LONGER));
    assert!(
        near(at(&runs, "THEN FIRST AND SECOND"), (20., 158.)),
        "{runs:?}"
    );
    assert!(near(at(&runs, NEXT), (20., 144.)), "{runs:?}");
    // Another block's word beside the paragraph's short last line is where the
    // edit's new line reaches, and moves down with the line it is beside.
    let beside = tagged(
        &content(52., "130 52 Td /P <</MCID 4>> BDC (BY) Tj EMC "),
        &[&[0, 1, 2], &[3], &[4]],
    );
    assert_eq!(at(&placed_runs(&beside), "BY"), (150., 172.));
    let runs = placed_runs(&wrapped(&beside, WIDEST, LONGER));
    assert!(near(at(&runs, "BY"), (150., 158.)), "{runs:?}");
}

// A block that moves may land on the one after it, which moves too, and so may
// one that would close up the paragraph break under it: a gap takes the added
// line only when a blank line is left, and nothing after that gap moves.
#[test]
fn blocks_below_move_as_far_as_the_first_gap_that_takes_the_added_line() {
    let three = |gap: f64| {
        tagged(
            &content(14., &format!("0 -{gap} Td /P <</MCID 4>> BDC (BY) Tj EMC ")),
            &[&[0, 1, 2], &[3], &[4]],
        )
    };
    let runs = placed_runs(&wrapped(&three(14.), WIDEST, LONGER));
    assert!(near(at(&runs, NEXT), (20., 144.)), "{runs:?}");
    assert!(near(at(&runs, "BY"), (20., 130.)), "{runs:?}");
    // One blank line between the two is a paragraph break, and closing it moves
    // the block after it too; with a line more of space, that space takes it.
    let runs = placed_runs(&wrapped(&three(28.), WIDEST, LONGER));
    assert!(near(at(&runs, NEXT), (20., 144.)), "{runs:?}");
    assert!(near(at(&runs, "BY"), (20., 116.)), "{runs:?}");
    let doc = three(42.);
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, NEXT), (20., 144.)), "{runs:?}");
    assert_eq!(at(&runs, "BY"), at(&placed_runs(&doc), "BY"));
}

// The edit's first line may overlap the line under it by the sliver one line
// pitch leaves, as the source did; that is not landing on it. Here a word of
// another block sits under the end of the edited line, beyond where the edit's
// new line reaches, and stays where it is.
#[test]
fn a_block_the_edited_line_only_grazes_stays() {
    let doc = tagged(
        &content(52., "155 55 Td /P <</MCID 4>> BDC (BY) Tj EMC "),
        &[&[0, 1, 2], &[3], &[4]],
    );
    assert_eq!(at(&placed_runs(&doc), "BY"), (175., 175.));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    assert_eq!(at(&runs, "BY"), (175., 175.));
    // Deeper than a graze, inside the box of the line the edit replaces: the
    // source already set the two over each other there, and the edit's ink
    // over it is the edited line's own, not a landing.
    let inside = tagged(
        &content(52., "155 58 Td /P <</MCID 4>> BDC (BY) Tj EMC "),
        &[&[0, 1, 2], &[3], &[4]],
    );
    assert_eq!(at(&placed_runs(&inside), "BY"), (175., 178.));
    let runs = placed_runs(&wrapped(&inside, WIDEST, LONGER));
    assert_eq!(at(&runs, "BY"), (175., 178.));
    // A word under the paragraph's end one line below its last line is below
    // the paragraph, although not below `TEN`: `TEN` moving down beside it
    // would close the break between them, so it moves down the same line.
    let under = tagged(
        &content(52., "155 38 Td /P <</MCID 4>> BDC (BY) Tj EMC "),
        &[&[0, 1, 2], &[3], &[4]],
    );
    let runs = placed_runs(&wrapped(&under, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    assert!(near(at(&runs, "BY"), (175., 144.)), "{runs:?}");
    // Text in a column beside the paragraph is not below it, and nothing
    // keeps a break from it: untagged, at (250, 160), it could not move, and
    // the wrap stands.
    let column = tagged(&content(52., "230 40 Td (BY) Tj "), &[&[0, 1, 2], &[3]]);
    let runs = placed_runs(&wrapped(&column, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    // Tagged, it could move, and stays where it is.
    let column = tagged(
        &content(52., "230 40 Td /P <</MCID 4>> BDC (BY) Tj EMC "),
        &[&[0, 1, 2], &[3], &[4]],
    );
    let runs = placed_runs(&wrapped(&column, WIDEST, LONGER));
    assert_eq!(at(&runs, "BY"), (250., 160.));
}

// When the edited line is the paragraph's last, the edit's own new last line
// is its bottom, and keeps the break below it like a moved line: the next
// paragraph moves down with it, and text that cannot move refuses the wrap.
#[test]
fn the_edits_new_last_line_keeps_the_break_below_it() {
    let runs = placed_runs(&wrapped(&paragraph(28.), LAST, LONGER));
    assert!(
        near(at(&runs, "THEN FIRST AND SECOND"), (20., 158.)),
        "{runs:?}"
    );
    assert!(near(at(&runs, NEXT), (20., 130.)), "{runs:?}");
    let error = refusal(&fixed_below(28.), LAST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
    wrapped(&fixed_below(42.), LAST, LONGER);
    // Half the break, measured from the bottom's own box as a whole one is.
    wrapped(&fixed_below(35.), LAST, LONGER);
    // The bottom is as wide as the edit's lines, not as the run was: `BY` is
    // right of `TEN` and under the new line, a blank line below.
    let under = tagged(
        &content(52., "130 24 Td /P <</MCID 4>> BDC (BY) Tj EMC "),
        &[&[0, 1, 2], &[3], &[4]],
    );
    assert_eq!(at(&placed_runs(&under), "BY"), (150., 144.));
    let runs = placed_runs(&wrapped(&under, LAST, LONGER));
    assert!(near(at(&runs, "BY"), (150., 130.)), "{runs:?}");
}

// The added line is spread over the breaks below: each block moves as far as
// the one above it did, less what its break has beyond a blank line (13 pt
// here), and the first that need not move ends it. Breaks of 20 pt give 7 each,
// so the line of 14 pt takes two of them: the next paragraph moves 7, and the
// block after it not at all.
#[test]
fn the_added_lines_are_spread_over_the_breaks_below() {
    let doc = tagged(
        &content(
            35.,
            "0 -35 Td /P <</MCID 4>> BDC (BY) Tj EMC 0 -35 Td /P <</MCID 5>> BDC (ONE) Tj EMC ",
        ),
        &[&[0, 1, 2], &[3], &[4], &[5]],
    );
    let before = placed_runs(&doc);
    assert_eq!(at(&before, NEXT), (20., 137.));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    assert!(near(at(&runs, NEXT), (20., 130.)), "{runs:?}");
    assert!(near(at(&runs, "BY"), (20., 102.)), "{runs:?}");
    assert_eq!(at(&runs, "ONE"), at(&before, "ONE"));
}

// A break that absorbs the added line all but exactly leaves the block below it
// a few thousandths of a point to go, which is no move at all: here moving the
// next paragraph by it would bring it closer to the untagged line set one pitch
// under it, which nothing can move, and refuse the wrap for nothing.
#[test]
fn a_block_left_a_few_thousandths_to_go_stays() {
    let doc = tagged(&content(41.995, "0 -14 Td (BY) Tj "), &[&[0, 1, 2], &[3]]);
    let before = placed_runs(&doc);
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    assert_eq!(at(&runs, NEXT), at(&before, NEXT));
    // With nothing below it the move would not be refused, and it stays too.
    // (Above, a refused move is taken by the break giving up half its blank
    // line instead, which ends in the same place.)
    let alone = tagged(&content(41.995, ""), &[&[0, 1, 2], &[3]]);
    let before = placed_runs(&alone);
    let runs = placed_runs(&wrapped(&alone, WIDEST, LONGER));
    assert_eq!(at(&runs, NEXT), at(&before, NEXT));
}

// A paragraph break is between two blocks, not between two lines that share
// extent along the line: `TEN`, the paragraph's short last line, ends at 41.6,
// and the next paragraph's first line is indented to 100. Measured from the
// wide line above `TEN` there would be room to spare; from `TEN` a 20 pt break
// has 7 pt over a blank line, so the next paragraph moves 7. Text below that
// cannot move takes the added line only by the break giving up half its blank
// line, 6.5 of the 13 (`BREAK_GIVE`): 20 less the 14 of the line leaves 6, and
// a 19 pt break leaves 5, which is less than half and refuses the wrap.
#[test]
fn a_short_last_line_keeps_the_break_above_an_indented_paragraph() {
    let indented =
        |gap: f64| content(gap, "").replace(&format!("0 -{gap} Td"), &format!("80 -{gap} Td"));
    let doc = tagged(&indented(35.), &[&[0, 1, 2], &[3]]);
    assert_eq!(at(&placed_runs(&doc), NEXT), (100., 137.));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    assert!(near(at(&runs, NEXT), (100., 130.)), "{runs:?}");
    let fixed = |gap: f64| tagged(&untagged_next(&indented(gap)), &[&[0, 1, 2]]);
    let runs = placed_runs(&wrapped(&fixed(35.), WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    let error = refusal(&fixed(34.), WIDEST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
}

// A block that would have to leave the page to make room refuses the wrap, as
// the paragraph's own line at the foot of the page does.
#[test]
fn a_block_below_that_would_leave_the_page_refuses_the_wrap() {
    let low = |start: f64| {
        tagged(
            &content(14., "").replace("20 200 Td", &format!("20 {start} Td")),
            &[&[0, 1, 2], &[3]],
        )
    };
    // The next paragraph's baseline at 26 goes to 12, whose box ends 9 above
    // the foot of the page; at 12 it would go to -2.
    wrapped(&low(68.), WIDEST, LONGER);
    let error = refusal(&low(54.), WIDEST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
}

// A page full to its foot: two paragraphs below the edit, each after a break
// of one blank line, 13 pt, the last one 7 pt above the foot. Moving both the
// 14 pt the added line needs would take the last off the page, so each break
// gives up half its blank line (`BREAK_GIVE`) instead: the first 7 pt, which
// moves the next paragraph 7, and the second the other 7, which moves nothing.
#[test]
fn a_full_page_takes_a_wrap_in_half_of_two_paragraph_breaks() {
    let doc = tagged(
        &content(28., "0 -28 Td /P <</MCID 4>> BDC (BY) Tj EMC ").replace("20 200 Td", "20 94 Td"),
        &[&[0, 1, 2], &[3], &[4]],
    );
    let before = placed_runs(&doc);
    assert_eq!(at(&before, NEXT), (20., 38.));
    assert_eq!(at(&before, "BY"), (20., 10.));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 52.)), "{runs:?}");
    assert!(near(at(&runs, NEXT), (20., 31.)), "{runs:?}");
    assert_eq!(at(&runs, "BY"), (20., 10.));
    // Half a blank line from each is all a break gives: with the second break
    // 1 pt narrower the two give 13 of the 14, and the last paragraph, its box
    // now on the foot of the page, would have to leave it for the other 1.
    let tighter = tagged(
        &content(28., "0 -27 Td /P <</MCID 4>> BDC (BY) Tj EMC ").replace("20 200 Td", "20 86 Td"),
        &[&[0, 1, 2], &[3], &[4]],
    );
    let error = refusal(&tighter, WIDEST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
}

// A block with text above the edited line is not below the paragraph -- a
// column beside it, a heading set in the margin -- and is not moved: the wrap
// is refused as though it could not move at all.
#[test]
fn a_block_reaching_above_the_edited_line_is_not_moved() {
    let doc = tagged(
        &content(14., "200 62 Td /P <</MCID 4>> BDC (BY) Tj EMC "),
        &[&[0, 1, 2], &[3, 4]],
    );
    assert_eq!(at(&placed_runs(&doc), "BY"), (220., 220.));
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
}

// A block the writer cannot move stays, and the wrap is refused as though it
// were any other text: here one of its shows is a spacer, a tab's space inside
// an ActualText span whose grammar admits one position and one show, and then
// a second line of it is set on a skewed matrix, which the editor keeps
// read-only where it is -- the block's first line is what the moved lines land
// on. Text an ActualText span describes does move, inside its span
// (`carried_tests`); until 2026-10-06 that was the first case here.
#[test]
fn a_block_below_that_cannot_be_moved_refuses_the_wrap() {
    for next in [
        "/P <</MCID 3>> BDC (SECOND) Tj /Span <</ActualText (\t)>> BDC ( ) Tj EMC \
         (BRANCH) Tj EMC"
            .to_string(),
        format!("/P <</MCID 3>> BDC ({NEXT}) Tj 1 0 0.2 1 20 100 Tm (BY) Tj EMC"),
    ] {
        let doc = tagged(
            &content(14., "").replace(&format!("/P <</MCID 3>> BDC ({NEXT}) Tj EMC"), &next),
            &[&[0, 1, 2], &[3]],
        );
        let error = refusal(&doc, WIDEST, LONGER);
        assert!(error.contains("what is below it"), "{next}: {error}");
    }
    // Under a clip drawn as a path, which nothing checks a moved run against:
    // moved, the line would leave its own clip and not be drawn at all.
    let clipped = tagged(
        &content(14., "").replace(
            &format!("0 -14 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET"),
            &format!(
                "ET q 0 150 m 300 150 l 300 175 l 0 175 l h W n BT /F1 12 Tf 20 158 Td \
                 /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET Q"
            ),
        ),
        &[&[0, 1, 2], &[3]],
    );
    let error = refusal(&clipped, WIDEST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
}

// A pending edit of a block the wrap moves down would be written where it was,
// on the line the wrap has just filled.
#[test]
fn a_wrap_that_moves_the_next_paragraph_refuses_an_edit_of_it() {
    for gap in [14., 52.] {
        let doc = paragraph(gap);
        let wrap = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
        let next = in_default_box(&doc, index_of(&doc, NEXT), "SECOND BRAND");
        let result = write(&mut doc.clone(), &[wrap, next]);
        match gap {
            14. => assert!(result.unwrap_err().contains("another pending edit")),
            _ => assert!(result.is_ok(), "{result:?}"),
        }
    }
}

// An untagged page has no answer to which lines are one paragraph, so its
// refusal is the one it always had.
// With no tags, the lines give the blocks (`blocks.rs`): the standard
// paragraph is three lines at one pitch, font and left edge, and the next is
// 52 pt below, past three ems. The wrap is the tagged one to the point.
#[test]
fn an_untagged_paragraph_wraps_by_the_blocks_its_lines_give() {
    let bare = content(52., "")
        .replace(" /P <</MCID 0>> BDC", "")
        .replace(" /P <</MCID 1>> BDC", "")
        .replace(" /P <</MCID 2>> BDC", "")
        .replace(" /P <</MCID 3>> BDC", "")
        .replace(" EMC", "");
    let doc = super::layout_tests::synthetic(&bare);
    let untagged = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    let tagged = placed_runs(&wrapped(&paragraph(52.), WIDEST, LONGER));
    assert_eq!(untagged, tagged);
    assert!(near(at(&untagged, LAST), (20., 158.)), "{untagged:?}");
    // Short of the page's edge the two differ. Five letters past the widest
    // line wrap on the tagged page, whose tags say this is a paragraph and
    // that its widest line is its measure. Blocks read off the lines are not
    // trusted that far: the line grows along itself, as it always did.
    let few = "FIFTY NINE ONCE AND DONE THEN";
    let untagged = placed_runs(&wrapped(&doc, WIDEST, few));
    assert!(near(at(&untagged, few), (20., 186.)), "{untagged:?}");
    assert!(near(at(&untagged, LAST), (20., 172.)), "{untagged:?}");
    let tagged = placed_runs(&wrapped(&paragraph(52.), WIDEST, few));
    assert!(near(at(&tagged, LAST), (20., 158.)), "{tagged:?}");
}

// A run set a little below the line it is in -- the lowered E of the TeX
// logo, a subscript -- is on that line: on a page without tags the paragraph
// is still one block, and the run flows after the edit as the rest of the line
// does, as far below the line it lands on as it was below its own.
#[test]
fn a_lowered_run_on_an_untagged_line_flows_with_it() {
    let doc = super::layout_tests::synthetic(&format!(
        "BT /F1 12 Tf 1 0 0 1 20 200 Tm ({FIRST}) Tj 1 0 0 1 20 186 Tm ({WIDEST}) Tj \
         1 0 0 1 200 184 Tm (E) Tj 1 0 0 1 20 172 Tm ({LAST}) Tj \
         1 0 0 1 20 120 Tm ({NEXT}) Tj ET"
    ));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    // THEN FIRST AND SECOND ends at 20 + 21 x 7.2 = 171.2, and the E follows
    // it by the 7.2 pt it followed DONE by.
    assert!(near(at(&runs, "E"), (178.4, 170.)), "{runs:?}");
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
}

// Text flowing onto a new line below moves towards whatever is below its own
// line, and may not close the gap to it to less than a blank line. A run set a
// little below that line, before the edit, is on the line and not below it:
// the lowered E of the TeX logo stays where it is, and the text after the
// edit still flows past it onto the next line.
#[test]
fn a_lowered_run_before_the_edit_is_not_below_the_text_that_flows() {
    let doc = super::layout_tests::synthetic(&format!(
        "BT /F1 12 Tf 1 0 0 1 20 200 Tm ({FIRST}) Tj 1 0 0 1 20 184 Tm (E) Tj \
         1 0 0 1 30 186 Tm ({WIDEST}) Tj 1 0 0 1 210 186 Tm (TIDE) Tj \
         1 0 0 1 20 172 Tm ({LAST}) Tj 1 0 0 1 20 120 Tm ({NEXT}) Tj ET"
    ));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, "E"), (20., 184.)), "{runs:?}");
    // FIRST AND SECOND ends at 20 + 16 x 7.2 = 135.2, and TIDE follows it by
    // the 7.2 pt it followed DONE by.
    assert!(near(at(&runs, "TIDE"), (142.4, 172.)), "{runs:?}");
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
}

// On a page without tags, text that stays beside a line the wrap moves would
// come apart from it: a label and its entry, two cells of a row. Beside a line
// that stays, it may. With tags, the tags say what belongs together.
#[test]
fn text_beside_a_line_that_moves_refuses_the_wrap_on_an_untagged_page() {
    let beside = |baseline: f64| {
        super::layout_tests::synthetic(
            &content(52., &format!("200 {} Td (SIDE) Tj ", baseline - 120.))
                .replace(" /P <</MCID 0>> BDC", "")
                .replace(" /P <</MCID 1>> BDC", "")
                .replace(" /P <</MCID 2>> BDC", "")
                .replace(" /P <</MCID 3>> BDC", "")
                .replace(" EMC", ""),
        )
    };
    let doc = beside(172.);
    assert_eq!(at(&placed_runs(&doc), "SIDE"), (220., 172.));
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(
        error.contains("out of line with the text beside them"),
        "{error}"
    );
    let doc = beside(200.);
    assert_eq!(at(&placed_runs(&doc), "SIDE"), (220., 200.));
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, "SIDE"), (220., 200.)), "{runs:?}");
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    // A drawing beside the moved line, the rule a label is set against.
    let ruled = |baseline: f64| {
        super::layout_tests::synthetic(&format!(
            "200 {} 60 1 re f {}",
            baseline - 2.,
            content(52., "")
                .replace(" /P <</MCID 0>> BDC", "")
                .replace(" /P <</MCID 1>> BDC", "")
                .replace(" /P <</MCID 2>> BDC", "")
                .replace(" /P <</MCID 3>> BDC", "")
                .replace(" EMC", "")
        ))
    };
    let error = refusal(&ruled(172.), WIDEST, LONGER);
    assert!(
        error.contains("out of line with the text beside them"),
        "{error}"
    );
    wrapped(&ruled(200.), WIDEST, LONGER);
    for turn in [90, 180, 270] {
        for (make, expected) in [(beside as fn(f64) -> Document, "text"), (ruled, "drawing")] {
            for (baseline, blocked) in [(172., true), (200., false)] {
                let mut doc = make(baseline);
                let page = crate::pagetree::ordered_pages(&doc)[0];
                doc.get_dictionary_mut(page).unwrap().set("Rotate", turn);
                if blocked {
                    let why = refusal(&doc, WIDEST, LONGER);
                    assert!(why.contains("out of line"), "{expected}, {turn}: {why}");
                } else {
                    wrapped(&doc, WIDEST, LONGER);
                }
            }
        }
    }
    let tagged = tagged(
        &content(52., "200 52 Td /P <</MCID 4>> BDC (SIDE) Tj EMC "),
        &[&[0, 1, 2], &[3], &[4]],
    );
    let runs = placed_runs(&wrapped(&tagged, WIDEST, LONGER));
    assert!(near(at(&runs, "SIDE"), (220., 172.)), "{runs:?}");
}

// A column of prose beside the paragraph is level with its lines by
// coincidence: on one baseline grid, every line of it is. A wrap moves the
// paragraph's lines level with other lines of the column, and that is not
// text coming apart. A block beside it of two lines, or narrower than half the
// paragraph, is a row's cells or a label, and still refuses the wrap.
//
// The paragraph is the right-hand column, whose lines end at the page edge:
// that is the wrap's trigger. A left-hand column's lines end at the text across
// the gutter instead, which does not trigger it (`Room::Line`).
#[test]
fn a_column_beside_the_paragraph_does_not_refuse_the_wrap_on_an_untagged_page() {
    // The paragraph moved to x 120, so its widest line ends at 292.8 on the
    // 300 pt page; the column's lines at x 6 on the paragraph's 14 pt grid.
    let column = |x: usize, top: usize, lines: usize, text: &str| {
        let mut body = String::new();
        for line in 0..lines {
            body.push_str(&format!(
                "BT /F1 12 Tf {x} {} Td ({text}) Tj ET ",
                top - 14 * line
            ));
        }
        super::layout_tests::synthetic(&format!(
            "{body}{}",
            content(70., "")
                .replacen("20 200 Td", "120 200 Td", 1)
                .replace(" /P <</MCID 0>> BDC", "")
                .replace(" /P <</MCID 1>> BDC", "")
                .replace(" /P <</MCID 2>> BDC", "")
                .replace(" /P <</MCID 3>> BDC", "")
                .replace(" EMC", "")
        ))
    };
    // Thirteen characters, 93.6 pt, ending at 99.6: over half the paragraph's
    // 172.8, and a gutter of 20.4 pt, over the one em between two blocks.
    let wide = "BRANCH SECOND";
    let runs = placed_runs(&wrapped(&column(6, 200, 5, wide), WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (120., 158.)), "{runs:?}");
    assert!(near(at(&runs, wide), (6., 200.)), "{runs:?}");
    // Each beside TEN, the line the wrap moves: two lines at 186 and 172, and
    // five narrow ones from 200.
    for (x, top, lines, text) in [(6, 186, 2, wide), (6, 200, 5, "SIDE")] {
        let error = refusal(&column(x, top, lines, text), WIDEST, LONGER);
        assert!(
            error.contains("out of line with the text beside them"),
            "{x} {top} {lines} x {text}: {error}"
        );
    }
}

// A column's headings, and a paragraph's last line where the geometry reads it
// as a block of its own, are short: one line, often narrow. Set within a
// column that lies wholly to one side of the paragraph, they are the column's,
// and a wrap may move the paragraph's lines past them. The same text in the
// gutter, or under a block that spans the paragraph, is a label beside an
// entry and still refuses.
#[test]
fn a_short_line_within_a_column_beside_the_paragraph_does_not_refuse_the_wrap() {
    // The paragraph at x 120 as above; `extra` goes before it.
    let page = |extra: &str| {
        super::layout_tests::synthetic(&format!(
            "{extra}{}",
            content(70., "")
                .replacen("20 200 Td", "120 200 Td", 1)
                .replace(" /P <</MCID 0>> BDC", "")
                .replace(" /P <</MCID 1>> BDC", "")
                .replace(" /P <</MCID 2>> BDC", "")
                .replace(" /P <</MCID 3>> BDC", "")
                .replace(" EMC", "")
        ))
    };
    let lines = |x: usize, tops: &[usize], text: &str| {
        tops.iter()
            .map(|top| format!("BT /F1 12 Tf {x} {top} Td ({text}) Tj ET "))
            .collect::<String>()
    };
    // The heading beside LAST, the line the wrap moves from 172 to 158, and
    // three lines at x 6, 93.6 pt wide, 42 pt below it: over the three ems two
    // lines of one block may be apart.
    let column = lines(6, &[130, 116, 102], "BRANCH SECOND");
    // Half a point left of the column's edge: headings and last lines are not
    // cut to the column's measure (`COLUMN_SLACK`).
    let heading = "BT /F1 12 Tf 5.5 172 Td (SIDE) Tj ET ".to_string();
    let runs = placed_runs(&wrapped(
        &page(&format!("{column}{heading}")),
        WIDEST,
        LONGER,
    ));
    assert!(near(at(&runs, LAST), (120., 158.)), "{runs:?}");
    assert!(near(at(&runs, "SIDE"), (5.5, 172.)), "{runs:?}");
    // Refused: with no column; in the gutter, past the column's 99.6 (at 6 pt,
    // so that 14.4 pt are left before the paragraph, more than the one em that
    // separates two blocks on a line); and under three lines that span the
    // paragraph, from x 6 to past its 292.8.
    let across = lines(6, &[272, 258, 244], "BRANCH SECOND BRANCH SECOND BRANCH");
    for (name, extra) in [
        ("alone", heading.clone()),
        (
            "gutter",
            format!("{column}BT /F1 6 Tf 102 172 Td (I) Tj ET "),
        ),
        ("across", format!("{across}{heading}")),
    ] {
        let doc = page(&extra);
        let result = write(
            &mut doc.clone(),
            &[in_default_box(&doc, index_of(&doc, WIDEST), LONGER)],
        );
        assert!(
            result
                .as_ref()
                .is_err_and(|error| error.contains("out of line with the text beside them")),
            "{name}: {result:?}"
        );
    }
}

// The paragraph as the left-hand column: its lines end where the column across
// the gutter starts, not at the page edge. A column's text ends a line as the
// page edge does, so the line wraps, and nothing in the column moves. Text there
// that is not a column, beside the line the wrap moves, still refuses it.
#[test]
fn a_line_that_reaches_the_next_column_wraps_on_an_untagged_page() {
    // Lines at x 206: 13.2 pt of gutter after the widest line's 192.8, and a
    // 13-character line ends at 299.6 on the 300 pt page.
    let right = |top: usize, lines: usize, text: &str| {
        let mut body = String::new();
        for line in 0..lines {
            body.push_str(&format!(
                "BT /F1 12 Tf 206 {} Td ({text}) Tj ET ",
                top - 14 * line
            ));
        }
        super::layout_tests::synthetic(&format!(
            "{} {body}",
            content(52., "")
                .replace(" /P <</MCID 0>> BDC", "")
                .replace(" /P <</MCID 1>> BDC", "")
                .replace(" /P <</MCID 2>> BDC", "")
                .replace(" /P <</MCID 3>> BDC", "")
                .replace(" EMC", "")
        ))
    };
    let wide = "BRANCH SECOND";
    let doc = right(200, 5, wide);
    let before: Vec<_> = placed_runs(&doc)
        .into_iter()
        .filter(|(text, _, _)| text == wide)
        .collect();
    let runs = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    let after: Vec<_> = runs
        .into_iter()
        .filter(|(text, _, _)| text == wide)
        .collect();
    assert_eq!(after, before, "the column moved");
    // The widest line as two runs, and the edit to the first: the push carries
    // the second along the line until the column stops it, and the line wraps
    // there as it does at the column's edge itself.
    let split = |doc: &Document| {
        let mut doc = doc.clone();
        let page = crate::pagetree::ordered_pages(&doc)[0];
        let contents = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Contents")
            .unwrap()
            .as_reference()
            .unwrap();
        let stream = doc
            .get_object_mut(contents)
            .unwrap()
            .as_stream_mut()
            .unwrap();
        let body = String::from_utf8(stream.content.clone()).unwrap().replace(
            &format!("({WIDEST}) Tj"),
            "(FIFTY NINE) Tj [-600 (ONCE AND DONE)] TJ",
        );
        stream.set_content(body.into_bytes());
        doc
    };
    let doc = split(&right(200, 5, wide));
    let runs = placed_runs(&wrapped(
        &doc,
        "FIFTY NINE",
        "FIFTY NINE THEN FIRST AND SECOND",
    ));
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    let after: Vec<_> = runs
        .into_iter()
        .filter(|(text, _, _)| text == wide)
        .collect();
    assert_eq!(after, before, "the column moved");
    // Beside TEN, the line the wrap moves: two lines at 186 and 172, and five
    // narrow ones from 200.
    for (top, lines, text) in [(186, 2, wide), (200, 5, "SIDE")] {
        let error = refusal(&right(top, lines, text), WIDEST, LONGER);
        assert!(
            error.contains("out of line with the text beside them"),
            "{top} {lines} x {text}: {error}"
        );
    }
}

/// The standard paragraph, tagged, with its widest line set as two runs and a
/// second column of five tagged lines at x 206, one paragraph of its own.
fn tagged_columns() -> Document {
    tagged_columns_at(206.)
}

/// [`tagged_columns`] with the second column at `x`.
fn tagged_columns_at(x: f64) -> Document {
    let mut body = content(52., "").replace(
        &format!("({WIDEST}) Tj"),
        "(FIFTY NINE) Tj [-600 (ONCE AND DONE)] TJ",
    );
    for line in 0..5 {
        body.push_str(&format!(
            " BT /F1 12 Tf {x} {} Td /P <</MCID {}>> BDC (BRANCH SECOND) Tj EMC ET",
            200 - 14 * line,
            4 + line
        ));
    }
    // A heading above both columns, reaching x 200: wider than the left
    // column's measure, but beside none of the column's lines.
    body.push_str(
        " BT /F1 12 Tf 20 226 Td /H1 <</MCID 9>> BDC (FIRSTFIRSTFIRSTFIRSTFIRST) Tj EMC ET",
    );
    tagged(&body, &[&[0, 1, 2], &[3], &[4, 5, 6, 7, 8], &[9]])
}

fn column(doc: &Document) -> Vec<(String, f64, f64)> {
    placed_runs(doc)
        .into_iter()
        .filter(|(text, _, _)| text == "BRANCH SECOND")
        .collect()
}

// On a tagged page the next column is where a line ends, as on an untagged
// one: the push stops at it and never moves its lines. On the IRS W-9 a
// left-column edit pushed the right-hand column's level line along with its
// own, because this was asked of untagged pages only.
#[test]
fn a_tagged_column_is_not_pushed_along_the_line_beside_it() {
    // At 206 there is a gutter, which stops the line by itself (`gutter`); set
    // flush at 192.8, where the widest line ends, there is none, and the
    // column's own lines are what the push stops at.
    for x in [206., 192.8] {
        let doc = tagged_columns_at(x);
        let before = column(&doc);
        assert_eq!(before.len(), 5);
        let saved = wrapped(&doc, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SECOND");
        assert_eq!(column(&saved), before, "the column at {x} moved");
        let runs = placed_runs(&saved);
        // Broken at the paragraph's measure, not at the room before the run
        // the line would push: that was two words a line.
        assert!(
            runs.iter()
                .any(|(text, _, _)| text.starts_with("FIFTY NINE THEN")),
            "{x}: {runs:?}"
        );
        assert!(
            at(&runs, LAST).1 < 172.,
            "{x}: the paragraph did not wrap: {runs:?}"
        );
    }
}

// A line stops before the gutter, not at the next column's text: the widest
// line on its side, level with the column, is the measure. Stopped at the
// column, a line filled the gutter until it touched it (the IRS W-4). TEN is on
// the paragraph's last line; twenty-five characters are 180 pt and would end at
// 200, past the middle of the 192.8..206 gutter, so the line wraps at 192.8. The
// heading above, which also reaches 200, is beside none of the column's lines
// and is not the measure.
#[test]
fn a_line_stops_before_the_gutter_and_wraps_at_its_columns_measure() {
    let doc = tagged_columns();
    // Twenty-four characters end at 192.8, the measure itself: the short last
    // line grows to it on its own line, and nothing below moves.
    let fits = placed_runs(&wrapped(&doc, LAST, "TEN AND ONE SECOND THIRD"));
    assert!(
        near(at(&fits, "TEN AND ONE SECOND THIRD"), (20., 172.)),
        "{fits:?}"
    );
    assert!(near(at(&fits, NEXT), (20., 120.)), "{fits:?}");
    // One more character on the widest line's first run pushes its second 3 pt
    // into the gutter, to 195.8, which half the gutter allows (199.4); two
    // more would push it to 203, past the middle but short of the column, and
    // the line wraps instead.
    let pushed = placed_runs(&wrapped(&doc, "FIFTY NINE", "FIFTY NINES"));
    assert!(
        near(at(&pushed, "ONCE AND DONE"), (102.2, 186.)),
        "{pushed:?}"
    );
    let pushed = wrapped(&doc, "FIFTY NINE", "FIFTY NINESS");
    for run in scan(&pushed, 0).unwrap().runs {
        if run.text != "BRANCH SECOND" && run.matrix[5] < 220. {
            assert!(
                run.display_rect[2] <= 199.41,
                "{} ends at {}",
                run.text,
                run.display_rect[2]
            );
        }
    }
    // Half the gutter is room (`GUTTER_SHARE`): with the column at 210 a line
    // may reach 201.4, so the same twenty-five characters end at 200 on their
    // own line, and nothing below moves.
    let wider = placed_runs(&wrapped(
        &tagged_columns_at(210.),
        LAST,
        "TEN AND ONE SECOND THIRDS",
    ));
    assert!(
        near(at(&wider, "TEN AND ONE SECOND THIRDS"), (20., 172.)),
        "{wider:?}"
    );
    assert!(near(at(&wider, NEXT), (20., 120.)), "{wider:?}");
    let saved = wrapped(&doc, LAST, "TEN AND ONE SECOND THIRDS");
    for run in scan(&saved, 0).unwrap().runs {
        if run.text != "BRANCH SECOND" && run.matrix[5] < 220. {
            assert!(
                run.display_rect[2] <= 192.81,
                "{} ends at {}",
                run.text,
                run.display_rect[2]
            );
        }
    }
    assert_eq!(column(&saved), column(&doc), "the column moved");
}

/// The standard paragraph with its widest line set as two runs, the second
/// placed by a displacement of one character from the cursor the first leaves:
/// `FIFTY NINE` from x 20 to 92, and `ONCE AND DONE` from x 99.2 to 192.8.
fn split_line(gap: f64, after: &str) -> Document {
    split_line_with(gap, after, "ONCE AND DONE")
}

/// [`split_line`] with other text in the run after the edit.
fn split_line_with(gap: f64, after: &str, rest: &str) -> Document {
    tagged(
        &content(gap, after).replace(
            &format!("({WIDEST}) Tj EMC"),
            &format!("(FIFTY NINE) Tj [-600 ({rest})] TJ EMC"),
        ),
        &[&[0, 1, 2], &[3]],
    )
}

/// Where every run with text is drawn, in reading order.
fn placed_runs(doc: &Document) -> Vec<(String, f64, f64)> {
    scan(doc, 0)
        .unwrap()
        .runs
        .iter()
        .filter(|run| !run.text.trim().is_empty())
        .map(|run| (run.text.clone(), run.matrix[4], run.matrix[5]))
        .collect()
}

fn at(runs: &[(String, f64, f64)], text: &str) -> (f64, f64) {
    let (_, x, y) = runs
        .iter()
        .find(|(run, ..)| run.trim_end() == text)
        .unwrap_or_else(|| panic!("no run {text} in {runs:?}"));
    (*x, *y)
}

fn near((x, y): (f64, f64), (ex, ey): (f64, f64)) -> bool {
    (x - ex).abs() < 0.0001 && (y - ey).abs() < 0.0001
}

// The rest of the edited line flows after the edit: here the edit wraps at
// the paragraph's measure, 172.8 pt, and `ONCE AND DONE` follows its second
// line with the gap it had, one character. Pushed along instead, the line
// would need 43 characters of the 38 the page has. The line below moves down the one line that was added, and the next
// paragraph stays where it was, down to the bits a reader places it from.
#[test]
fn the_text_after_the_edit_on_its_line_flows_after_it() {
    let doc = split_line(52., "");
    let saved = wrapped(&doc, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SEC");
    let runs = placed_runs(&saved);
    let texts: Vec<&str> = runs.iter().map(|(text, ..)| text.trim_end()).collect();
    assert_eq!(
        texts,
        [
            FIRST,
            "FIFTY NINE THEN FIRST",
            "AND SEC",
            "ONCE AND DONE",
            LAST,
            NEXT
        ]
    );
    assert!(near(at(&runs, "AND SEC"), (20., 172.)), "{runs:?}");
    // One character after `AND SEC`, which is 7 characters long.
    assert!(near(at(&runs, "ONCE AND DONE"), (77.6, 172.)), "{runs:?}");
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    assert_eq!(at(&runs, NEXT), (20., 120.));
    // It is the source's own show, moved: its leading displacement, which
    // said where it started, is what the move replaced.
    assert!(
        shows(&saved).contains(&Object::Array(vec![Object::string_literal(
            "ONCE AND DONE"
        )]))
    );
    let next = |starts: &[(Object, Option<[u32; 2]>)]| {
        starts
            .iter()
            .find(|(show, _)| *show == Object::string_literal(NEXT))
            .unwrap()
            .1
    };
    assert_eq!(
        next(&reader_line_starts(&saved)),
        next(&reader_line_starts(&doc))
    );
}

// The text after the edit follows the edit's last glyph where its ink ends,
// when that is past its advance: here `D` is reshaped to reach 0.6 pt past
// its own, and the gap of one character is kept from there rather than from
// the advance, so the overhang is not drawn into the run that follows.
#[test]
fn text_after_the_edit_keeps_its_gap_from_an_overhanging_last_glyph() {
    let mut doc = split_line(52., "");
    let (_, _, _, program) = fonts::tests::fixture();
    let stream = doc
        .get_object_mut(program)
        .unwrap()
        .as_stream_mut()
        .unwrap();
    stream.content = fonts::ink_tests::with_components(
        stream.content.clone(),
        [('B', 0, 0, 16384), ('D', 250, 0, 16384)],
    );
    let saved = wrapped(&doc, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SED");
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, "AND SED"), (20., 172.)), "{runs:?}");
    assert!(near(at(&runs, "ONCE AND DONE"), (78.2, 172.)), "{runs:?}");
}

// When the text after the edit does not fit what is left of the edit's last
// line, it is cut at a space: the words that fit stay on that line, the rest
// start the next at the paragraph's left edge with no gap and no space in
// front of them, and the lines below move down by both lines. Each piece is
// drawn from the run's own glyph bytes, the space between two words kept and
// the one at the break written nowhere.
#[test]
fn text_after_the_edit_that_does_not_fit_its_last_line_is_cut_at_a_space() {
    let doc = split_line(52., "");
    // The second line is `AND SECOND AND`, 20 to 120.8; after the gap of one
    // character, `ONCE AND` reaches 185.6 of the measure's 192.8, and `DONE`
    // would reach 228.8.
    let saved = wrapped(&doc, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SECOND AND");
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, "AND SECOND AND"), (20., 172.)), "{runs:?}");
    assert!(near(at(&runs, "ONCE AND"), (128., 172.)), "{runs:?}");
    assert!(near(at(&runs, "DONE"), (20., 158.)), "{runs:?}");
    assert!(near(at(&runs, LAST), (20., 144.)), "{runs:?}");
    // Two lines would leave the next paragraph less than a blank line below
    // the last one, so it moves down the 4 pt that keep one.
    assert!(near(at(&runs, NEXT), (20., 116.)), "{runs:?}");
    let saved_shows = shows(&saved);
    for piece in ["ONCE AND", "DONE"] {
        assert!(
            saved_shows.contains(&Object::Array(vec![Object::string_literal(piece)])),
            "{piece}: {saved_shows:?}"
        );
    }
    // A run that does not cut cleanly -- two spaces in a row -- moves to the
    // next line whole, with no gap in front of it.
    // Its extra space widens the measure to 207.2; after `SECOND AND SECOND`
    // at 142.4 it does not fit.
    let whole = split_line_with(52., "", "ONCE  AND DONE");
    let saved = wrapped(
        &whole,
        "FIFTY NINE",
        "FIFTY NINE THEN FIRST AND SECOND AND SECOND",
    );
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, "ONCE  AND DONE"), (20., 158.)), "{runs:?}");
    // Two lines would leave 2 pt above the text below, less than half a
    // blank line; one leaves 16, more than a whole one. At 52 two lines left
    // 9, which is only a break that gave up half its blank line.
    let fixed = tagged(
        &untagged_next(&content(45., "")).replace(
            &format!("({WIDEST}) Tj EMC"),
            "(FIFTY NINE) Tj [-600 (ONCE AND DONE)] TJ EMC",
        ),
        &[&[0, 1, 2]],
    );
    let error = refusal(&fixed, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SECOND AND");
    assert!(
        error.contains("its lines would move onto what is below it"),
        "{error}"
    );
    // One line leaves a blank line, the break the page had.
    wrapped(&fixed, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SEC");
}

// Under a hanging indent the lines after the first start further right, so
// the text after a short first word can be wider than a whole continuation
// line. Cut at its spaces it fits; a word wider than a continuation line has
// nowhere to flow to, and the edit keeps the refusal it had rather than
// setting that word past the paragraph's measure.
#[test]
fn text_after_the_edit_wider_than_a_continuation_line_is_cut_or_refused() {
    let hanging = |first: &str, rest: &str| {
        tagged(
            &format!(
                "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({first}) Tj \
                 ({rest}) Tj EMC \
                 20 -14 Td /P <</MCID 1>> BDC ({LAST}) Tj EMC \
                 -20 -52 Td /P <</MCID 2>> BDC ({NEXT}) Tj EMC ET"
            ),
            &[&[0, 1], &[2]],
        )
    };
    // `FI` ends at 34.4, before the continuation's 40, and a word of 30
    // characters set right against it ends the line at 250.4, so the measure
    // is there: 216 pt of word against 210.4 of continuation line. Pushed
    // along instead it would reach 308 on a 300 pt page.
    let error = refusal(
        &hanging("FI", "NINEONCEANDDONETHENFIRSTABCDEF"),
        "FI",
        "FIFTY NINE",
    );
    assert!(error.contains("it reaches the edge of the page"), "{error}");
    // The same width in words is cut: what fits after `FIFTY NINE` stays on
    // the first line, the rest starts the continuation line at 40.
    for first in ["FI", "FIF", "FIFTY"] {
        let saved = wrapped(
            &hanging(first, " NINE ONCE AND DONE THEN FIRST"),
            first,
            "FIFTY NINE ",
        );
        let runs = placed_runs(&saved);
        let moved: Vec<&(String, f64, f64)> = runs
            .iter()
            .filter(|(text, ..)| !text.starts_with("FIFTY") && text != LAST && text != NEXT)
            .collect();
        // Two pieces, the words in order and none lost, and the second one
        // at the continuation line's start.
        let [(head, _, top), (tail, x, y)] = moved[..] else {
            panic!("{first}: {runs:?}");
        };
        assert_eq!(
            format!("{head} {tail}"),
            "NINE ONCE AND DONE THEN FIRST",
            "{first}: {runs:?}"
        );
        assert_eq!(*top, 200., "{first}: {runs:?}");
        assert!(near((*x, *y), (40., 186.)), "{first}: {runs:?}");
    }
}

// A run that starts a new line does not bring the space it opened with: the
// flow put nothing of it on the edit's line, and a line of the paragraph does
// not start indented by a space.
#[test]
fn text_after_the_edit_starts_its_new_line_without_its_leading_space() {
    // The leading space makes the edited line, and so the measure, reach 200.
    // The edit's second line is one word of 20 characters, ending at 164; a
    // gap, a space and `ONCE` would end at 207.2, so nothing of the run fits.
    let doc = split_line_with(52., "", " ONCE AND DONE");
    let saved = wrapped(
        &doc,
        "FIFTY NINE",
        "FIFTY NINE THEN FIRST SECONDANDSECONDANDSE",
    );
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, "ONCE AND DONE"), (20., 158.)), "{runs:?}");
    assert!(
        runs.iter().all(|(text, ..)| !text.starts_with(' ')),
        "{runs:?}"
    );
    assert!(
        shows(&saved).contains(&Object::Array(vec![Object::string_literal(
            "ONCE AND DONE"
        )])),
        "{:?}",
        shows(&saved)
    );
}

#[test]
fn two_leading_spaces_move_with_an_intentionally_indented_show() {
    let doc = split_line_with(52., "", "  ONCE AND DONE");
    let saved = wrapped(
        &doc,
        "FIFTY NINE",
        "FIFTY NINE THEN FIRST SECONDANDSECONDANDSE",
    );
    assert!(near(
        at(&placed_runs(&saved), "  ONCE AND DONE"),
        (20., 158.)
    ));
}

#[test]
fn wrapped_neighbour_keeps_the_first_letters_ink_on_the_page() {
    let body = content(52., "").replace("20 200 Td", "0 200 Td").replace(
        &format!("({WIDEST}) Tj"),
        "(FIFTY NINE) Tj [-600 (ONCE AND DONE)] TJ",
    );
    let mut doc = tagged(&body, &[&[0, 1, 2], &[3]]);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    doc.get_dictionary_mut(page).unwrap().set(
        "MediaBox",
        vec![Object::from(0), 0.into(), 280.into(), 240.into()],
    );
    let replacement = "FIFTY NINE THEN FIRST AND SECOND AND";
    let saved = wrapped(&doc, "FIFTY NINE", replacement);
    assert!(near(at(&placed_runs(&saved), "DONE"), (0., 158.)));

    let (_, _, _, program) = fonts::tests::fixture();
    let stream = doc
        .get_object_mut(program)
        .unwrap()
        .as_stream_mut()
        .unwrap();
    stream.content = fonts::ink_tests::with_components(
        stream.content.clone(),
        [('B', 0, 0, 16384), ('D', -100, 0, 16384)],
    );
    assert!(refusal(&doc, "FIFTY NINE", replacement).contains("cannot wrap"));
}

// A cut keeps the run's own kerning: the kern inside `ONCE` stays in the piece
// that holds it, and the pieces sit where their words did relative to each
// other.
#[test]
fn a_run_cut_at_a_space_keeps_the_kerns_inside_its_words() {
    // Half a point of kern between N and C makes `ONCE AND` 57.0 pt.
    let doc = split_line_with(52., "", "ON) 50 (CE AND DONE");
    let saved = wrapped(&doc, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SECOND AND");
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, "ONCE AND"), (128., 172.)), "{runs:?}");
    assert!(near(at(&runs, "DONE"), (20., 158.)), "{runs:?}");
    assert!(
        shows(&saved).contains(&Object::Array(vec![
            Object::string_literal("ON"),
            Object::Integer(50),
            Object::string_literal("CE AND"),
        ])),
        "{:?}",
        shows(&saved)
    );
}

// A run cut across lines that ended with a space keeps it as the gap to the
// run after it: `BY` follows `DONE` by that space, where measuring from the
// end of the run's advance would have set it against the word.
#[test]
fn the_run_after_a_cut_one_keeps_the_space_it_ended_with() {
    // `BY` widens the edited line, and so the measure, to 236. The edit's
    // second line, `SECOND AND SECOND`, ends at 142.4.
    let doc = split_line_with(52., "", "ONCE AND DONE )] TJ [(BY");
    let saved = wrapped(
        &doc,
        "FIFTY NINE",
        "FIFTY NINE THEN FIRST AND SECOND AND SECOND",
    );
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, "ONCE AND"), (149.6, 172.)), "{runs:?}");
    assert!(near(at(&runs, "DONE"), (20., 158.)), "{runs:?}");
    // `DONE` is 28.8 pt and the space 7.2.
    assert!(near(at(&runs, "BY"), (56., 158.)), "{runs:?}");
}

// A run built from separately positioned fragments is not cut: each member
// carries a position of its own, which one piece's `Tm` would not replace. It
// moves to the next line whole, every member with it.
#[test]
fn a_grouped_run_after_the_edit_moves_whole() {
    let doc = tagged(
        &format!(
            "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC \
             0 -14 Td /P <</MCID 1>> BDC (FIFTY NINE) Tj [-600 (ON)] TJ \
             93.6 0 Td (CE AND DONE) Tj EMC \
             -93.6 -14 Td /P <</MCID 2>> BDC ({LAST}) Tj EMC \
             0 -52 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET"
        ),
        &[&[0, 1, 2], &[3]],
    );
    assert!(
        scan(&doc, 0)
            .unwrap()
            .runs
            .iter()
            .any(|run| run.text == "ONCE AND DONE"),
        "{:?}",
        placed_runs(&doc)
    );
    let saved = wrapped(&doc, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SECOND AND");
    // Each member is written with a position of its own, so the saved page
    // reads them as two runs, 14.4 pt apart as in the source.
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, "ON"), (20., 158.)), "{runs:?}");
    assert!(near(at(&runs, "CE AND DONE"), (34.4, 158.)), "{runs:?}");
}

// Lines are not evenly pitched. Here the line above the edit is 13 pt away
// and the one below 14, so the two lines' em boxes already overlap by 2 pt in
// the source, more than the allowance the pitch below gives. The words that
// stay on the edit's line slide along it past that overlap, which is the
// source's own and no new collision.
#[test]
fn text_sliding_along_its_line_may_keep_the_overlap_the_line_above_had() {
    let doc = tagged(
        &format!(
            "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC \
             0 -13 Td /P <</MCID 1>> BDC (FIFTY NINE) Tj \
             [-600 (ONCE AND DONE THEN FIRST A)] TJ EMC \
             0 -14 Td /P <</MCID 2>> BDC ({LAST}) Tj EMC \
             0 -52 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET"
        ),
        &[&[0, 1, 2], &[3]],
    );
    // The line ends at 286.4 on a 300 pt page, so `ONE` cannot push it; laid
    // out at the measure, `ONCE AND DONE THEN` stays on the line 28.8 pt
    // further along and `FIRST A` starts the next.
    let saved = wrapped(&doc, "FIFTY NINE", "FIFTY NINE ONE");
    let runs = placed_runs(&saved);
    assert!(
        near(at(&runs, "ONCE AND DONE THEN"), (128., 187.)),
        "{runs:?}"
    );
    assert!(near(at(&runs, "FIRST A"), (20., 173.)), "{runs:?}");
}

// A run cut across two lines is outlined as one rectangle holding both
// pieces: from `DONE` at the start of the third line to the end of `ONCE AND`
// on the second, one and two lines below where the run was.
#[test]
fn placements_outline_both_pieces_of_a_cut_run() {
    let doc = split_line(52., "");
    let after = scan(&doc, 0).unwrap().runs[index_of(&doc, "ONCE AND DONE")].clone();
    let placed = placements(
        &doc,
        0,
        &[in_default_box(
            &doc,
            index_of(&doc, "FIFTY NINE"),
            "FIFTY NINE THEN FIRST AND SECOND AND",
        )],
    )
    .unwrap();
    let rect = placed[&after.operator];
    let source = after.display_rect;
    assert!((rect[0] - 20.).abs() < 0.001, "{rect:?}");
    assert!((rect[2] - 185.6).abs() < 0.001, "{rect:?}");
    assert!((rect[1] - source[1] - 14.).abs() < 0.001, "{rect:?}");
    assert!((rect[3] - source[3] - 28.).abs() < 0.001, "{rect:?}");
}

// A run kerned back into the edit by more than the push's tenth of a unit is
// not on the push's line -- the source already overlaps there -- but it is the
// paragraph's, and movable, so it flows like any other.
#[test]
fn text_kerned_into_the_edit_flows_although_the_push_leaves_it() {
    let doc = tagged(
        &format!(
            "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC (FIFTY) Tj \
             [50 ( NINE ONCE AND DONE THEN FIRST)] TJ EMC \
             20 -14 Td /P <</MCID 1>> BDC ({LAST}) Tj EMC \
             -20 -52 Td /P <</MCID 2>> BDC ({NEXT}) Tj EMC ET"
        ),
        &[&[0, 1], &[2]],
    );
    let saved = wrapped(&doc, "FIFTY", "FIFTY NINE ");
    let runs = placed_runs(&saved);
    // It keeps its gap to the edit, a space less the kern: 72 + 6.6 from the
    // origin at 20. `FIRST` does not fit the measure and starts the
    // continuation line.
    assert!(
        near(at(&runs, "NINE ONCE AND DONE THEN"), (98.6, 200.)),
        "{runs:?}"
    );
    assert!(near(at(&runs, "FIRST"), (40., 186.)), "{runs:?}");
}

// Text after the edit that the writer cannot move -- here inside an
// ActualText span, whose grammar the writer owns -- keeps the refusal the
// edit had. The span starts inside the box, so the push along the line never
// looked at it and only the flow's own check stands in the way.
#[test]
fn text_after_the_edit_that_cannot_be_moved_keeps_the_refusal() {
    let doc = tagged(
        &format!(
            "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC (FIF) Tj \
             /Span <</ActualText ( NINE ONCE AND DONE THEN FIRST)>> BDC \
             ( NINE ONCE AND DONE THEN FIRST) Tj EMC EMC \
             20 -14 Td /P <</MCID 1>> BDC ({LAST}) Tj EMC \
             -20 -52 Td /P <</MCID 2>> BDC ({NEXT}) Tj EMC ET"
        ),
        &[&[0, 1], &[2]],
    );
    let error = refusal(&doc, "FIF", "FIFTY NINE ");
    assert!(!error.contains("paragraph"), "{error}");
}

// Text of another block sharing the edited line -- a second column set close
// to the first -- is not this paragraph's to move onto a new line, so the edit
// keeps the refusal it had.
#[test]
fn another_blocks_text_after_the_edit_on_its_line_keeps_the_page_edge_refusal() {
    let doc = tagged(
        &content(52., "").replace(
            &format!("({WIDEST}) Tj EMC"),
            "(FIFTY NINE) Tj ( ONCE) Tj EMC /P <</MCID 4>> BDC ( AND DONE) Tj EMC",
        ),
        &[&[0, 1, 2], &[3], &[4]],
    );
    let error = refusal(&doc, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SEC");
    assert!(error.contains("it reaches the edge of the page"), "{error}");
}

// A batch that wraps a line and also edits the text the wrap moves along it
// is refused, in either order: the second edit is written where its source
// was, which is where the wrapped edit now is.
#[test]
fn a_wrap_that_moves_the_text_after_it_refuses_an_edit_of_that_text() {
    let doc = split_line(52., "");
    let wrap = in_default_box(
        &doc,
        index_of(&doc, "FIFTY NINE"),
        "FIFTY NINE THEN FIRST AND SEC",
    );
    let other = in_default_box(&doc, index_of(&doc, "ONCE AND DONE"), "ONCE AND");
    for batch in [[wrap.clone(), other.clone()], [other, wrap]] {
        let error = write(&mut doc.clone(), &batch).unwrap_err();
        assert!(error.contains("another pending edit"), "{error}");
    }
}

// The last line of a paragraph wraps into the space below it and moves
// nothing, because nothing of its paragraph is below it.
#[test]
fn the_last_line_wraps_into_the_space_below_and_moves_nothing() {
    let doc = paragraph(52.);
    let saved = wrapped(&doc, LAST, LONGER);
    let texts: Vec<String> = scan(&saved, 0)
        .unwrap()
        .runs
        .iter()
        .map(|run| run.text.trim_end().to_owned())
        .filter(|text| !text.is_empty())
        .collect();
    assert_eq!(
        texts,
        [
            FIRST,
            WIDEST,
            "FIFTY NINE ONCE AND DONE",
            "THEN FIRST AND SECOND",
            NEXT
        ]
    );
    let next = run(&saved, NEXT);
    assert_eq!((next.matrix[4], next.matrix[5]), (20., 120.));
}

// The continuation starts where the paragraph's lines do, not where the run
// does: under a first-line indent, the first line's run starts further right.
#[test]
fn a_continuation_starts_at_the_paragraphs_left_edge_under_a_first_line_indent() {
    let doc = tagged(
        &content(52., "")
            .replace("20 200 Td", "40 200 Td")
            .replace("0 -14 Td /P <</MCID 1>>", "-20 -14 Td /P <</MCID 1>>"),
        &[&[0, 1, 2], &[3]],
    );
    // FIRST starts at 40 and is the paragraph's furthest-reaching line, so
    // the measure is its own end at 198.4: 158.4 pt of room, 22 characters.
    let saved = wrapped(&doc, FIRST, LONGER);
    let runs = scan(&saved, 0).unwrap().runs;
    let second = &runs[1];
    assert!(
        (second.matrix[4] - 20.).abs() < 0.0001 && (second.matrix[5] - 186.).abs() < 0.0001,
        "{:?}",
        second.matrix
    );
    // The first line broke at the measure, not at the page: DONE would take
    // the line to 23 characters.
    assert_eq!(runs[0].text.trim_end(), "FIFTY NINE ONCE AND");
}

// A rule drawn under a line that would move stays where it is while the text
// leaves it; a background holding the whole paragraph still holds it.
#[test]
fn a_drawing_partly_over_the_moved_lines_refuses_and_one_holding_them_does_not() {
    let rule = tagged(
        &format!("0 0 0 rg 20 155 30 1 re f {}", content(52., "")),
        &[&[0, 1, 2], &[3]],
    );
    let error = refusal(&rule, WIDEST, LONGER);
    assert!(error.contains("a drawing or an annotation"), "{error}");
    let background = tagged(
        &format!("0.9 g 0 0 300 240 re f 0 g {}", content(52., "")),
        &[&[0, 1, 2], &[3]],
    );
    wrapped(&background, WIDEST, LONGER);
}

#[test]
fn a_wrap_respects_the_tip_of_a_miter_and_the_bevel_at_its_limit() {
    // LAST moves from y=172 to 158. Only the acute miter reaches it:
    // its tip is at 136 + 3*hypot(38,5)/5, about 159.
    for (pen, blocked) in [
        ("", true), // PDF defaults: miter join and limit 10
        ("2 j", false),
        ("0 j 7 M", false),
        ("0 j 8 M", true),
        ("2 j q 0 j Q", false),
        ("10 M q 7 M Q", true),
    ] {
        let doc = tagged(
            &format!(
                "q 6 w {pen} 30 98 m 35 136 l 40 98 l S Q {}",
                content(52., "")
            ),
            &[&[0, 1, 2], &[3]],
        );
        if blocked {
            assert!(
                refusal(&doc, WIDEST, LONGER).contains("a drawing or an annotation"),
                "{pen}"
            );
        } else {
            let saved = wrapped(&doc, WIDEST, LONGER);
            assert_eq!(run(&saved, LAST).matrix[5], 158., "{pen}");
        }
    }
}

#[test]
fn a_diagonal_projecting_cap_can_stop_a_wrap() {
    // LAST's moved box starts at y=155. The diagonal line finishes at
    // y=149. Its round cap reaches 154 and its projecting cap reaches 156.07.
    for (pen, blocked) in [("0 J", false), ("1 J", false), ("2 J q 0 J Q", true)] {
        let doc = tagged(
            &format!("q 10 w {pen} 25 139 m 35 149 l S Q {}", content(52., "")),
            &[&[0, 1, 2], &[3]],
        );
        if blocked {
            assert!(refusal(&doc, WIDEST, LONGER).contains("a drawing or an annotation"));
        } else {
            assert_eq!(run(&wrapped(&doc, WIDEST, LONGER), LAST).matrix[5], 158.);
        }
    }
}

#[test]
fn a_wrap_ignores_an_unused_moveto_but_respects_a_segment_there() {
    for (end, blocked) in [
        ("", false),
        ("40 156 m", false),
        ("40 156 m 45 156 l", true),
    ] {
        let path = format!("4 w 125 30 m 130 30 l {end} S");
        let doc = tagged(&format!("{path} {}", content(52., "")), &[&[0, 1, 2], &[3]]);
        if blocked {
            assert!(refusal(&doc, WIDEST, LONGER).contains("a drawing or an annotation"));
        } else {
            let saved = wrapped(&doc, WIDEST, LONGER);
            assert_eq!(run(&saved, LAST).matrix[5], 158.);
            let page = crate::pagetree::ordered_pages(&saved)[0];
            assert!(saved.get_page_content(page).starts_with(path.as_bytes()));
        }
    }
}

// Word draws an underline as a filled rectangle of its own, apart from the
// text. Under a line the wrap moves, it goes with the line, drawn under a
// translation as far as the line goes; under two runs of one line it goes with
// both. A box as deep as a highlight in the same place still refuses, and so
// does a rule under the line and past its end.
#[test]
fn an_underline_moves_with_its_line() {
    // `TEN` is 20 to 41.6 at 172; the wrap moves it to 158.
    let underlined = |rule: &str, line: &str| {
        tagged(
            &format!(
                "0 g {rule} {}",
                content(52., "").replace(&format!("({LAST}) Tj"), line)
            ),
            &[&[0, 1, 2], &[3]],
        )
    };
    let drawings = |doc: &Document| inspect(doc, 0).unwrap().graphics;
    let doc = underlined("20 170 21.6 0.8 re f", &format!("({LAST}) Tj"));
    let before = drawings(&doc);
    let saved = wrapped(&doc, WIDEST, LONGER);
    let runs = placed_runs(&saved);
    assert!(near(at(&runs, LAST), (20., 158.)), "{runs:?}");
    let after = drawings(&saved);
    assert_eq!(after.len(), 1);
    // Down the displayed page, which runs the other way.
    assert!(
        (after[0][1] - before[0][1] - 14.).abs() < 0.01,
        "{before:?} {after:?}"
    );
    assert!(
        (after[0][0] - before[0][0]).abs() < 0.01,
        "{before:?} {after:?}"
    );
    // Under two runs of the line, 20 to 91.6.
    let two = underlined(
        "20 170 71.6 0.8 re f",
        &format!("({LAST}) Tj 50 0 Td (ONE) Tj -50 0 Td"),
    );
    let saved = wrapped(&two, WIDEST, LONGER);
    assert!((drawings(&saved)[0][1] - drawings(&two)[0][1] - 14.).abs() < 0.01);
    // The line's page need not be tagged.
    let untagged = super::layout_tests::synthetic(&format!(
        "0 g 20 170 21.6 0.8 re f {}",
        content(52., "")
            .replace(" /P <</MCID 0>> BDC", "")
            .replace(" /P <</MCID 1>> BDC", "")
            .replace(" /P <</MCID 2>> BDC", "")
            .replace(" /P <</MCID 3>> BDC", "")
            .replace(" EMC", "")
    ));
    let saved = wrapped(&untagged, WIDEST, LONGER);
    assert!((drawings(&saved)[0][1] - drawings(&untagged)[0][1] - 14.).abs() < 0.01);
    // As deep as a highlight, or past the line's end.
    for rule in [
        "20 171 21.6 6 re f",
        "20 170 60 0.8 re f",
        "q 19 169 25 3 re W n 20 170 21.6 0.8 re f Q",
        "q 6 w 20 170 m 41.6 170 l S Q",
    ] {
        let error = refusal(&underlined(rule, &format!("({LAST}) Tj")), WIDEST, LONGER);
        assert!(
            error.contains("a drawing or an annotation"),
            "{rule}: {error}"
        );
    }
    // Under text the wrap cuts, `ONCE AND` to the end of the edit's line and
    // `DONE` to the next (99.2 to 192.8 at 186): the pieces go different
    // distances, and no one distance is the underline's.
    // Within the run, the horizontal push already refuses. Just below it,
    // the push reaches the page edge and the wrap checks the split underline.
    for (y, reason) in [
        (184, "a picture or a drawing"),
        (182, "a drawing or an annotation"),
    ] {
        let cut = tagged(
            &format!(
                "0 g 99.2 {y} 93.6 0.8 re f {}",
                content(52., "").replace(
                    &format!("({WIDEST}) Tj EMC"),
                    "(FIFTY NINE) Tj [-600 (ONCE AND DONE)] TJ EMC",
                )
            ),
            &[&[0, 1, 2], &[3]],
        );
        let error = refusal(&cut, "FIFTY NINE", "FIFTY NINE THEN FIRST AND SECOND AND");
        assert!(error.contains(reason), "y={y}: {error}");
    }
    // Only a painted path is moved: an image stretched to the same rule is
    // not one the writer can move, and still refuses.
    let mut image = underlined("q 21.6 0 0 0.8 20 170 cm /Im Do Q", &format!("({LAST}) Tj"));
    let page = crate::pagetree::ordered_pages(&image)[0];
    let pixel = image.add_object(Stream::new(
        dictionary! {
            "Subtype" => "Image", "Width" => 1, "Height" => 1,
            "BitsPerComponent" => 8, "ColorSpace" => "DeviceGray",
        },
        vec![0],
    ));
    let mut resources = super::resources(&image, page).unwrap().clone();
    resources.set("XObject", dictionary! { "Im" => pixel });
    image
        .get_dictionary_mut(page)
        .unwrap()
        .set("Resources", resources);
    let error = refusal(&image, WIDEST, LONGER);
    assert!(error.contains("a drawing or an annotation"), "{error}");
}

// A highlight over the line that would move stays where it is too.
#[test]
fn an_annotation_over_the_moved_lines_refuses() {
    let mut doc = paragraph(52.);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let note = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Highlight",
        "Rect" => vec![18.into(), 168.into(), 50.into(), 184.into()],
    });
    doc.get_dictionary_mut(page)
        .unwrap()
        .set("Annots", vec![Object::Reference(note)]);
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(error.contains("a drawing or an annotation"), "{error}");
    // A popup is where a note opens, not a mark on the page.
    doc.get_dictionary_mut(note)
        .unwrap()
        .set("Subtype", "Popup");
    wrapped(&doc, WIDEST, LONGER);
}

// A link over a line the wrap moves goes with it: its rectangle moves as far
// as the line, so it stays over the same words. Only a link that is a
// rectangle and nothing else, over one line: a highlight in the same place,
// or a link with an appearance of its own, with quadrilaterals, written into
// the page's list rather than referred to, or reaching further past the line
// than a producer's box does, stays where it is and refuses the wrap.
#[test]
fn a_link_over_a_line_the_wrap_moves_moves_with_it() {
    let doc = paragraph(52.);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let height = f64::from(crate::pagetree::displayed_page(&doc, page).height);
    // LAST's hit rectangle in user space, widened by `grow` on every side.
    let last = run(&doc, LAST).display_rect.map(f64::from);
    let around = |grow: f64| {
        [
            last[0] - grow,
            height - last[3] - grow,
            last[2] + grow,
            height - last[1] + grow,
        ]
    };
    let with = |link: Dictionary, direct: bool| {
        let mut doc = doc.clone();
        let entry = if direct {
            Object::Dictionary(link)
        } else {
            Object::Reference(doc.add_object(link))
        };
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Annots", vec![entry]);
        doc
    };
    let link = |grow: f64| {
        dictionary! {
            "Type" => "Annot", "Subtype" => "Link",
            "Rect" => around(grow).map(|v| Object::from(v as f32)).to_vec(),
        }
    };
    let saved = wrapped(&with(link(1.5), false), WIDEST, LONGER);
    let annots = saved
        .get_dictionary(page)
        .unwrap()
        .get(b"Annots")
        .unwrap()
        .as_array()
        .unwrap();
    let rect: Vec<f64> = saved
        .get_dictionary(annots[0].as_reference().unwrap())
        .unwrap()
        .get(b"Rect")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|v| number(v).unwrap())
        .collect();
    // LAST moves from 172 to 158, and the link with it.
    let expected = around(1.5);
    for i in 0..4 {
        let shift = if i % 2 == 1 { -14. } else { 0. };
        assert!(
            (rect[i] - expected[i] - shift).abs() < 0.001,
            "{rect:?} against {expected:?}"
        );
    }
    let mut drawn = link(1.5);
    drawn.set("AP", dictionary! { "N" => Object::Null });
    let mut quads = link(1.5);
    quads.set("QuadPoints", vec![Object::Integer(0); 8]);
    let mut highlight = link(1.5);
    highlight.set("Subtype", "Highlight");
    for (name, doc) in [
        ("not a link", with(highlight, false)),
        ("appearance", with(drawn, false)),
        ("quadrilaterals", with(quads, false)),
        ("direct", with(link(1.5), true)),
        ("reaching past", with(link(2.5), false)),
    ] {
        let error = refusal(&doc, WIDEST, LONGER);
        assert!(
            error.contains("a drawing or an annotation"),
            "{name}: {error}"
        );
    }
}

// The same on a turned page, where the displayed page and the page's own space
// differ: the link must end up around the line where the line now is, in the
// page's own space, whatever the turn.
#[test]
fn a_link_moves_with_its_line_on_a_turned_page() {
    for turns in [1, 2, 3] {
        let mut doc = paragraph(52.);
        let page = crate::pagetree::ordered_pages(&doc)[0];
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Rotate", i64::from(turns) * 90);
        let geometry = crate::pagetree::displayed_page(&doc, page);
        // LAST's hit rectangle in the page's own space, one point wider.
        let around = |doc: &Document| {
            let r = run(doc, LAST).display_rect;
            let [l, b, r, t] =
                crate::text::from_device(geometry.turns, geometry.width, geometry.height, r);
            [l - 1., b - 1., r + 1., t + 1.]
        };
        let link = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Link",
            "Rect" => around(&doc).map(|v| Object::from(v as f32)).to_vec(),
        });
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Annots", vec![Object::Reference(link)]);
        let saved = wrapped(&doc, WIDEST, LONGER);
        let rect: Vec<f64> = saved
            .get_dictionary(link)
            .unwrap()
            .get(b"Rect")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|v| number(v).unwrap())
            .collect();
        let expected = around(&saved);
        assert_ne!(expected, around(&doc), "{turns}: LAST did not move");
        for i in 0..4 {
            assert!(
                (rect[i] - expected[i]).abs() < 0.01,
                "{turns}: {rect:?} against {expected:?}"
            );
        }
    }
}

// Lines set closer than their boxes are tall overlap their neighbours by a
// sliver, and a wrap's lines meet theirs the same way: the first line is the
// edited line made longer, reaching under the line above past the edited run's
// own box, and the next line sits one pitch below the edited line. Up to an
// eighth of a line (`GRAZE`) that is two lines set close, not text on text.
#[test]
fn a_wrap_on_lines_closer_than_their_boxes_are_tall_wraps() {
    // The widest line as two runs with the edit to the first, so that the
    // rest of the line flows after it, at a pitch that overlaps each line's
    // box with the next by `share` of its height.
    let height = {
        let r = run(&paragraph(52.), FIRST).display_rect;
        f64::from(r[3] - r[1])
    };
    let close = |share: f64| {
        let pitch = height * (1. - share);
        tagged(
            &format!(
                "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC \
                 0 -{pitch} Td /P <</MCID 1>> BDC (FIFTY NINE) Tj [-600 (ONCE AND DONE)] TJ EMC \
                 0 -{pitch} Td /P <</MCID 2>> BDC ({LAST}) Tj EMC \
                 0 -40 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET"
            ),
            &[&[0, 1, 2], &[3]],
        )
    };
    let edit = |doc: &Document| {
        let mut copy = doc.clone();
        write(
            &mut copy,
            &[in_default_box(
                doc,
                index_of(doc, "FIFTY NINE"),
                "FIFTY NINE THEN FIRST AND SECOND",
            )],
        )
        .map(|()| placed_runs(&copy))
    };
    let runs = edit(&close(0.1)).unwrap();
    let pitch = height * 0.9;
    assert!(near(at(&runs, LAST), (20., 200. - 3. * pitch)), "{runs:?}");
    // Past an eighth of a line it is text over text. What is measured is the
    // new line's ink against the other line's box, and these lines are
    // capitals, whose ink is well inside their 15 pt box: a box overlap of
    // 30% still grazes, and 35% does not.
    for turns in [0, 90, 180, 270] {
        let turned = |share| {
            let mut doc = close(share);
            let page = crate::pagetree::ordered_pages(&doc)[0];
            doc.get_dictionary_mut(page).unwrap().set("Rotate", turns);
            doc
        };
        edit(&turned(0.3)).unwrap();
        let error = edit(&turned(0.35)).unwrap_err();
        assert!(error.contains("onto what is below it"), "{turns}: {error}");
    }
    // Text that stays below the paragraph, where the wrap's next line reaches
    // it, is still in the way: SIDE is in a block with a line at the top of
    // the page, so the wrap cannot move it down, and the lines moving towards
    // it land on it (`wrap_room`).
    let doc = tagged(
        &format!(
            "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC \
             0 -14 Td /P <</MCID 1>> BDC ({WIDEST}) Tj EMC \
             0 -14 Td /P <</MCID 2>> BDC ({LAST}) Tj EMC \
             0 -40 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET \
             BT /F1 12 Tf 100 230 Td /P <</MCID 4>> BDC (SIDE) Tj EMC ET \
             BT /F1 12 Tf 100 162 Td /P <</MCID 5>> BDC (SIDE) Tj EMC ET"
        ),
        &[&[0, 1, 2], &[3], &[4, 5]],
    );
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(error.contains("onto what is below it"), "{error}");
}

// Two edits in one batch that a wrap puts in each other's way are refused
// whichever order the batch lists them in; an edit above the wrap is not in
// its way.
#[test]
fn a_wrap_that_moves_another_pending_edit_is_refused_in_either_order() {
    let doc = paragraph(52.);
    let wrap = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
    let other = in_default_box(&doc, index_of(&doc, LAST), "NINE");
    for batch in [[wrap.clone(), other.clone()], [other.clone(), wrap.clone()]] {
        let mut copy = doc.clone();
        let error = write(&mut copy, &batch).unwrap_err();
        assert!(error.contains("another pending edit"), "{error}");
    }
    // Above the wrap is not in its way.
    let above = in_default_box(&doc, index_of(&doc, FIRST), "FIRST");
    write(&mut doc.clone(), &[wrap, above]).unwrap();
}

// A paragraph of one line has no measure, so its first line keeps the room it
// had and its continuation starts under it.
#[test]
fn a_single_line_paragraph_wraps_at_the_room_it_had_at_the_default_pitch() {
    let doc = tagged(
        "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC (FIRST) Tj EMC \
         0 -80 Td /P <</MCID 1>> BDC (SECOND) Tj EMC ET",
        &[&[0], &[1]],
    );
    let text = format!("{LONGER} {LONGER}");
    let saved = wrapped(&doc, "FIRST", &text);
    let runs = scan(&saved, 0).unwrap().runs;
    // 280 pt of room: 38 characters, broken at the last space inside it.
    assert_eq!(
        runs[0].text.trim_end(),
        "FIFTY NINE ONCE AND DONE THEN FIRST"
    );
    assert!(
        (runs[1].matrix[5] - 185.).abs() < 0.0001,
        "{:?}",
        runs[1].matrix
    );
}

// Text of the paragraph the editor may not move -- here a run that draws back
// over itself and is kept read-only -- on a line the wrap would move: the wrap
// is refused rather than leaving that text behind on its own.
#[test]
fn read_only_text_of_the_paragraph_below_the_edit_refuses_the_wrap() {
    let doc = tagged(
        &content(52., "").replace(&format!("({LAST}) Tj"), "[(TEN) 3000 (T)] TJ"),
        &[&[0, 1, 2], &[3]],
    );
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(
        error.contains("part of it below cannot be moved"),
        "{error}"
    );
}

// Each line in its own text object, so that another block's run can sit on the
// paragraph's last line and come before or after the paragraph in the stream.
// The pitch is 16 pt, a little over the 15 pt em box, so that no line's hit
// rectangle reaches the next.
fn beside(neighbour_first: bool) -> Document {
    let neighbour = "BT /F1 12 Tf 2 168 Td /P <</MCID 4>> BDC (A) Tj EMC ET ";
    let lines = format!(
        "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC ET \
         BT /F1 12 Tf 20 184 Td /P <</MCID 1>> BDC ({WIDEST}) Tj EMC ET "
    );
    let last = format!(
        "BT /F1 12 Tf 20 168 Td /P <</MCID 2>> BDC ({LAST}) Tj EMC ET \
         BT /F1 12 Tf 20 120 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET"
    );
    let body = if neighbour_first {
        format!("{neighbour}{lines}{last}")
    } else {
        format!("{lines}{neighbour}{last}")
    };
    // The first line is a block of its own: a paragraph of three lines beside
    // the neighbour is a column (`column_runs`), whose lines no run of another
    // block pushes along, and this is about a push that happens.
    tagged(&body, &[&[1, 2], &[3], &[4], &[0]])
}

// A run of another block, set just left of the paragraph's last line, grows and
// pushes that line along it while the paragraph wraps and moves it down. The
// two are written from separate copies of the line's bytes, so the batch is
// refused, whichever of the two the stream reaches first.
#[test]
fn a_line_pushed_by_one_edit_and_moved_down_by_a_wrap_is_refused() {
    for neighbour_first in [true, false] {
        let doc = beside(neighbour_first);
        let push = in_default_box(&doc, index_of(&doc, "A"), "ABCDE");
        let wrap = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
        // Each alone is accepted: the push moves TEN along, the wrap moves it
        // down.
        for alone in [&push, &wrap] {
            write(&mut doc.clone(), std::slice::from_ref(alone))
                .unwrap_or_else(|error| panic!("{neighbour_first} {}: {error}", alone.replacement));
        }
        let error = write(&mut doc.clone(), &[push, wrap]).unwrap_err();
        assert!(
            error.contains("another pending edit"),
            "{neighbour_first}: {error}"
        );
    }
}

// On a page turned a quarter, the paragraph's "down" is along the displayed
// page's x axis. The page-space result is the same as unturned, and so is the
// refusal when there is no room, which is the cross axis being read correctly.
#[test]
fn a_wrap_on_a_quarter_turned_page_moves_the_same_lines_the_same_way() {
    for turns in [90, 180, 270] {
        let turned = |gap: f64| {
            let mut doc = fixed_below(gap);
            let page = crate::pagetree::ordered_pages(&doc)[0];
            doc.get_dictionary_mut(page).unwrap().set("Rotate", turns);
            doc
        };
        let saved = wrapped(&turned(52.), WIDEST, LONGER);
        let last = run(&saved, LAST);
        assert!(
            (last.matrix[4] - 20.).abs() < 0.0001 && (last.matrix[5] - 158.).abs() < 0.0001,
            "Rotate {turns}: {:?}",
            last.matrix
        );
        let error = refusal(&turned(14.), WIDEST, LONGER);
        assert!(
            error.contains("what is below it"),
            "Rotate {turns}: {error}"
        );
    }
}

// The editor outlines runs where the pending batch leaves them: the wrapped
// run's box is both of its lines, and the line it moved is one pitch lower on
// the displayed page, which runs downwards.
#[test]
fn placements_outline_the_wrapped_box_and_the_line_it_moved() {
    let doc = paragraph(52.);
    let source = scan(&doc, 0).unwrap();
    let edited = &source.runs[index_of(&doc, WIDEST)];
    let last = &source.runs[index_of(&doc, LAST)];
    let placed = placements(
        &doc,
        0,
        &[in_default_box(&doc, index_of(&doc, WIDEST), LONGER)],
    )
    .unwrap();
    let moved = placed[&last.operator];
    assert!(
        (moved[1] - last.display_rect[1] - 14.).abs() < 0.001,
        "{moved:?}"
    );
    assert!(
        (moved[3] - last.display_rect[3] - 14.).abs() < 0.001,
        "{moved:?}"
    );
    assert_eq!(
        (moved[0], moved[2]),
        (last.display_rect[0], last.display_rect[2])
    );
    let boxed = placed[&edited.operator];
    // Two lines deep: from the top of the edited line to one pitch further
    // down than its bottom.
    assert!(
        (boxed[1] - edited.display_rect[1]).abs() < 0.001,
        "{boxed:?}"
    );
    assert!(
        (boxed[3] - edited.display_rect[3] - 14.).abs() < 0.001,
        "{boxed:?}"
    );
    // Nothing else moved.
    assert_eq!(placed.len(), 2, "{placed:?}");
}

// The run after the edit is outlined where it flowed to: one line down, and
// from 20 + 50.4 + 7.2 along the displayed page, which runs downwards, so the
// line below it moved down one pitch too.
#[test]
fn placements_outline_the_text_that_flowed_after_the_edit() {
    let doc = split_line(52., "");
    let source = scan(&doc, 0).unwrap();
    let after = &source.runs[index_of(&doc, "ONCE AND DONE")];
    let last = &source.runs[index_of(&doc, LAST)];
    let placed = placements(
        &doc,
        0,
        &[in_default_box(
            &doc,
            index_of(&doc, "FIFTY NINE"),
            "FIFTY NINE THEN FIRST AND SEC",
        )],
    )
    .unwrap();
    let flowed = placed[&after.operator];
    assert!((flowed[0] - 77.6).abs() < 0.001, "{flowed:?}");
    assert!(
        (flowed[1] - after.display_rect[1] - 14.).abs() < 0.001,
        "{flowed:?}"
    );
    assert!(
        (flowed[2] - flowed[0] - (after.display_rect[2] - after.display_rect[0])).abs() < 0.001,
        "{flowed:?}"
    );
    let moved = placed[&last.operator];
    assert!(
        (moved[1] - last.display_rect[1] - 14.).abs() < 0.001,
        "{moved:?}"
    );
    assert_eq!(placed.len(), 3, "{placed:?}");
}

// A link set in the paragraph's last line is the paragraph's text as far as a
// wrap is concerned, though the structure tree gives it an element of its own:
// the paragraph's walk takes it in as one of its leaves. Its words are
// read-only, and they move down with the line they are: drawn from the bytes
// they had, one pitch lower. Were the link text of no block, the wrap would
// move nothing, leave the link where it is, and set the new line on top of it;
// until 2026-10-06 the wrap was refused instead, because read-only text could
// not move. The link's rectangle is put elsewhere on purpose, so that it is
// the text and not the annotation that is asked about, and it stays there.
#[test]
fn a_link_in_a_line_below_the_edit_is_part_of_the_paragraph_and_moves_with_it() {
    let mut doc = paragraph(52.);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let catalog = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    let root = doc
        .get_dictionary(catalog)
        .unwrap()
        .get(b"StructTreeRoot")
        .unwrap()
        .as_reference()
        .unwrap();
    let parents = doc
        .get_dictionary(root)
        .unwrap()
        .get(b"ParentTree")
        .unwrap()
        .as_reference()
        .unwrap();
    let slots = doc
        .get_dictionary(parents)
        .unwrap()
        .get(b"Nums")
        .unwrap()
        .as_array()
        .unwrap()[1]
        .as_array()
        .unwrap()
        .clone();
    let (first, second) = (
        slots[0].as_reference().unwrap(),
        slots[3].as_reference().unwrap(),
    );
    let annotation = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Link", "P" => page, "StructParent" => 1,
        "Rect" => vec![200.into(), 20.into(), 240.into(), 40.into()],
    });
    let link = doc.add_object(dictionary! {
        "Type" => "StructElem", "S" => "Link", "P" => first, "Pg" => page,
        "K" => vec![
            Object::Integer(2),
            dictionary! { "Type" => "OBJR", "Obj" => annotation, "Pg" => page }.into(),
        ],
    });
    doc.get_dictionary_mut(first).unwrap().set(
        "K",
        vec![
            Object::Integer(0),
            Object::Integer(1),
            Object::Reference(link),
        ],
    );
    doc.get_dictionary_mut(parents).unwrap().set(
        "Nums",
        vec![
            0.into(),
            Object::Array(vec![first.into(), first.into(), link.into(), second.into()]),
            1.into(),
            link.into(),
        ],
    );
    doc.get_dictionary_mut(page)
        .unwrap()
        .set("Annots", vec![Object::Reference(annotation)]);
    assert!(
        scan(&doc, 0)
            .unwrap()
            .runs
            .iter()
            .all(|run| run.text != LAST),
        "the link's text is offered for editing"
    );
    let kept = |doc: &Document| -> Vec<(String, f64, f64)> {
        inspect(doc, 0)
            .unwrap()
            .preserved
            .iter()
            .filter(|run| !run.text.trim().is_empty())
            .map(|run| (run.text.clone(), run.matrix[4], run.matrix[5]))
            .collect()
    };
    assert_eq!(kept(&doc), [(LAST.to_string(), 20., 172.)]);
    let saved = wrapped(&doc, WIDEST, LONGER);
    let moved = kept(&saved);
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert!(near((moved[0].1, moved[0].2), (20., 158.)), "{moved:?}");
    assert!(shows(&saved).contains(&Object::string_literal(LAST)));
    // The next paragraph, placed from the line the link's show leaves, is
    // where it was, and so is the link's rectangle.
    assert_eq!(at(&placed_runs(&saved), NEXT), (20., 120.));
    assert_eq!(
        saved
            .get_dictionary(annotation)
            .unwrap()
            .get(b"Rect")
            .unwrap(),
        doc.get_dictionary(annotation)
            .unwrap()
            .get(b"Rect")
            .unwrap()
    );
}

// Lines more than three ems apart are not a paragraph's pitch -- a block that
// resumes past a figure, say -- and the wrap is not offered.
#[test]
fn a_line_three_ems_below_is_not_a_pitch_to_wrap_at() {
    let doc = tagged(
        &content(52., "").replacen("0 -14 Td /P <</MCID 2>>", "0 -40 Td /P <</MCID 2>>", 1),
        &[&[0, 1, 2], &[3]],
    );
    // The edit of the line above the gap keeps its page-edge refusal.
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(error.contains("it reaches the edge of the page"), "{error}");
    // 36 pt is three ems exactly, and is a pitch; TEN moves 36 pt down.
    let doc = tagged(
        &content(80., "").replacen("0 -14 Td /P <</MCID 2>>", "0 -36 Td /P <</MCID 2>>", 1),
        &[&[0, 1, 2], &[3]],
    );
    let saved = wrapped(&doc, WIDEST, LONGER);
    let last = run(&saved, LAST);
    assert!((last.matrix[5] - 114.).abs() < 0.0001, "{:?}", last.matrix);
}

// A moved line that opens with a displacement keeps it: the matrix it is
// placed at already stands past that number, so writing it again would move
// the line twice.
#[test]
fn a_moved_line_that_opens_with_a_displacement_is_moved_once() {
    let doc = tagged(
        &content(52., "").replace(&format!("({LAST}) Tj"), "[-500 (TEN)] TJ"),
        &[&[0, 1, 2], &[3]],
    );
    // -500 thousandths of 12 pt is 6 pt to the right.
    assert_eq!(run(&doc, LAST).matrix[4], 26.);
    let last = run(&wrapped(&doc, WIDEST, LONGER), LAST);
    assert!(
        (last.matrix[4] - 26.).abs() < 0.0001 && (last.matrix[5] - 158.).abs() < 0.0001,
        "{:?}",
        last.matrix
    );
}

// A show of another block that continues a moved line from the text cursor,
// far enough along to be outside the paragraph, stays exactly where it was:
// each moved show puts the cursor back where its source left it.
#[test]
fn a_show_continuing_a_moved_line_from_the_cursor_stays_where_it_was() {
    let doc = tagged(
        &content(52., "").replace(
            &format!("({LAST}) Tj EMC"),
            &format!("({LAST}) Tj EMC /P <</MCID 4>> BDC [-20000 (A)] TJ EMC"),
        ),
        &[&[0, 1, 2], &[3], &[4]],
    );
    // TEN is 21.6 pt and the displacement 240 pt: A starts at 281.6.
    let before = run(&doc, "A");
    assert!(
        (before.matrix[4] - 281.6).abs() < 0.0001,
        "{:?}",
        before.matrix
    );
    let after = run(&wrapped(&doc, WIDEST, LONGER), "A");
    assert_eq!(after.matrix, before.matrix);
}

// At the foot of the page there is nowhere to move a line to, and nowhere to
// set a new last line either.
#[test]
fn at_the_foot_of_the_page_there_is_no_room_below() {
    let foot = tagged(
        &content(52., "")
            .replace("20 200 Td", "20 40 Td")
            .replace("0 -52 Td /P <</MCID 3>> BDC", "0 90 Td /P <</MCID 3>> BDC"),
        &[&[0, 1, 2], &[3]],
    );
    // TEN's baseline is 12 and its hit rectangle reaches 3 pt below it; one
    // more line down is 2 pt below the page.
    assert_eq!(run(&foot, LAST).matrix[5], 12.);
    for text in [WIDEST, LAST] {
        let error = refusal(&foot, text, LONGER);
        assert!(error.contains("what is below it"), "{text}: {error}");
    }
}

// Read-only text of another block inside a line that would move -- between two
// of the paragraph's own runs -- would be left behind on its own.
#[test]
fn another_blocks_text_inside_a_moved_line_refuses_the_wrap() {
    let doc = tagged(
        &content(52., "").replace(
            &format!("({LAST}) Tj EMC"),
            &format!(
                "({LAST}) Tj EMC /P <</MCID 4>> BDC [(A) 3000 (A)] TJ EMC \
                 /P <</MCID 5>> BDC [-3000 ({LAST})] TJ EMC"
            ),
        ),
        &[&[0, 1, 2, 5], &[3], &[4]],
    );
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(
        error.contains("part of it below cannot be moved"),
        "{error}"
    );
}

// The paragraph's pitch is the pitch of its own size: an edit at another size
// keeps the refusal it had, and so does a run an earlier edit has already
// pushed along its line.
#[test]
fn a_different_size_or_a_run_already_pushed_keeps_the_page_edge_refusal() {
    let doc = paragraph(52.);
    let mut smaller = in_default_box(&doc, index_of(&doc, WIDEST), &format!("{LONGER} {LONGER}"));
    smaller.layout.as_mut().unwrap().size = 11.;
    let error = write(&mut doc.clone(), &[smaller]).unwrap_err();
    assert!(error.contains("it reaches the edge of the page"), "{error}");
    // FIFTY and the rest of its line as two runs: growing the first pushes
    // the second, which then has less room than it needs.
    let split = tagged(
        &content(52., "").replace(
            &format!("({WIDEST}) Tj"),
            "(FIFTY) Tj ( NINE ONCE AND DONE) Tj",
        ),
        &[&[0, 1, 2], &[3]],
    );
    let push = in_default_box(&split, index_of(&split, "FIFTY"), "FIFTY FIFTY");
    let wrap = in_default_box(&split, index_of(&split, " NINE ONCE AND DONE"), LONGER);
    write(&mut split.clone(), std::slice::from_ref(&push)).unwrap();
    let error = write(&mut split.clone(), &[push, wrap]).unwrap_err();
    assert!(error.contains("it reaches the edge of the page"), "{error}");
}

// A page whose annotation list cannot be read may have one over the lines a
// wrap would move, so the wrap is refused; nothing else on the page reads that
// list, and every other edit is accepted exactly as before.
#[test]
fn an_unreadable_annotation_list_refuses_a_wrap_and_nothing_else() {
    let mut doc = paragraph(52.);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    doc.get_dictionary_mut(page).unwrap().set("Annots", 7);
    let error = refusal(&doc, WIDEST, LONGER);
    assert!(error.contains("a drawing or an annotation"), "{error}");
    wrapped(&doc, WIDEST, "FIFTY NINE");
}

// A clip over the paragraph holds its lines where they are; a line the wrap
// would move out of it is refused rather than moved into the clip's shadow.
#[test]
fn a_clip_over_the_paragraph_stops_the_lines_it_would_move() {
    // TEN's hit rectangle is 169..184 and would be 155..170 one line down.
    let clipped = |bottom: f64| {
        tagged(
            &format!(
                "q 0 {bottom} 300 {} re W n {} Q",
                240. - bottom,
                content(52., "")
            ),
            &[&[0, 1, 2], &[3]],
        )
    };
    let error = refusal(&clipped(160.), WIDEST, LONGER);
    assert!(error.contains("what is below it"), "{error}");
    // The next paragraph is clipped away entirely, so nothing keeps a break
    // above it and it does not move.
    let runs = placed_runs(&wrapped(&clipped(150.), WIDEST, LONGER));
    assert_eq!(at(&runs, NEXT), (20., 120.));
}

// The preview crop has to show every pixel the wrap changes, and a moved line
// changes the pixels where it was as well as where it went. With a short third
// line and a wide fourth, the third moves into the fourth's place and covers
// only a sliver of what the fourth drew there.
#[test]
fn the_preview_covers_where_the_moved_lines_were_as_well_as_where_they_went() {
    let doc = tagged(
        &content(52., "").replace(
            &format!("({LAST}) Tj EMC"),
            &format!("({LAST}) Tj EMC 0 -14 Td /P <</MCID 4>> BDC ({WIDEST}) Tj EMC"),
        ),
        &[&[0, 1, 2, 4], &[3]],
    );
    let source = scan(&doc, 0).unwrap();
    let fourth = source
        .runs
        .iter()
        .filter(|run| run.text == WIDEST)
        .nth(1)
        .unwrap();
    let preview =
        preview_layout(&doc, &in_default_box(&doc, index_of(&doc, WIDEST), LONGER)).unwrap();
    // Where the fourth line was: 20..192.8 across, 67..82 down the page.
    let old = fourth.display_rect;
    let extent = preview.extent;
    assert!(
        extent[0] <= old[0] && extent[1] <= old[1] && extent[2] >= old[2] && extent[3] >= old[3],
        "{extent:?} does not cover {old:?}"
    );
}

// A run that flows from the end of the edit's line to the start of the next
// leaves a place right of the box and of where it lands, and the preview has
// to show that place emptied too.
#[test]
fn the_preview_covers_where_the_text_that_flowed_was() {
    let doc = split_line(52., "");
    let old = scan(&doc, 0).unwrap().runs[index_of(&doc, "ONCE AND DONE")].display_rect;
    let preview = preview_layout(
        &doc,
        &in_default_box(
            &doc,
            index_of(&doc, "FIFTY NINE"),
            "FIFTY NINE THEN FIRST AND SECOND AND",
        ),
    )
    .unwrap();
    let extent = preview.extent;
    assert!(
        extent[0] <= old[0] && extent[1] <= old[1] && extent[2] >= old[2] && extent[3] >= old[3],
        "{extent:?} does not cover {old:?}"
    );
}

// A line push gives a displacement to the first show after the edit and lets
// the rest of the line ride the cursor. Here the show that rides is the
// paragraph's last line, and the one given the displacement belongs to another
// block, so the wrap moving the paragraph down and the push moving that line
// along meet in a show the push never names on its own: only the record of the
// whole pushed line can refuse the pair.
#[test]
fn a_show_riding_a_pushed_line_is_not_also_moved_down_by_a_wrap() {
    let doc = tagged(
        &format!(
            "BT /F1 12 Tf 2 168 Td /P <</MCID 4>> BDC (A) Tj EMC /P <</MCID 5>> BDC (B) Tj EMC \
             /P <</MCID 2>> BDC ({LAST}) Tj EMC ET \
             BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC ET \
             BT /F1 12 Tf 20 184 Td /P <</MCID 1>> BDC ({WIDEST}) Tj EMC ET \
             BT /F1 12 Tf 20 120 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET"
        ),
        // Two lines and a heading, so that the paragraph is no column beside
        // the neighbour (see `beside`).
        &[&[1, 2], &[3], &[4, 5], &[0]],
    );
    let push = in_default_box(&doc, index_of(&doc, "A"), "ABCDE");
    let wrap = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
    for alone in [&push, &wrap] {
        write(&mut doc.clone(), std::slice::from_ref(alone))
            .unwrap_or_else(|error| panic!("{}: {error}", alone.replacement));
    }
    let error = write(&mut doc.clone(), &[push, wrap]).unwrap_err();
    assert!(error.contains("another pending edit"), "{error}");
}

// Two columns over a paragraph set across both: each column's wrap carries the
// paragraph down by its own drop, and each is laid out against the page as it
// was loaded, so neither knows the other moved it. The pair is refused, in
// either order and whichever column drops further. Before the refusal, the
// later wrap's move replaced the earlier one's, and with the longer column
// earlier in the stream the paragraph went down by the shorter drop, onto the
// longer column's new last line.
#[test]
fn two_wraps_that_both_move_one_paragraph_are_refused() {
    let doc = tagged(
        "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC (ONE AND) Tj EMC \
         0 -14 Td /P <</MCID 1>> BDC (DONE NINE) Tj EMC 0 -14 Td /P <</MCID 2>> BDC (TEN) Tj EMC ET \
         BT /F1 12 Tf 170 200 Td /P <</MCID 3>> BDC (BRANCH ONE) Tj EMC \
         0 -14 Td /P <</MCID 4>> BDC (BRANCH SIDE) Tj EMC 0 -14 Td /P <</MCID 5>> BDC (BRANCH TEN) Tj EMC ET \
         BT /F1 12 Tf 20 158 Td /P <</MCID 6>> BDC (FIRST AND SECOND BRANCH ONCE AND DONE) Tj EMC ET",
        &[&[0, 1, 2], &[3, 4, 5], &[6]],
    );
    let across = "FIRST AND SECOND BRANCH ONCE AND DONE";
    // Left four lines down and right two, then left two and right three: the
    // first is the pair the overwrite got wrong, the second the pair it got
    // right only because the longer drop came last in the stream.
    for (left, right, far) in [
        (
            "TEN AND DONE NINE SIDE ONE ONCE FIRST AND",
            "BRANCH TEN AND DONE SIDE",
            102.,
        ),
        (
            "TEN AND DONE NINE SIDE ONE",
            "BRANCH TEN AND DONE SIDE ONCE FIRST",
            116.,
        ),
    ] {
        let left = in_default_box(&doc, index_of(&doc, "TEN"), left);
        let right = in_default_box(&doc, index_of(&doc, "BRANCH TEN"), right);
        // Each alone is accepted and moves the paragraph; the one that drops
        // further is where the pair would have had to put it.
        let alone: Vec<f64> = [&left, &right]
            .iter()
            .map(|change| {
                let mut copy = doc.clone();
                write(&mut copy, std::slice::from_ref(*change))
                    .unwrap_or_else(|error| panic!("{}: {error}", change.replacement));
                at(&placed_runs(&copy), across).1
            })
            .collect();
        assert!(alone.iter().all(|y| *y < 158.), "{alone:?}");
        assert_eq!(alone.iter().copied().fold(f64::MAX, f64::min), far);
        for batch in [[left.clone(), right.clone()], [right.clone(), left.clone()]] {
            let mut copy = doc.clone();
            let before = copy.objects.clone();
            let error = write(&mut copy, &batch).unwrap_err();
            assert!(error.contains("another pending edit"), "{error}");
            assert_eq!(copy.objects, before);
        }
    }
}

#[test]
fn wrapped_clipped_line_has_the_same_hit_bounds_after_reopening() {
    for (target, next_y, clip_top) in [(LAST, 120, 174), (LAST, 120, 200), (NEXT, 158, 160)] {
        let show = |name: &str, mcid: u8, y: i32| {
            let text = format!("BT /F1 12 Tf 20 {y} Td /P <</MCID {mcid}>> BDC ({name}) Tj EMC ET");
            if name == target {
                format!("q 0 100 300 {} re W n {text} Q", clip_top - 100)
            } else {
                text
            }
        };
        let body = [
            show(FIRST, 0, 200),
            show(WIDEST, 1, 186),
            show(LAST, 2, 172),
            show(NEXT, 3, next_y),
        ]
        .join(" ");
        let doc = tagged(&body, &[&[0, 1, 2], &[3]]);
        let original = run(&doc, target);
        let change = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
        let hit = placements(&doc, 0, std::slice::from_ref(&change)).unwrap()[&original.operator];
        let mut saved = doc;
        write(&mut saved, &[change]).unwrap();
        assert_eq!(hit, run(&saved, target).display_rect);
        assert_eq!(hit[3] - hit[1], 15.);
    }
}

#[test]
fn wrapping_keeps_a_fill_and_sign_rule_in_place() {
    let body = content(52., "");
    let rule = "0 g 20 170 21.6 0.8 re f";
    for protected in [false, true] {
        let paint = if protected {
            format!("/ADBE_FillSign BMC {rule} EMC")
        } else {
            rule.into()
        };
        let mut doc = tagged(&format!("{body} {paint}"), &[&[0, 1, 2], &[3]]);
        let before = inspect(&doc, 0).unwrap().graphics;
        let change = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
        let objects = doc.objects.clone();
        if write(&mut doc, &[change]).is_err() {
            assert!(protected);
            assert_eq!(doc.objects, objects);
        } else {
            assert_eq!(before == inspect(&doc, 0).unwrap().graphics, protected);
        }
    }
}

fn check_pinned_baseline(mut doc: Document, name: &str) {
    let baseline = |doc: &Document| {
        inspect(doc, 0)
            .unwrap()
            .preserved
            .into_iter()
            .find(|run| run.text == name)
            .unwrap()
            .matrix[5]
    };
    let old = baseline(&doc);
    let change = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
    let objects = doc.objects.clone();
    if write(&mut doc, &[change]).is_ok() {
        assert_eq!(baseline(&doc), old);
    } else {
        assert_eq!(doc.objects, objects);
    }
}

#[test]
fn wrapping_keeps_an_untagged_pages_footer_at_its_baseline() {
    let mut body = content(52., "").replace(" EMC", "");
    for slot in 0..4 {
        body = body.replace(&format!("/P <</MCID {slot}>> BDC "), "");
    }
    let footer = format!("({LAST}) Tj");
    let body = body.replace(
        &footer,
        &format!("/Artifact <</Type /Pagination /Subtype /Footer>> BDC {footer} EMC"),
    );
    check_pinned_baseline(super::layout_tests::synthetic(&body), LAST);
}

#[test]
fn wrapping_cannot_move_a_span_out_of_its_figure() {
    let body = content(28., "").replace("/P <</MCID 3>>", "/Span <</MCID 3>>");
    let mut doc = tagged(&body, &[&[0, 1, 2], &[3]]);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let root = doc
        .catalog()
        .unwrap()
        .get(b"StructTreeRoot")
        .unwrap()
        .as_reference()
        .unwrap();
    let parent = doc
        .get_dictionary(root)
        .unwrap()
        .get(b"ParentTree")
        .unwrap()
        .as_reference()
        .unwrap();
    let mut nums = doc
        .get_dictionary(parent)
        .unwrap()
        .get(b"Nums")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    let slots = nums[1].as_array_mut().unwrap();
    let figure = slots[3].as_reference().unwrap();
    let span = doc.add_object(dictionary! { "Type" => "StructElem", "S" => "Span", "P" => figure, "Pg" => page, "K" => 3 });
    slots[3] = span.into();
    doc.get_dictionary_mut(parent).unwrap().set("Nums", nums);
    let element = doc.get_dictionary_mut(figure).unwrap();
    element.set("S", "Figure");
    element.set("K", span);
    element.set("A", dictionary! { "O" => "Layout", "BBox" => vec![18.into(), 140.into(), 180.into(), 156.into()] });
    check_pinned_baseline(doc, NEXT);
}

#[test]
fn a_clipped_groups_full_width_is_reserved_when_wrapping() {
    let body = format!(
        "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({FIRST}) Tj EMC ET          BT /F1 12 Tf 20 186 Td /P <</MCID 1>> BDC ({WIDEST}) Tj EMC ET          q 0 100 300 74 re W n BT /F1 12 Tf 20 172 Td /P <</MCID 2>> BDC (T) Tj 7.2 0 Td (EN) Tj EMC ET Q          BT /F1 12 Tf 20 120 Td /P <</MCID 3>> BDC ({NEXT}) Tj EMC ET");
    for obstacle in ["", "q 35 155 3 4 re f Q"] {
        let mut doc = tagged(&format!("{body} {obstacle}"), &[&[0, 1, 2], &[3]]);
        let operator = run(&doc, LAST).operator;
        let change = in_default_box(&doc, index_of(&doc, WIDEST), LONGER);
        if obstacle.is_empty() {
            let hit = placements(&doc, 0, std::slice::from_ref(&change)).unwrap()[&operator];
            write(&mut doc, &[change]).unwrap();
            let a = run(&doc, "T").display_rect;
            let b = run(&doc, "EN").display_rect;
            for (pending, saved) in hit.into_iter().zip([
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]) {
                assert!((pending - saved).abs() < 0.0001);
            }
        } else {
            let objects = doc.objects.clone();
            write(&mut doc, &[change]).unwrap_err();
            assert_eq!(doc.objects, objects);
        }
    }
}

#[test]
fn word_textbox_with_two_direct_sequences_wraps_as_one_block() {
    let source = format!(
        "BT /F1 12 Tf 20 200 Td /P <</MCID 0>> BDC ({WIDEST}) Tj EMC \
         0 -30 Td /P <</MCID 1>> BDC ({NEXT}) Tj EMC ET"
    );
    let mut doc = tagged(&source, &[&[0, 1]]);
    for object in doc.objects.values_mut() {
        let Ok(dict) = object.as_dict_mut() else {
            continue;
        };
        if dict.get(b"S").and_then(Object::as_name).ok() == Some(b"P") {
            dict.set("S", "Textbox");
        }
        if dict.get(b"Type").and_then(Object::as_name).ok() == Some(b"StructTreeRoot") {
            dict.set("RoleMap", dictionary! { "Textbox" => "Sect" });
        }
    }
    let short = wrapped(&doc, WIDEST, "FIRST");
    assert_eq!(run(&short, NEXT).matrix[5], 170.);
    // Two MCIDs alone do not mark a paragraph break. Compare the same
    // words with one explicit paragraph and with a real break between them.
    let saved = placed_runs(&wrapped(&doc, WIDEST, LONGER));
    let single = tagged(&source, &[&[0, 1]]);
    assert_eq!(saved, placed_runs(&wrapped(&single, WIDEST, LONGER)));
    assert_eq!(at(&saved, NEXT), (20., 140.));
    let separate = tagged(&source, &[&[0], &[1]]);
    let split = placed_runs(&wrapped(&separate, WIDEST, LONGER));
    assert_eq!(at(&split, NEXT), (20., 155.));
}
