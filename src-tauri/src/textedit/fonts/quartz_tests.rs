//! The two TrueType subsets macOS writes one face as: MacRoman for the letters
//! that encoding has, and a symbolic one, by ToUnicode, for the rest.
use super::fallback;
use crate::textedit::{self, Change, EditFont, Layout};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

/// A subset of the bundled face with `map` as its only character map, the
/// Macintosh one: a glyph for each code.
fn program(map: &[(u8, char)], unicode: Option<&[(u16, char)]>) -> Vec<u8> {
    let source = fallback::data(0);
    let face = ttf_parser::Face::parse(source, 0).unwrap();
    let glyph = |ch: char| face.glyph_index(ch).unwrap().0.to_be_bytes();
    let others = unicode.unwrap_or_default();
    let wanted: Vec<char> = map
        .iter()
        .map(|(_, ch)| *ch)
        .chain(others.iter().map(|(_, ch)| *ch))
        .collect();
    let codes: Vec<u8> = [0, 0]
        .into_iter()
        .chain(wanted.iter().flat_map(|ch| glyph(*ch)))
        .collect();
    let (subset, glyphs) = super::fallback_subset::build(source, &codes).unwrap();
    let glyphs = &glyphs[2..];
    let mut mac = vec![0_u8, 0, 1, 6, 0, 0];
    let mut table = [0_u8; 256];
    for ((code, _), glyph) in map.iter().zip(glyphs.chunks_exact(2)) {
        assert_eq!(glyph[0], 0);
        table[usize::from(*code)] = glyph[1];
    }
    mac.extend(table);
    let mut records = vec![(1_u16, 0_u16, mac)];
    if !others.is_empty() {
        // Format 12: one group for each character.
        let mut windows = vec![0, 12, 0, 0];
        windows.extend((16 + 12 * others.len() as u32).to_be_bytes());
        windows.extend(0_u32.to_be_bytes());
        windows.extend((others.len() as u32).to_be_bytes());
        for ((code, _), glyph) in others.iter().zip(glyphs[map.len() * 2..].chunks_exact(2)) {
            let glyph = u32::from(u16::from_be_bytes([glyph[0], glyph[1]]));
            for value in [u32::from(*code), u32::from(*code), glyph] {
                windows.extend(value.to_be_bytes());
            }
        }
        records.push((3, 1, windows));
    }
    let mut cmap = vec![0, 0];
    cmap.extend((records.len() as u16).to_be_bytes());
    let mut at = 4 + 8 * records.len() as u32;
    for (platform, encoding, bytes) in &records {
        cmap.extend(platform.to_be_bytes());
        cmap.extend(encoding.to_be_bytes());
        cmap.extend(at.to_be_bytes());
        at += bytes.len() as u32;
    }
    for (_, _, bytes) in &records {
        cmap.extend(bytes);
    }
    super::fallback_subset::with_tables(&subset, &[(*b"cmap", &cmap)]).unwrap()
}

fn width(ch: char) -> i64 {
    let face = ttf_parser::Face::parse(fallback::data(0), 0).unwrap();
    let advance = face.glyph_hor_advance(face.glyph_index(ch).unwrap());
    let advance = f64::from(advance.unwrap()) * 1000. / f64::from(face.units_per_em());
    advance.round() as i64
}

fn font(doc: &mut Document, name: &str, flags: i64, map: &[(u8, char)], file: Vec<u8>) -> ObjectId {
    let (first, last) = (map[0].0, map[map.len() - 1].0);
    let mut widths = vec![0; usize::from(last - first) + 1];
    for (code, ch) in map {
        widths[usize::from(code - first)] = width(*ch);
    }
    let widths: Vec<Object> = widths.into_iter().map(Object::Integer).collect();
    let file = doc.add_object(Stream::new(Dictionary::new(), file));
    let descriptor = doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => name, "Flags" => flags,
        "FontBBox" => vec![Object::Integer(-600), Object::Integer(-400), 2000.into(), 1000.into()],
        "ItalicAngle" => 0, "Ascent" => 900, "Descent" => -250,
        "CapHeight" => 700, "StemV" => 0, "FontFile2" => file
    });
    doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => name,
        "FirstChar" => i64::from(first), "LastChar" => i64::from(last),
        "Widths" => widths, "FontDescriptor" => descriptor
    })
}

/// MacRoman's codes for the letters below, in order.
const ROMAN: [(u8, char); 19] = [
    (b' ', ' '),
    (b'T', 'T'),
    (b'a', 'a'),
    (b'c', 'c'),
    (b'd', 'd'),
    (b'e', 'e'),
    (b'i', 'i'),
    (b'k', 'k'),
    (b'l', 'l'),
    (b'm', 'm'),
    (b'n', 'n'),
    (b'r', 'r'),
    (b's', 's'),
    (b't', 't'),
    (0x8D, 'ç'),
    (0x9A, 'ö'),
    (0x9F, 'ü'),
    (0xD5, '\u{2019}'),
    (0xF5, 'ı'),
];
const SYMBOLIC: [(u8, char); 3] = [(0x21, 'ğ'), (0x22, 'ş'), (0x23, 'İ')];

fn document(content: &[u8], roman: Vec<u8>) -> (Document, ObjectId) {
    let mut doc = textedit::tests::with_content(content);
    let first = font(&mut doc, "AAAAAB+Face", 32, &ROMAN, roman);
    doc.get_dictionary_mut(first)
        .unwrap()
        .set("Encoding", "MacRomanEncoding");
    let second = font(
        &mut doc,
        "AAAAAC+Face",
        4,
        &SYMBOLIC,
        program(&SYMBOLIC, None),
    );
    let map = doc.add_object(Stream::new(
        Dictionary::new(),
        b"/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo <<\n  \
          /Registry (Adobe)\n  /Ordering (UCS)\n  /Supplement 0\n>> def\n\
          /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<00><FF>\n\
          endcodespacerange\n3 beginbfrange\n<21><21><011f>\n<22><22><015f>\n<23><23><0130>\n\
          endbfrange\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
            .to_vec(),
    ));
    doc.get_dictionary_mut(second)
        .unwrap()
        .set("ToUnicode", map);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    doc.get_dictionary_mut(page).unwrap().set(
        "Resources",
        dictionary! { "Font" => dictionary! { "TT1" => first, "TT2" => second } },
    );
    (doc, first)
}

/// "Türkçe ışık", a line of the first font alone and one with both.
const PAGE: &[u8] = b"q 1 0 0 -1 40 180 cm BT 12 0 0 -12 0 0 Tm /TT1 1 Tf \
    [(T) 0.2 (\x9Frk) -0.2 (\x8De) 0.2 ( ) -0.2 (\xF5) 0.2] TJ /TT2 1 Tf (\") Tj \
    /TT1 1 Tf (\xF5k) Tj ET Q \
    q 1 0 0 1 40 140 cm BT 12 0 0 12 0 0 Tm /TT1 1 Tf (kalem) Tj ET Q \
    q 1 0 0 1 40 100 cm BT 12 0 0 12 0 0 Tm /TT2 1 Tf [(#) 0.2] TJ /TT1 1 Tf (ki) Tj ET Q";

fn texts(doc: &Document) -> Vec<String> {
    textedit::scan(doc, 0)
        .unwrap()
        .runs
        .into_iter()
        .map(|run| run.text)
        .filter(|text| !text.is_empty())
        .collect()
}

fn replace(doc: &mut Document, from: &str, to: &str, font: Option<EditFont>) -> Result<(), String> {
    let page = textedit::scan(doc, 0).unwrap();
    let run = page.runs.iter().find(|run| run.text == from).unwrap();
    let change = Change {
        layout: font.map(|font| Layout::opened(run, font)),
        page: 0,
        operator: run.operator,
        revision: page.revision.clone(),
        original: from.into(),
        replacement: to.into(),
    };
    textedit::write(doc, &[change])
}

#[test]
fn both_quartz_subsets_keep_their_letters_and_combined_advance() {
    let (doc, _) = document(PAGE, program(&ROMAN, None));
    assert_eq!(texts(&doc), ["Türkçe ı", "ş", "ık", "kalem", "İ", "ki"]);
    let runs = textedit::scan(&doc, 0).unwrap().runs;
    let natural: i64 = "Türkçe ışık".chars().map(width).sum();
    let drawn = runs[..3]
        .iter()
        .map(|run| run.advance * run.matrix[0])
        .sum::<f64>();
    assert!((drawn - natural as f64 * 0.012).abs() < 0.02, "{drawn}");
}

#[test]
fn a_macroman_font_writes_the_letters_it_has_by_their_own_codes() {
    let (mut doc, first) = document(PAGE, program(&ROMAN, None));
    let before = doc.objects[&first].clone();
    replace(&mut doc, "kalem", "çı\u{2019}ü", None).unwrap();
    assert_eq!(
        texts(&doc),
        ["Türkçe ı", "ş", "ık", "çı\u{2019}ü", "İ", "ki"]
    );
    assert_eq!(doc.objects[&first], before);
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let content = doc.get_page_content(page);
    let codes: &[u8] = b"\x8D\xF5\xD5\x9F";
    assert!(content.windows(4).any(|window| window == codes));
    // A letter only the other subset has is refused, and set in the bundled
    // font where the reader allows one.
    let objects = doc.objects.clone();
    assert!(replace(&mut doc, "çı\u{2019}ü", "ağ", None).is_err());
    assert_eq!(doc.objects, objects);
    let line = "İçerik değişti, şimdi iyi";
    replace(&mut doc, "çı\u{2019}ü", line, Some(EditFont::Auto)).unwrap();
    assert_eq!(texts(&doc), ["Türkçe ı", "ş", "ık", line, "İ", "ki"]);
}

#[test]
fn a_macroman_code_is_offered_only_for_the_character_it_names() {
    // The euro is 0xDB in the Mac OS encoding and the currency sign in PDF's:
    // it is measured and stays read-only.
    let mut roman = ROMAN.to_vec();
    roman.insert(18, (0xDB, '€'));
    let content = b"BT /TT1 12 Tf 40 180 Td (kalem) Tj 0 -40 Td (ki \xDB) Tj ET";
    let (mut doc, first) = document(content, program(&roman, None));
    let widths = {
        let mut widths = vec![0; 0xF5 - 0x20 + 1];
        for (code, ch) in &roman {
            widths[usize::from(code - 0x20)] = width(*ch);
        }
        widths.into_iter().map(Object::Integer).collect::<Vec<_>>()
    };
    doc.get_dictionary_mut(first).unwrap().set("Widths", widths);
    assert_eq!(texts(&doc), ["kalem"]);
    for absent in ["€", "¤", "\u{FFFD}"] {
        assert!(
            replace(&mut doc, "kalem", absent, None).is_err(),
            "{absent}"
        );
    }
    // A program whose Unicode map gives the character another glyph is not
    // believed about it: readers differ on which map they look in.
    for (named, offered) in [('ü', true), ('ö', false)] {
        let unicode: Vec<(u16, char)> = ROMAN
            .iter()
            .map(|(_, ch)| (*ch as u16, if *ch == 'ü' { named } else { *ch }))
            .collect();
        let content = b"BT /TT1 12 Tf 40 180 Td (kalem) Tj ET";
        let (mut doc, _) = document(content, program(&ROMAN, Some(&unicode)));
        assert_eq!(replace(&mut doc, "kalem", "ü", None).is_ok(), offered);
    }
}
