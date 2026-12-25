//! Objects `lopdf` drops because one of their integers does not fit in `i64`.
//!
//! macOS Preview writes an empty highlight with `FLT_MAX` spelled out as a
//! 39-digit integer in its `/Rect`. `lopdf` 0.48 reads an integer as `i64`,
//! fails on that one, and drops the **whole object**: the reader is told a link
//! is missing from a document that has none, and a rewriting save leaves a
//! reference to nothing behind.
//!
//! **PDFium reads such a number as 0**, measured with `FPDFAnnot_GetRect` and
//! `FPDFAnnot_GetNumberValue` on every magnitude from `2^63` up, with either
//! sign. So 0 is what this reads too, and the page the reader sees and the
//! object graph agree. A smaller integer that `lopdf` accepts is left to it.
//!
//! The repair is made to a **copy, for parsing only**: each such number is
//! overwritten in place by `0` and spaces, so that every offset in the file stays
//! true. A caller that appends to a document or hashes it keeps using the bytes
//! it had.
//!
//! **Objects inside object streams are not recovered.** They have no offset of
//! their own, and finding the number would take decoding and rewriting the
//! stream that holds them.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;

use lopdf::xref::XrefEntry;
use lopdf::{Document, LoadOptions, ObjectId};

/// How far past an object's header its numbers are looked for. A dropped object
/// is a dictionary or an array, and this is far beyond any a producer writes.
const MAX_OBJECT: usize = 1024 * 1024;

/// [`Document::load_mem_with_options`], reading an oversized integer as 0
/// instead of losing the object that holds it.
///
/// A document in which every object loaded, which is nearly every one, costs a
/// look-up per object and nothing else. The repaired copy is parsed once, under
/// the same options, and if that fails the first answer is what comes back.
///
/// **A strict parse does not drop such an object, it refuses the file**, which
/// is why an append to it failed outright. A lenient parse then says which
/// objects to look at; the copy still has to pass the strict one, so a file
/// that is broken in any other way is refused as before.
///
/// # Errors
///
/// As [`Document::load_mem_with_options`].
pub(crate) fn load_document(bytes: &[u8], options: LoadOptions) -> lopdf::Result<Document> {
    Ok(load_noting(bytes, options)?.0)
}

/// [`load_document`], naming the objects that are there only because of the
/// repair. A redaction needs them: see [`crate::redact::take_recovered`].
///
/// # Errors
///
/// As [`load_document`].
pub(crate) fn load_noting(
    bytes: &[u8],
    options: LoadOptions,
) -> lopdf::Result<(Document, HashSet<ObjectId>)> {
    let first = Document::load_mem_with_options(bytes, options.clone());
    let patched = match &first {
        Ok(document) => patched(bytes, document),
        Err(_) if options.strict => {
            let lenient = LoadOptions {
                strict: false,
                ..options.clone()
            };
            Document::load_mem_with_options(bytes, lenient)
                .ok()
                .and_then(|document| patched(bytes, &document))
        }
        Err(_) => None,
    };
    let repaired = patched.and_then(|copy| Document::load_mem_with_options(&copy, options).ok());
    let Some(repaired) = repaired else {
        return Ok((first?, HashSet::new()));
    };
    // After a strict parse that refused the file there is nothing to compare
    // with, and no caller that redacts parses strictly.
    let recovered = first.map_or_else(
        |_| HashSet::new(),
        |first| {
            repaired
                .objects
                .keys()
                .filter(|id| !first.objects.contains_key(id))
                .copied()
                .collect()
        },
    );
    Ok((repaired, recovered))
}

/// A copy of `bytes` with the oversized integers of the objects `document` is
/// missing overwritten, or `None` when there is nothing to overwrite.
fn patched(bytes: &[u8], document: &Document) -> Option<Vec<u8>> {
    // A locked document has no objects at all, and no number would change that.
    if document.is_encrypted() {
        return None;
    }
    let in_use = || {
        document
            .reference_table
            .entries
            .iter()
            .filter_map(|(&number, entry)| match *entry {
                XrefEntry::Normal { offset, generation } => {
                    Some((offset as usize, (number, generation)))
                }
                _ => None,
            })
    };
    let mut missing: BTreeMap<usize, BTreeSet<ObjectId>> = BTreeMap::new();
    for (offset, id) in in_use().filter(|(_, id)| !document.objects.contains_key(id)) {
        missing.entry(offset).or_default().insert(id);
    }
    if missing.is_empty() {
        return None;
    }

    // Offsets count from the header, as `lopdf` counts them.
    let header = bytes.windows(5).position(|w| w == b"%PDF-").unwrap_or(0);
    let body = &bytes[header..];
    // Each object ends where the next one starts, so that a table naming
    // millions of offsets still has the file read once rather than once each.
    let offsets: BTreeSet<usize> = in_use().map(|(offset, _)| offset).collect();
    let mut numbers = Vec::new();
    for (&offset, ids) in &missing {
        let next = offsets.range(offset.saturating_add(1)..).next();
        let end = next
            .copied()
            .unwrap_or(body.len())
            .min(offset.saturating_add(MAX_OBJECT))
            .min(body.len());
        // Only an object that begins where the table says: a wrong offset could
        // point into another object's string or stream, which is not to be edited.
        let Some(start) = after_header(body, offset, end, ids) else {
            continue;
        };
        oversized(body, start..end, &mut numbers);
    }
    if numbers.is_empty() {
        return None;
    }

    let mut copy = bytes.to_vec();
    for number in numbers {
        let token = &mut copy[header + number.start..header + number.end];
        token.fill(b' ');
        token[0] = b'0';
    }
    Some(copy)
}

/// Where the content of the object at `offset` begins, if its `N G obj` header
/// is there and names one of `ids`.
fn after_header(
    bytes: &[u8],
    offset: usize,
    end: usize,
    ids: &BTreeSet<ObjectId>,
) -> Option<usize> {
    let mut at = offset;
    let mut word = || {
        while at < end && is_space(bytes[at]) {
            at += 1;
        }
        let from = at;
        while at < end && is_regular(bytes[at]) {
            at += 1;
        }
        Some((bytes.get(from..at)?, at))
    };
    let number = std::str::from_utf8(word()?.0).ok()?.parse().ok()?;
    let generation = std::str::from_utf8(word()?.0).ok()?.parse().ok()?;
    let (keyword, after) = word()?;
    (keyword == b"obj" && ids.contains(&(number, generation))).then_some(after)
}

/// Adds to `found` the integers in `range` that do not fit in `i64`, stopping at
/// `endobj` or `stream`. Strings, names and comments are stepped over.
fn oversized(bytes: &[u8], range: Range<usize>, found: &mut Vec<Range<usize>>) {
    let end = range.end.min(bytes.len());
    let mut at = range.start;
    while at < end {
        match bytes[at] {
            b'%' => {
                while at < end && !matches!(bytes[at], b'\r' | b'\n') {
                    at += 1;
                }
            }
            b'(' => {
                let mut depth = 0usize;
                while at < end {
                    match bytes[at] {
                        b'\\' => at += 1,
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    at += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            b'<' if bytes.get(at + 1) == Some(&b'<') => at += 2,
            b'<' => {
                while at < end && bytes[at] != b'>' {
                    at += 1;
                }
            }
            b'/' => {
                at += 1;
                while at < end && is_regular(bytes[at]) {
                    at += 1;
                }
            }
            byte if !is_regular(byte) => at += 1,
            _ => {
                let from = at;
                while at < end && is_regular(bytes[at]) {
                    at += 1;
                }
                // A word the bound cut in two is not the number it looks like.
                if at == end && bytes.get(at).copied().is_some_and(is_regular) {
                    return;
                }
                match &bytes[from..at] {
                    b"endobj" | b"stream" => return,
                    word if is_oversized(word) => found.push(from..at),
                    _ => {}
                }
            }
        }
    }
}

/// Whether `word` is an integer, a sign and digits alone, too large for `i64`.
fn is_oversized(word: &[u8]) -> bool {
    let digits = match word.first() {
        Some(b'+' | b'-') => &word[1..],
        _ => word,
    };
    !digits.is_empty()
        && digits.iter().all(u8::is_ascii_digit)
        && std::str::from_utf8(word).is_ok_and(|word| word.parse::<i64>().is_err())
}

/// The white-space characters of PDF 32000-1 table 1.
fn is_space(byte: u8) -> bool {
    matches!(byte, 0 | b'\t' | b'\n' | 12 | b'\r' | b' ')
}

/// Neither white space nor a delimiter (table 2).
fn is_regular(byte: u8) -> bool {
    !is_space(byte) && !b"()<>[]{}/%".contains(&byte)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use lopdf::Object;

    /// `FLT_MAX` as Preview spells it.
    pub(crate) const HUGE: &str = "340282346638528859811704183484516925440";

    /// A one-page document whose page lists object 4, written byte for byte, and
    /// the cross-reference table that finds it.
    pub(crate) fn document(annotation: &str) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [4 0 R] >>",
            annotation,
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut table = String::from("xref\n0 5\n0000000000 65535 f \n");
        for (at, object) in objects.iter().enumerate() {
            table.push_str(&format!("{:010} 00000 n \n", bytes.len()));
            bytes.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", at + 1).as_bytes());
        }
        let start = bytes.len();
        bytes.extend_from_slice(
            format!("{table}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n")
                .as_bytes(),
        );
        bytes
    }

    /// The empty highlight this module exists for.
    pub(crate) fn empty_highlight() -> Vec<u8> {
        document(&format!(
            "<< /Type /Annot /Subtype /Highlight /QuadPoints [ ] /Rect [ 0 0 {HUGE}\n{HUGE} ] \
             /T (Jane Example) /F 4 >>"
        ))
    }

    fn annotation(document: &Document) -> &lopdf::Dictionary {
        document
            .get_dictionary((4, 0))
            .expect("the annotation loaded")
    }

    #[test]
    fn an_oversized_integer_reads_as_zero_and_the_object_stays() {
        let bytes = empty_highlight();
        // The control: without the repair `lopdf` has no such object.
        let plain = Document::load_mem(&bytes).expect("parses");
        assert!(plain.get_object((4, 0)).is_err());

        let loaded = crate::encoding::load(&bytes, None).expect("parses");
        let rect = annotation(&loaded).get(b"Rect").and_then(Object::as_array);
        assert_eq!(rect.expect("a rect"), &vec![Object::Integer(0); 4]);

        let links = crate::links::scan(&bytes, 1, None).expect("links");
        assert!(!links.limits.any(), "{:?}", links.limits);
        assert!(links.items.is_empty());

        let comments = crate::annots::scan(&bytes, 1, None).expect("comments");
        assert_eq!(comments.limits.unreadable, 0);
        assert_eq!(comments.items.len(), 1);
        let [left, top, right, bottom] = comments.items[0].rect;
        assert_eq!((left, top), (right, bottom), "no area to click");
        assert!(comments.items[0].quads.is_empty());
    }

    #[test]
    fn a_strict_parse_is_repaired_and_stays_strict() {
        let strict = || LoadOptions {
            strict: true,
            ..Default::default()
        };
        let bytes = empty_highlight();
        assert!(Document::load_mem_with_options(&bytes, strict()).is_err());
        let loaded = load_document(&bytes, strict()).expect("parses");
        assert!(loaded.get_object((4, 0)).is_ok());

        let broken = document(&format!("<< /Rect [ {HUGE} ] ]]] >>"));
        assert!(load_document(&broken, strict()).is_err());
    }

    #[test]
    fn a_link_with_an_oversized_integer_is_found() {
        let bytes = document(&format!(
            "<< /Type /Annot /Subtype /Link /Rect [ 10 10 100 30 ] /Extra -{HUGE} \
             /A << /S /URI /URI (https://example.com/) >> >>"
        ));
        let links = crate::links::scan(&bytes, 1, None).expect("links");
        assert!(!links.limits.any(), "{:?}", links.limits);
        assert_eq!(links.items.len(), 1);
    }

    #[test]
    fn digits_in_strings_names_and_comments_are_left_alone() {
        let literal = format!("a \\) (nested {HUGE}) \\( {HUGE}");
        let bytes = document(&format!(
            "<< /Type /Annot /Subtype /Text % {HUGE} )\n\
             /Contents ({literal}) /Hex <{HUGE}0> /N{HUGE} {HUGE}.5 /Wide {HUGE} \
             /Rect [ 1 2 3 9223372036854775807 ] >>"
        ));
        let loaded = Document::load_mem(&bytes).expect("parses");
        let copy = patched(&bytes, &loaded).expect("one number to repair");
        assert_eq!(copy.len(), bytes.len());
        let changed: Vec<usize> = (0..bytes.len())
            .filter(|&at| copy[at] != bytes[at])
            .collect();
        let wide = bytes
            .windows(6)
            .position(|w| w == b"/Wide ")
            .expect("the key")
            + 6;
        assert_eq!(changed, (wide..wide + HUGE.len()).collect::<Vec<_>>());

        let repaired = crate::encoding::load(&bytes, None).expect("parses");
        let annot = annotation(&repaired);
        assert_eq!(annot.get(b"Wide").unwrap(), &Object::Integer(0));
        let text = annot.get(b"Contents").and_then(Object::as_str).unwrap();
        assert_eq!(text, format!("a ) (nested {HUGE}) ( {HUGE}").as_bytes());
    }

    #[test]
    fn an_object_broken_for_another_reason_stays_unreadable() {
        for broken in [
            "<< /Type /Annot /Subtype /Highlight ]]] >>".to_string(),
            format!("<< /Type /Annot /Subtype /Highlight /Rect [ {HUGE} ] ]]] >>"),
        ] {
            let bytes = document(&broken);
            let comments = crate::annots::scan(&bytes, 1, None).expect("comments");
            assert_eq!(comments.limits.unreadable, 1, "{broken}");
            let links = crate::links::scan(&bytes, 1, None).expect("links");
            assert_eq!(links.limits.unreadable, 1, "{broken}");
        }
    }

    #[test]
    fn hostile_offsets_and_unfinished_objects_do_not_panic() {
        let ids = BTreeSet::from([(4, 0)]);
        for bytes in [
            &b""[..],
            b"4 0 obj",
            b"4 0 obj << /A (unterminated \\",
            b"4 0 obj <12",
            b"4 0 obj % comment",
            b"4 0 obj /",
        ] {
            for offset in [0, bytes.len(), bytes.len() + 7, usize::MAX] {
                let end = bytes.len();
                if let Some(start) = after_header(bytes, offset, end, &ids) {
                    oversized(bytes, start..end, &mut Vec::new());
                }
            }
        }
        // No `endobj`, an unterminated string, and offsets that lead nowhere.
        let whole = empty_highlight();
        let cut = whole.windows(6).rposition(|w| w == b"endobj").unwrap();
        let mut unterminated = document(&format!("<< /Rect [ {HUGE} ] /T (open >>"));
        unterminated.truncate(unterminated.len() - 1);
        for bytes in [&whole[..cut], &unterminated[..]] {
            let _ = load_document(bytes, LoadOptions::default());
        }
        let mut loaded = Document::load_mem(&whole).expect("parses");
        for offset in [u32::MAX, whole.len() as u32, 3] {
            loaded.reference_table.entries.insert(
                4,
                XrefEntry::Normal {
                    offset,
                    generation: 0,
                },
            );
            assert!(patched(&whole, &loaded).is_none(), "{offset}");
        }
    }

    #[test]
    fn a_number_the_bound_cuts_in_two_is_not_patched() {
        let bytes = format!("[ {HUGE}.5 ]");
        let mut found = Vec::new();
        oversized(bytes.as_bytes(), 0..2 + HUGE.len(), &mut found);
        assert!(found.is_empty());
    }
}
