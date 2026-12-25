use crate::textedit::{self, fonts::fallback, inspect, Change, EditFont, Layout, Run};
use lopdf::{content::Content, dictionary, Document, Object, ObjectId, Stream};

const OTHERS: &str = "ĞğİıŞş";

/// A simple WinAnsi font of a bundled face, as Word embeds the Latin letters.
fn latin(doc: &mut Document, style: u8, name: &str) -> ObjectId {
    let bytes = fallback::data(style);
    let face = ttf_parser::Face::parse(bytes, 0).unwrap();
    let widths: Vec<Object> = (32_u8..=255)
        .map(|code| Object::from(width(&face, char::from(code)) as f32))
        .collect();
    let program = doc.add_object(Stream::new(dictionary! {}, bytes.to_vec()));
    let descriptor = doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => name, "Flags" => 32,
        "FontBBox" => vec![0.into(), Object::Integer(-300), 1000.into(), 1000.into()],
        "ItalicAngle" => 0, "Ascent" => 900, "Descent" => -250,
        "CapHeight" => 700, "StemV" => 80, "FontFile2" => program
    });
    doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => name,
        "Encoding" => "WinAnsiEncoding", "FirstChar" => 32, "LastChar" => 255,
        "Widths" => widths, "FontDescriptor" => descriptor
    })
}

/// The second subset of the same face that holds the letters WinAnsi does not.
fn others(doc: &mut Document, style: u8, name: &str) -> ObjectId {
    let (font, _) = fallback::Font::subset(style, OTHERS).unwrap();
    let id = font.install(doc, &mut Default::default()).unwrap();
    let child = {
        let font = doc.get_dictionary_mut(id).unwrap();
        font.set("BaseFont", name);
        font.get(b"DescendantFonts").unwrap().as_array().unwrap()[0].clone()
    };
    let descriptor = {
        let child = match &child {
            Object::Reference(id) => doc.get_dictionary_mut(*id).unwrap(),
            _ => panic!("a descendant font is an object"),
        };
        child.set("BaseFont", name);
        child
            .get(b"FontDescriptor")
            .unwrap()
            .as_reference()
            .unwrap()
    };
    doc.get_dictionary_mut(descriptor)
        .unwrap()
        .set("FontName", name);
    id
}

fn width(face: &ttf_parser::Face<'_>, ch: char) -> f64 {
    let advance = face
        .glyph_index(ch)
        .and_then(|glyph| face.glyph_hor_advance(glyph))
        .unwrap_or(0);
    f64::from(advance) * 1000. / f64::from(face.units_per_em())
}

/// F1 and F2 are two subsets of one face, F3 and F4 of its bold.
fn document(content: &str) -> Document {
    let mut doc = textedit::tests::with_content(content.as_bytes());
    let fonts = dictionary! {
        "F1" => latin(&mut doc, 0, "AAAAAA+Face"), "F2" => others(&mut doc, 0, "BBBBBB+Face"),
        "F3" => latin(&mut doc, 1, "CCCCCC+Face-Bold"),
        "F4" => others(&mut doc, 1, "DDDDDD+Face-Bold")
    };
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let page = doc.get_dictionary_mut(page).unwrap();
    page.set("Resources", dictionary! { "Font" => fonts });
    page.set("MediaBox", vec![0.into(), 0.into(), 600.into(), 240.into()]);
    doc
}

/// Each paragraph owns a distinct marked-content sequence.
fn tagged(content: &str) -> Document {
    let separate = content.contains("/MCID 1");
    let content = content
        .replace(" EMC\n", "\n")
        .replace("/Span <</MCID 0/Lang (tr-TR)>> BDC ", "")
        .replace(
            "/Span <</MCID 1/Lang (tr-TR)>> BDC ",
            "EMC /P <</MCID 1>> BDC ",
        );
    let mut doc = document(&format!("/P <</MCID 0>> BDC {content} EMC"));
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let root = doc.new_object_id();
    let parent = doc.new_object_id();
    let cells: Vec<Object> = (0..if separate { 2 } else { 1 })
        .map(|id| {
            Object::Reference(doc.add_object(dictionary! {
                "Type" => "StructElem", "S" => "P", "P" => parent, "Pg" => page, "K" => id
            }))
        })
        .collect();
    let parents = doc.add_object(dictionary! {
        "Nums" => vec![0.into(), Object::Array(cells.clone())]
    });
    doc.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "StructTreeRoot", "K" => vec![Object::Reference(parent)], "ParentTree" => parents
        }),
    );
    doc.get_dictionary_mut(page)
        .unwrap()
        .set("StructParents", 0);
    let catalog = doc.catalog_mut().unwrap();
    catalog.set("StructTreeRoot", root);
    catalog.set("MarkInfo", dictionary! { "Marked" => true });
    doc.objects.insert(
        parent,
        dictionary! {"Type"=>"StructElem","S"=>"Document","P"=>root,"Pg"=>page,"K"=>cells}.into(),
    );
    doc
}

/// Where a line is being set, and what has been set.
struct Pen {
    x: f64,
    y: f64,
    content: String,
}

/// One piece: its font, its size, its horizontal scale and its text.
type Piece<'a> = (&'a str, f64, f64, &'a str);

fn codes(font: &str, text: &str) -> String {
    text.chars()
        .map(|ch| {
            if matches!(font, "F2" | "F4") {
                let mut sorted: Vec<char> = OTHERS.chars().collect();
                sorted.sort_unstable();
                let at = sorted.iter().position(|other| *other == ch).unwrap();
                format!("{:04X}", at + 1)
            } else {
                format!("{:02X}", u8::try_from(u32::from(ch)).unwrap())
            }
        })
        .collect()
}

fn measure((font, size, scale, text): Piece) -> f64 {
    let style = u8::from(matches!(font, "F3" | "F4"));
    let face = ttf_parser::Face::parse(fallback::data(style), 0).unwrap();
    text.chars().map(|ch| width(&face, ch)).sum::<f64>() * size * scale / 1000.
}

impl Pen {
    fn at(x: f64, y: f64) -> Self {
        Pen {
            x,
            y,
            content: String::new(),
        }
    }

    /// A piece the way Word writes one: a sequence, a clip and a text object of
    /// its own, `state` set inside it.
    fn piece(mut self, mcid: u32, state: &str, piece: Piece) -> Self {
        let (font, size, scale, text) = piece;
        self.content += &format!(
            "/Span <</MCID {mcid}/Lang (tr-TR)>> BDC q 0 0 600 240 re W* n BT /{font} {size} Tf \
             {scale} 0 0 1 {:.3} {:.3} Tm {state} [<{}>] TJ ET Q EMC\n",
            self.x,
            self.y,
            codes(font, text)
        );
        self.x += measure(piece);
        self
    }

    fn line(self, pieces: &[Piece]) -> Self {
        pieces
            .iter()
            .fold(self, |pen, piece| pen.piece(0, "0.1 0.2 0.3 rg", *piece))
    }

    fn skip(mut self, by: f64) -> Self {
        self.x += by;
        self
    }

    fn draw(mut self, content: &str) -> Self {
        self.content += content;
        self.content += "\n";
        self
    }

    fn down(mut self, x: f64, by: f64) -> Self {
        (self.x, self.y) = (x, self.y - by);
        self
    }
}

const HEADING: [Piece; 6] = [
    ("F1", 10.56, 0.9, "De"),
    ("F2", 9.96, 0.92, "ğ"),
    ("F1", 10.56, 0.897, "erlen"),
    ("F1", 9.48, 1., "dirme"),
    ("F1", 10.56, 0.88, " f"),
    ("F1", 10.56, 0.9, "ormu"),
];

fn runs(doc: &Document) -> Vec<Run> {
    textedit::scan(doc, 0).unwrap().runs
}

fn texts(doc: &Document) -> Vec<String> {
    runs(doc)
        .into_iter()
        .map(|run| run.text)
        .filter(|text| !text.is_empty())
        .collect()
}

fn change(doc: &Document, original: &str, replacement: &str, font: Option<EditFont>) -> Change {
    let page = textedit::scan(doc, 0).unwrap();
    let run = page
        .runs
        .iter()
        .find(|run| run.text == original)
        .unwrap_or_else(|| panic!("no run {original}: {:?}", texts(doc)));
    Change {
        layout: font.map(|font| Layout::opened(run, font)),
        page: 0,
        revision: page.revision.clone(),
        operator: run.operator,
        original: original.into(),
        replacement: replacement.into(),
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_line_in_pieces_of_two_subsets_is_one_run_set_as_most_of_it_is() {
    let pen = Pen::at(40., 180.).line(&HEADING);
    let end = pen.x;
    let doc = tagged(
        &pen.down(40., 40.)
            .line(&[("F1", 12., 1., "SECOND")])
            .content,
    );
    let runs = runs(&doc);
    assert_eq!(runs.len(), 2);
    let run = &runs[0];
    assert_eq!(run.text, "Değerlendirme formu");
    assert_eq!((run.matrix[4], run.matrix[5]), (40., 180.));
    assert_eq!((run.size, run.font.as_str()), (10.56, "F1"));
    // As wide as its pieces were, whatever scale each of them had.
    assert!(near(run.advance * run.matrix[0], end - 40.));
    assert!((0.88..1.).contains(&run.matrix[0]), "{}", run.matrix[0]);
    assert!(near(f64::from(run.display_rect[0]), 40.));
    assert_eq!(runs[1].text, "SECOND");
}

#[test]
fn an_edited_line_is_drawn_once_and_leaves_its_marks_and_the_rest() {
    let content = Pen::at(40., 180.)
        .line(&HEADING)
        .down(40., 40.)
        .line(&[("F1", 12., 1., "SECOND")])
        .content;
    for replacement in ["Değişen", "Değerlendirme formunun yeni ve uzun başlığı", ""] {
        let mut doc = tagged(&content);
        let before = runs(&doc);
        let tree = doc.catalog().unwrap().get(b"StructTreeRoot").unwrap();
        let tree = doc
            .get_object(tree.as_reference().unwrap())
            .unwrap()
            .clone();
        let marks = |doc: &Document| -> Vec<String> {
            let page = crate::pagetree::ordered_pages(doc)[0];
            Content::decode(&doc.get_page_content(page))
                .unwrap()
                .operations
                .iter()
                .filter(|op| matches!(op.operator.as_str(), "BDC" | "EMC" | "re" | "BT" | "ET"))
                .map(|op| format!("{} {:?}", op.operator, op.operands))
                .collect()
        };
        let marked = marks(&doc);
        let edit = change(
            &doc,
            "Değerlendirme formu",
            replacement,
            Some(EditFont::NotoSans),
        );
        textedit::write(&mut doc, &[edit]).unwrap();
        assert_eq!(marks(&doc), marked);
        let after = runs(&doc);
        if replacement.is_empty() {
            assert_eq!(texts(&doc), ["SECOND"]);
        } else {
            assert_eq!(texts(&doc), [replacement, "SECOND"]);
            let matrix = after[0].matrix.iter().zip(before[0].matrix);
            assert!(matrix.clone().all(|(a, b)| (a - b).abs() < 1e-5));
            assert_eq!(after[0].size, before[0].size);
        }
        let last = |runs: &[Run]| {
            let run = runs.iter().find(|run| run.text == "SECOND").unwrap();
            (run.matrix, run.advance, run.display_rect)
        };
        assert_eq!(last(&after), last(&before));
        let root = doc.catalog().unwrap().get(b"StructTreeRoot").unwrap();
        assert_eq!(doc.get_object(root.as_reference().unwrap()).unwrap(), &tree);
    }
}

#[test]
fn pieces_that_are_not_one_line_stay_the_runs_they_were() {
    const DARK: &str = "0.1 0.2 0.3 rg";
    let start = || Pen::at(40., 180.).piece(0, DARK, ("F2", 12., 1., "İŞ"));
    let next: Piece = ("F1", 12., 1., "CD");
    let raised = |mut pen: Pen, by: f64| {
        pen.y += by;
        pen
    };
    let cases: Vec<(&str, Pen)> = vec![
        ("the next paragraph", start().piece(1, DARK, next)),
        ("a different clip", {
            let mut pen = start().piece(0, DARK, next);
            pen.content = pen.content.replacen("0 0 600 240 re", "0 0 500 240 re", 1);
            pen
        }),
        ("a column", start().skip(9.).piece(0, DARK, next)),
        ("a superscript", raised(start(), 3.).piece(0, DARK, next)),
        ("a bold word", start().piece(0, DARK, ("F3", 12., 1., "CD"))),
        (
            "a smaller word",
            start().piece(0, DARK, ("F1", 9., 1., "CD")),
        ),
        ("another colour", start().piece(0, "1 0 0 rg", next)),
        (
            "a stroked word",
            start().piece(0, "0.1 0.2 0.3 rg 2 Tr", next),
        ),
        ("a tab of spaces", {
            let pen = start().piece(0, DARK, ("F1", 12., 1., "      "));
            pen.piece(0, DARK, next)
        }),
        ("a rule between two cells", {
            let pen = start().skip(2.);
            let rule = format!("{:.2} 170 0.5 30 re f", pen.x);
            pen.draw(&rule).skip(2.5).piece(0, DARK, next)
        }),
        ("a highlight laid between them", {
            let pen = start();
            let shade = format!("1 1 0 rg {:.2} 176 20 16 re f", pen.x);
            pen.draw(&shade).piece(0, DARK, next)
        }),
    ];
    for (name, pen) in cases {
        let found: Vec<String> = runs(&tagged(&pen.content))
            .into_iter()
            .map(|run| run.text)
            .filter(|text| !text.trim().is_empty())
            .collect();
        assert_eq!(found, ["İŞ", "CD"], "{name}");
    }
    // The same two pieces are one where none of that is true, whichever
    // operator names their colour and whatever is ruled under them.
    for (first, second) in [
        (DARK, DARK),
        ("0.5 g", "0.5 0.5 0.5 rg"),
        ("", "0 0 0 rg"),
        ("/DeviceRGB cs 1 0 0 sc", "1 0 0 rg"),
    ] {
        let pen = Pen::at(40., 180.)
            .piece(0, first, ("F2", 12., 1., "İŞ"))
            .draw("40 178 30 0.5 re f")
            .piece(0, second, next);
        assert_eq!(texts(&tagged(&pen.content)), ["İŞCD"], "{first} {second}");
    }
}

#[test]
fn a_gap_reads_as_a_space_and_a_stray_space_does_not() {
    let pen = Pen::at(40., 180.)
        .line(&[("F1", 12., 1., "A"), ("F2", 12., 1., "Ş")])
        .skip(3.)
        .line(&[("F1", 12., 1., "CD")]);
    assert_eq!(texts(&tagged(&pen.content)), ["AŞ CD"]);
    // Word leaves a space behind a letter from the other subset and sets the
    // rest of the word back over it.
    let word = |back: f64, letter: Piece| {
        let pen = Pen::at(40., 180.)
            .line(&[("F1", 12., 1., "S"), letter, ("F1", 12., 1., " ")])
            .skip(-back)
            .line(&[("F1", 12., 1., "BER")]);
        texts(&tagged(&pen.content))
    };
    assert_eq!(word(2., ("F2", 12., 1., "İ")), ["SİBER"]);
    assert_eq!(word(0., ("F2", 12., 1., "İ")), ["Sİ BER"]);
    assert_eq!(word(2., ("F1", 12., 1., "I")), ["S", "I", " ", "BER"]);
}

#[test]
fn a_letter_in_the_fallback_style_belongs_to_its_word() {
    let line = |letter: Piece| {
        let pen = Pen::at(40., 180.)
            .piece(0, "0 g", ("F3", 12., 1., "Kullan"))
            .piece(0, "0.3 g", letter)
            .piece(0, "0 g", ("F3", 12., 1., "m"));
        tagged(&pen.content)
    };
    let doc = line(("F2", 12., 1., "ı"));
    assert_eq!(texts(&doc), ["Kullanım"]);
    assert_eq!(runs(&doc)[0].font, "F3");
    // A Latin letter the bold face has was set in the regular one on purpose.
    assert_eq!(texts(&line(("F1", 12., 1., "i"))), ["Kullan", "i", "m"]);
}

/// A line the way Quartz writes one: a text object that changes font inside its
/// words, every show after the first where the one before it ended.
fn quartz(tail: &str) -> Document {
    document(&format!(
        "BT /F1 12 Tf 1 0 0 1 40 180 Tm <{}> Tj /F2 12 Tf <{}> Tj /F1 12 Tf [<{}>] TJ {tail} ET \
         BT /F1 12 Tf 40 140 Td (SECOND) Tj ET",
        codes("F1", "Do"),
        codes("F2", "ğ"),
        codes("F1", "ru"),
    ))
}

#[test]
fn a_line_that_changes_font_inside_a_word_is_joined_on_any_page() {
    let doc = quartz("");
    assert!(textedit::scan(&doc, 0).is_ok());
    assert_eq!(texts(&doc), ["Doğru", "SECOND"]);
    // What follows on the line starts from the last piece's cursor and stays
    // where it was, whether the line grows into its room or goes.
    let bold = "/F3 12 Tf 1 0 0 rg <204142> Tj";
    for replacement in ["Doğ", "Doğr", ""] {
        let mut doc = quartz(bold);
        assert_eq!(texts(&doc), ["Doğru", " AB", "SECOND"]);
        let after = |doc: &Document| {
            let run = runs(doc).into_iter().find(|run| run.text == " AB").unwrap();
            (run.matrix, run.advance)
        };
        let before = after(&doc);
        let edit = change(&doc, "Doğru", replacement, Some(EditFont::NotoSans));
        textedit::write(&mut doc, &[edit]).unwrap();
        let (matrix, advance) = after(&doc);
        assert!(near(matrix[4], before.0[4]) && near(matrix[5], before.0[5]));
        assert_eq!(advance, before.1);
        let expected: Vec<&str> = [replacement, " AB", "SECOND"]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect();
        assert_eq!(texts(&doc), expected);
    }
}

#[test]
fn a_joined_line_pushes_and_is_pushed_whole() {
    let mut doc = quartz("/F3 12 Tf 1 0 0 rg <204142> Tj");
    let before = runs(&doc);
    let edits = [
        change(&doc, "Doğru", "Doğrudan ve uzun", Some(EditFont::NotoSans)),
        change(&doc, " AB", " BA", Some(EditFont::NotoSansBold)),
    ];
    textedit::write(&mut doc, &edits).unwrap();
    assert_eq!(texts(&doc), ["Doğrudan ve uzun", " BA", "SECOND"]);
    let after: Vec<Run> = runs(&doc)
        .into_iter()
        .filter(|run| !run.text.is_empty())
        .collect();
    assert!(after[1].matrix[4] > before[1].matrix[4] + 20.);
    assert_eq!(after[2].matrix, before[2].matrix);

    // A bold word before a line in pieces moves all of them by as much.
    let content = Pen::at(40., 180.)
        .piece(0, "0 g", ("F3", 12., 1., "AB"))
        .skip(3.)
        .line(&HEADING)
        .content;
    let mut doc = tagged(&content);
    let line = |doc: &Document| {
        runs(doc)
            .into_iter()
            .find(|run| run.text == "Değerlendirme formu")
            .unwrap_or_else(|| panic!("{:?}", texts(doc)))
    };
    let before = line(&doc);
    let edit = change(&doc, "AB", "ABABAB", Some(EditFont::NotoSansBold));
    textedit::write(&mut doc, &[edit]).unwrap();
    let after = line(&doc);
    assert!(after.matrix[4] > before.matrix[4] + 20.);
    assert!(near(after.advance, before.advance));
}

#[test]
fn a_joined_line_its_clip_ends_with_is_set_closer_before_it_is_refused() {
    // Word sets the pieces of a line closer than their widths and clips the
    // line where it ended, so its own words, set again, are wider than the clip.
    let pieces = ["De", "ğ", "er", "le", "nd", "ir", "me", " f", "or", "mu"];
    let pen = pieces.iter().fold(Pen::at(40., 180.), |pen, text| {
        let font = if *text == "ğ" { "F2" } else { "F1" };
        pen.line(&[(font, 10., 1., text)]).skip(-0.2)
    });
    let end = pen.x + 0.2;
    let content = pen
        .content
        .replace("0 0 600 240 re", &format!("0 0 {end:.3} 240 re"));
    let set = |replacement: &str| {
        let mut doc = tagged(&content);
        let edit = change(
            &doc,
            "Değerlendirme formu",
            replacement,
            Some(EditFont::NotoSans),
        );
        textedit::write(&mut doc, &[edit]).map(|()| runs(&doc).remove(0))
    };
    for replacement in ["değerlendirme formu", "Değerlendirme forma"] {
        let run = set(replacement).unwrap();
        assert_eq!(run.text, replacement);
        assert_eq!(run.size, 10.);
        assert!(f64::from(run.display_rect[2]) <= end + 0.01, "{run:?}");
    }
    let why = set("Değerlendirme formları").unwrap_err();
    assert!(why.contains("clips the space after it"), "{why}");
}

#[test]
fn without_a_font_a_joined_line_keeps_its_own_and_its_width() {
    let content = Pen::at(40., 180.).line(&HEADING).content;
    let mut doc = tagged(&content);
    let edit = change(&doc, "Değerlendirme formu", "Yeni form", None);
    textedit::write(&mut doc, &[edit]).unwrap();
    assert_eq!(texts(&doc), ["Yeni form"]);
    let run = runs(&doc)
        .into_iter()
        .find(|run| !run.text.is_empty())
        .unwrap();
    assert_eq!(run.font, "F1");
    for (replacement, refusal) in [
        ("Değişen", "printable Latin-1"),
        ("Yeni form ve daha uzun bir metin", "box width"),
    ] {
        let mut doc = tagged(&content);
        let before = doc.objects.clone();
        let edit = change(&doc, "Değerlendirme formu", replacement, None);
        let why = textedit::write(&mut doc, &[edit]).unwrap_err();
        assert!(why.contains(refusal), "{replacement}: {why}");
        assert_eq!(doc.objects, before);
    }
}

#[test]
fn a_page_that_could_be_edited_keeps_a_word_in_two_shows_as_two() {
    // One word, one font, no change of style: two runs before, and two now.
    let doc = document("BT /F1 12 Tf 40 180 Td (SYNTH) Tj (ETIC) Tj ET");
    assert_eq!(texts(&doc), ["SYNTH", "ETIC"]);
    // A line shattered inside its words is a line nobody could edit.
    let pieces: Vec<Piece> = ["SY", "NT", "HE", "TIC L", "INE"]
        .iter()
        .map(|text| ("F1", 12., 1., *text))
        .collect();
    let content = pieces.iter().fold(Pen::at(40., 180.), |mut pen, piece| {
        pen.content += &format!(
            "BT /F1 12 Tf 1 0 0 1 {:.3} 180 Tm ({}) Tj ET\n",
            pen.x, piece.3
        );
        pen.x += measure(*piece);
        pen
    });
    assert_eq!(texts(&document(&content.content)), ["SYNTHETIC LINE"]);
}

#[test]
fn a_joined_line_stays_within_the_text_limit() {
    // 9 pieces of 500 letters at a hundredth of a point: past MAX_TEXT.
    let long = "A".repeat(500);
    let content = (0..9).fold(Pen::at(40., 180.), |pen, _| {
        pen.line(&[("F1", 1., 0.1, &long)])
    });
    let found = runs(&tagged(&content.content));
    assert!(found.len() > 1);
    assert!(found
        .iter()
        .all(|run| run.text.chars().count() <= textedit::MAX_TEXT));
    let page = inspect(&tagged(&content.content), 0).unwrap();
    assert_eq!(page.joined.len(), 1);
}
