//! A picture placed on a page, sent from the webview as bytes.
//!
//! A picture is up to 16 MiB of RGBA ([`signature::PICTURE_PIXELS`]), and a
//! command's arguments travel as JSON, where each byte becomes up to four
//! characters and a number in the webview's memory. So `annot_picture` takes
//! a raw body instead, laid out as:
//!
//! ```text
//! u32 little-endian   length of the JSON that follows, at most HEADER_MAX
//! JSON                { "doc", "sweep", "width", "height", "mark": NewMark }
//! the rest            width * height * 4 bytes of straight-alpha RGBA
//! ```
//!
//! A sandboxed worker decodes the source image. The webview uploads the
//! resulting pixels with the placement, checked for their count here and
//! for their limits by the model, as every other mark is.

use std::sync::Arc;

use serde::Deserialize;

use crate::docmodel::MarkKind;
use crate::edits::NewMark;
use crate::signature;

/// Per character, allow six JSON bytes for the text and nineteen for one
/// style run with two six-digit UTF-16 offsets, e.g. `[131070,131072,47],`.
/// Reserve another 4 KiB for the placement fields and author.
pub const HEADER_MAX: usize = 25 * crate::textbox::MAX_NOTE_CHARS + 4096;

/// What the JSON part says.
#[derive(Deserialize)]
struct Header {
    doc: u32,
    #[serde(default)]
    sweep: u64,
    width: u32,
    height: u32,
    mark: NewMark,
}

/// A parsed upload: the document, the gesture and the mark with its pixels.
#[derive(Debug)]
pub struct Upload {
    pub doc: u32,
    pub sweep: u64,
    pub mark: NewMark,
}

/// Reads an upload. Refuses a body whose parts do not add up, a mark that is
/// not a picture, and a JSON mark that brings pixels of its own.
pub fn parse(body: &[u8]) -> Result<Upload, String> {
    let bad = |why: String| said!("not a picture upload: {why}");
    let (length, rest) = body
        .split_first_chunk::<4>()
        .ok_or_else(|| bad(said!("too short")))?;
    let length = u32::from_le_bytes(*length) as usize;
    if length > HEADER_MAX || length > rest.len() {
        return Err(bad(said!("the header length is out of range")));
    }
    let (json, rgba) = rest.split_at(length);
    let header: Header = serde_json::from_slice(json).map_err(|e| bad(e.to_string()))?;
    if header.mark.kind != MarkKind::Picture {
        return Err(bad(said!("the mark is not a picture")));
    }
    if header.mark.image.is_some() {
        return Err(bad(said!("the pixels came twice")));
    }
    let expected = (header.width as usize)
        .checked_mul(header.height as usize)
        .and_then(|n| n.checked_mul(4));
    if expected != Some(rgba.len()) {
        return Err(bad(said!("the pixel count does not match the size")));
    }
    let mut mark = header.mark;
    mark.image = Some(Arc::new(signature::Image {
        width: header.width,
        height: header.height,
        rgba: rgba.to_vec(),
    }));
    Ok(Upload {
        doc: header.doc,
        sweep: header.sweep,
        mark,
    })
}

/// A paste has one JSON metadata block followed by the pictures' consecutive RGBA buffers.
#[derive(Deserialize)]
struct BatchHeader {
    doc: u32,
    sweep: u64,
    unit: f64,
    marks: Vec<BatchMark>,
}

#[derive(Deserialize)]
struct BatchMark {
    mark: NewMark,
    pixels: Option<[u32; 2]>,
}

pub(crate) fn paste(
    body: &[u8],
    edits: &crate::edits::Edits,
    made: String,
) -> Result<crate::edits::EditState, String> {
    let invalid = || said!("invalid clipboard mark data");
    let (length, rest) = body.split_first_chunk::<4>().ok_or_else(invalid)?;
    let (json, mut rgba) = rest
        .split_at_checked(u32::from_le_bytes(*length) as usize)
        .ok_or_else(invalid)?;
    if rgba.len() > signature::PICTURE_DOCUMENT_BYTES {
        return Err(said!(
            "the pasted pictures exceed the document's picture limit"
        ));
    }
    let batch: BatchHeader = serde_json::from_slice(json).map_err(|error| error.to_string())?;
    let mut marks = Vec::with_capacity(batch.marks.len());
    for BatchMark { mut mark, pixels } in batch.marks {
        if (mark.kind == MarkKind::Picture) != pixels.is_some() {
            return Err(invalid());
        }
        if let Some([width, height]) = pixels {
            if mark.image.is_some()
                || width > signature::PICTURE_SIDE
                || height > signature::PICTURE_SIDE
            {
                return Err(invalid());
            }
            let count = width as usize * height as usize;
            if count > signature::PICTURE_PIXELS {
                return Err(invalid());
            }
            let (image, tail) = rgba.split_at_checked(count * 4).ok_or_else(invalid)?;
            mark.image = Some(Arc::new(signature::Image {
                width,
                height,
                rgba: image.to_vec(),
            }));
            rgba = tail;
        }
        marks.push(mark);
    }
    if !rgba.is_empty() {
        return Err(invalid());
    }
    edits.paste_marks(batch.doc, marks, made, batch.sweep, batch.unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(json: &str, rgba: &[u8]) -> Vec<u8> {
        let mut out = (json.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(json.as_bytes());
        out.extend_from_slice(rgba);
        out
    }

    fn header(kind: &str, width: u32, height: u32) -> String {
        format!(
            r#"{{"doc":3,"sweep":9,"width":{width},"height":{height},
               "mark":{{"kind":"{kind}","page":1,"quads":[10,20,110,70],"strokes":[],
                        "color":[0,0,0],"author":"","note":"","width":1}}}}"#
        )
    }

    #[test]
    fn an_upload_carries_the_pixels_into_the_mark() {
        let rgba = [1, 2, 3, 255, 4, 5, 6, 0];
        let upload = parse(&body(&header("picture", 2, 1), &rgba)).unwrap();
        assert_eq!((upload.doc, upload.sweep), (3, 9));
        let image = upload.mark.image.unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.rgba, rgba);
    }

    #[test]
    fn the_longest_serialized_note_fits_the_picture_transport() {
        let mut mark: serde_json::Value = serde_json::from_str(&header("picture", 1, 1)).unwrap();
        for ch in ['漢', '\u{1}'] {
            let note = ch.to_string().repeat(crate::textbox::MAX_NOTE_CHARS);
            mark["mark"]["note"] = note.clone().into();
            let upload = parse(&body(&mark.to_string(), &[0, 0, 0, 255])).unwrap();
            assert_eq!(upload.mark.note, note.into());
        }
        let count = crate::textbox::MAX_NOTE_CHARS;
        let note = crate::comment_text::Body::Formatted {
            text: "𐐷".repeat(count),
            styles: (0..count)
                .map(|i| crate::comment_text::Style(2 * i, 2 * i + 2, 46 + (i % 2) as u8))
                .collect(),
        };
        mark["mark"]["note"] = serde_json::to_value(&note).unwrap();
        let upload = parse(&body(&mark.to_string(), &[0, 0, 0, 255])).unwrap();
        assert_eq!(upload.mark.note, note);
    }

    #[test]
    fn an_upload_whose_parts_do_not_add_up_is_refused() {
        let rgba = [1, 2, 3, 255, 4, 5, 6, 0];
        // One byte short, one byte over, and a size whose product overflows.
        assert!(parse(&body(&header("picture", 2, 1), &rgba[..7])).is_err());
        assert!(parse(&body(
            &header("picture", 2, 1),
            &[rgba.as_slice(), &[0]].concat()
        ))
        .is_err());
        assert!(parse(&body(&header("picture", u32::MAX, u32::MAX), &rgba)).is_err());
        // A header length past the body, and a body too short to hold one.
        let mut long = body(&header("picture", 2, 1), &rgba);
        let past = long.len() as u32;
        long[..4].copy_from_slice(&past.to_le_bytes());
        assert!(parse(&long).is_err());
        assert!(parse(&[1, 0]).is_err());
    }

    #[test]
    fn only_a_picture_comes_this_way_and_its_pixels_only_once() {
        let rgba = [1, 2, 3, 255];
        assert!(parse(&body(&header("picture", 1, 1), &rgba)).is_ok());
        assert!(parse(&body(&header("signature", 1, 1), &rgba)).is_err());
        let twice = header("picture", 1, 1).replace(
            r#""width":1}"#,
            r#""width":1,"image":{"width":1,"height":1,"rgba":[1,2,3,255]}}"#,
        );
        assert!(twice.contains("\"image\""));
        assert!(parse(&body(&twice, &rgba)).is_err());
    }

    #[test]
    fn a_placed_picture_is_viewed_by_its_size_and_fetched_by_its_id() {
        let edits = crate::edits::Edits::default();
        edits.open(3, 1, None);
        let page = edits.state(3).unwrap().pages[0].id;
        let rgba = [1, 2, 3, 255, 4, 5, 6, 0];
        let json = header("picture", 2, 1).replace(r#""page":1"#, &format!(r#""page":{page}"#));
        let upload = parse(&body(&json, &rgba)).unwrap();
        let made = crate::save::pdf_date(std::time::SystemTime::UNIX_EPOCH);
        let state = edits
            .annotate_in(upload.doc, upload.mark, made, upload.sweep)
            .unwrap();
        let view = &state.marks[0];
        assert_eq!(view.kind, MarkKind::Picture);
        // The size in the view, the pixels out of it.
        assert_eq!(
            view.picture,
            Some(crate::edits::PictureSize {
                width: 2,
                height: 1
            })
        );
        assert!(view.image.is_none());
        assert_eq!(edits.picture_pixels(3, view.id).unwrap().rgba, rgba);
        // Only a picture is fetched this way, and only in its own document: a
        // signature holds pixels too, and is not one.
        let signature: crate::edits::NewMark = serde_json::from_str(&format!(
            r#"{{"kind":"signature","page":{page},"quads":[10,20,110,70],"strokes":[],
                "color":[0,0,0],"author":"","note":"","width":1,
                "image":{{"width":1,"height":1,"rgba":[1,2,3,255]}}}}"#
        ))
        .unwrap();
        let made = crate::save::pdf_date(std::time::SystemTime::UNIX_EPOCH);
        let state = edits.annotate_in(3, signature, made, 0).unwrap();
        let signed = state
            .marks
            .iter()
            .find(|m| m.kind == MarkKind::Signature)
            .unwrap();
        assert!(edits.picture_pixels(3, signed.id).is_err());
        assert!(edits.picture_pixels(3, signed.id + 1).is_err());
        assert!(edits.picture_pixels(4, view.id).is_err());
    }
}
