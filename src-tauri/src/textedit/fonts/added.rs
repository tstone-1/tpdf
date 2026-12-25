//! The bundled Noto fonts for text tpdf adds to a page rather than edits:
//! page numbers and watermarks (`addedtext.rs`) whose characters Helvetica
//! with `/WinAnsiEncoding` cannot draw.
//!
//! The same writer the text editor embeds a fallback font with
//! ([`fallback::Font`]): a Type0 font, `/Identity-H`, a `/ToUnicode` map so the
//! words extract as they were typed, and the program always a subset.
//!
//! **The font is chosen per character, not per line.** Noto Sans has Latin,
//! Greek and Cyrillic and no ideographs; Noto Sans CJK SC has the ideographs
//! and lacks accented Greek (`ά`, `ί`), so `Σελίδα 1 · 第1页` fits neither
//! alone. Each character is set in Noto Sans when it has a glyph there and in
//! the CJK font otherwise, and a line switches font where its characters do.
//! Neither font shapes text, and neither has Arabic, Hebrew, the Indic scripts
//! or Thai, so text in those is refused by [`AddedFont::check_writable`] rather than
//! drawn as the wrong glyphs.

use lopdf::{Document, ObjectId};
use ttf_parser::Face;

use super::fallback::{self, Font};
use super::Metrics;

/// Noto Sans, then Noto Sans CJK SC: `fallback::data`'s styles 0 and 4, in
/// the order a character is offered to them.
const STYLES: [u8; 2] = [0, 4];

/// One part of a line: the font it is set in, an index into [`STYLES`], and
/// its codes as the hex string a `Tj` shows.
pub(crate) struct Piece {
    pub(crate) font: usize,
    pub(crate) hex: String,
}

/// One subset per bundled font a write needs, each holding the characters
/// set in it.
pub(crate) struct AddedFont {
    parts: [Option<(Font, Metrics)>; 2],
}

/// The faces of [`STYLES`], parsed.
fn faces() -> Result<[Face<'static>; 2], String> {
    Ok([
        super::face(fallback::data(STYLES[0]), false)?,
        super::face(fallback::data(STYLES[1]), false)?,
    ])
}

fn has(face: &Face<'_>, ch: char) -> bool {
    face.glyph_index(ch).is_some_and(|g| g.0 != 0)
}

/// Which of [`STYLES`] sets `ch`, if either has it.
fn font_for(faces: &[Face<'_>; 2], ch: char) -> Option<usize> {
    faces.iter().position(|face| has(face, ch))
}

/// Horizontal advance and painted bounds in ems, measured from the baseline.
pub(crate) type GlyphMetrics = (f64, Option<[f64; 4]>);

/// The bundled faces' advances, for breaking lines before any subset is made.
pub(crate) struct Ruler([Face<'static>; 2]);

impl Ruler {
    pub(crate) fn new() -> Result<Self, String> {
        Ok(Self(faces()?))
    }

    /// A character's advance in thousandths of an em, in the face that sets it.
    pub(crate) fn advance(&self, ch: char) -> Option<f64> {
        let face = &self.0[font_for(&self.0, ch)?];
        let advance = face.glyph_hor_advance(face.glyph_index(ch)?)?;
        Some(f64::from(advance) * 1000. / f64::from(face.units_per_em()))
    }
}

impl AddedFont {
    /// Each glyph's advance and ink bounds relative to its baseline, in ems.
    pub(crate) fn glyph_metrics(&self, text: &str) -> Result<Vec<GlyphMetrics>, String> {
        let faces = faces()?;
        text.chars()
            .map(|ch| {
                let at =
                    font_for(&faces, ch).ok_or_else(|| said!("a character no bundled font has"))?;
                let face = &faces[at];
                let glyph = face
                    .glyph_index(ch)
                    .ok_or_else(|| said!("a character no bundled font has"))?;
                let em = f64::from(face.units_per_em());
                let bounds = face
                    .glyph_bounding_box(glyph)
                    .map(|b| [b.x_min, b.y_min, b.x_max, b.y_max].map(|v| f64::from(v) / em));
                let (_, metrics) = self.parts[at].as_ref().ok_or_else(|| {
                    said!("a line's character is in no subset made for the write")
                })?;
                let advance = metrics
                    .spaced_layout(ch.encode_utf8(&mut [0; 4]), 1., 0., 0.)?
                    .0;
                Ok((advance, bounds))
            })
            .collect()
    }

    /// The subsets holding every character of `texts`.
    ///
    /// # Errors
    ///
    /// A character neither bundled font has, more distinct characters than the
    /// editor takes, or a subset that does not read back.
    pub(crate) fn for_texts(texts: &[&str]) -> Result<AddedFont, String> {
        let faces = faces()?;
        let mut chars: [String; 2] = [String::new(), String::new()];
        for ch in texts.iter().flat_map(|text| text.chars()) {
            let at = font_for(&faces, ch).ok_or_else(|| {
                said!(
                    "no bundled font has a glyph for U+{code:04X}",
                    code = u32::from(ch)
                )
            })?;
            if !chars[at].contains(ch) {
                chars[at].push(ch);
            }
        }
        let mut parts = [None, None];
        for (at, wanted) in chars.iter().enumerate() {
            if !wanted.is_empty() {
                parts[at] = Some(Font::subset(STYLES[at], wanted)?);
            }
        }
        Ok(AddedFont { parts })
    }

    /// `text` as pieces, one per change of font.
    ///
    /// # Errors
    ///
    /// A character the subsets were not made with.
    pub(crate) fn pieces(&self, text: &str) -> Result<Vec<Piece>, String> {
        let faces = faces()?;
        let mut runs: Vec<(usize, String)> = Vec::new();
        for ch in text.chars() {
            let at =
                font_for(&faces, ch).ok_or_else(|| said!("a character no bundled font has"))?;
            match runs.last_mut() {
                Some((font, run)) if *font == at => run.push(ch),
                _ => runs.push((at, ch.to_string())),
            }
        }
        runs.into_iter()
            .map(|(font, run)| {
                let (_, metrics) = self.parts[font].as_ref().ok_or_else(|| {
                    said!("a line's character is in no subset made for the write")
                })?;
                let hex = crate::encoding::hex_upper(&metrics.encode(&run)?);
                Ok(Piece { font, hex })
            })
            .collect()
    }

    /// The width of `text` set at `size` points, in points.
    ///
    /// # Errors
    ///
    /// A character the subsets were not made with.
    #[cfg(test)]
    pub(crate) fn advance(&self, text: &str, size: f64) -> Result<f64, String> {
        let faces = faces()?;
        let mut width = 0.0;
        for ch in text.chars() {
            let at =
                font_for(&faces, ch).ok_or_else(|| said!("a character no bundled font has"))?;
            let (_, metrics) = self.parts[at]
                .as_ref()
                .ok_or_else(|| said!("a line's character is in no subset made for the write"))?;
            width += metrics
                .spaced_layout(ch.encode_utf8(&mut [0; 4]), size, 0.0, 0.0)?
                .0;
        }
        Ok(width)
    }

    /// Adds each subset to `doc` and returns its font dictionary, by the
    /// index [`Piece::font`] uses; `None` for a font no text is set in.
    ///
    /// # Errors
    ///
    /// A font program that does not read back.
    pub(crate) fn install(&self, doc: &mut Document) -> Result<[Option<ObjectId>; 2], String> {
        let mut programs = fallback::Programs::new();
        let mut ids = [None, None];
        for (at, part) in self.parts.iter().enumerate() {
            if let Some((font, _)) = part {
                ids[at] = Some(font.install(doc, &mut programs)?);
            }
        }
        Ok(ids)
    }

    /// Use the same glyph validation as the subset writer, before accepting the line.
    pub(crate) fn check_writable(text: &str) -> Result<(), String> {
        let faces = faces()?;
        for ch in text.chars().collect::<std::collections::BTreeSet<_>>() {
            let Some(at) = font_for(&faces, ch) else {
                return Err(said!(
                    "the text {text:?} has characters tpdf has no font for: it writes Latin, Greek, \
                     Cyrillic, Chinese, Japanese and Korean, and not scripts that join or reorder \
                     their letters, such as Arabic, Hebrew, Hindi or Thai"
                ));
            };
            Font::measure(&faces[at], STYLES[at], ch.encode_utf8(&mut [0; 4]), false).map_err(
                |_| {
                    said!(
                        "the bundled font cannot write U+{code:04X}",
                        code = u32::from(ch)
                    )
                },
            )?;
        }
        Ok(())
    }

    /// Use the capital height and descent of the face setting this line's
    /// capitals. Other lines may independently require another subset.
    pub(crate) fn vertical_metrics(&self, text: &str) -> Result<(f64, f64), String> {
        let faces = faces()?;
        let sans = self.parts[0].is_some() && text.chars().any(|ch| has(&faces[0], ch));
        let face = &faces[usize::from(!sans)];
        let em = f64::from(face.units_per_em());
        Ok((
            face.capital_height()
                .map_or(0.714, |height| f64::from(height) / em),
            -f64::from(face.descender()) / em,
        ))
    }
}
