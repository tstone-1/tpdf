//! Worker-only validation of embedded TrueType, CFF (simple and CID-keyed), Type 1
//! and Type3 fonts. No font bytes are exported, substituted, repaired or extended.
//! PDF widths control positioning.

use super::{dictionary, filters, number};
use lopdf::{Dictionary, Document, Object};
use std::collections::BTreeMap;
use ttf_parser::{Face, GlyphId, PlatformId, Tag};

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
pub(super) mod ink_tests;

#[cfg(test)]
mod quartz_tests;

#[cfg(test)]
mod winansi_tests;

#[cfg(test)]
mod unembedded_tests;

mod cff;
mod composite;
mod ligatures;
mod mapping;
mod outlines;
mod standard;
pub(crate) use standard::HELVETICA_INK;
mod type1;
mod type3;
mod unicode;
pub(super) use composite::embedded as composite;
pub(super) use composite::read_only as composite_read_only;
pub(super) use type3::embedded as type3;

pub(super) fn type1(doc: &Document, font: &Dictionary) -> Result<Metrics, String> {
    let descriptor = dictionary(
        doc,
        font.get(b"FontDescriptor")
            .map_err(|_| said!("invalid Type1 font descriptor"))?,
    )?;
    // PDF Type1 is a font dictionary subtype, not the embedded program format.
    // ISO 32000-1 Table 126 distinguishes FontFile (PostScript) from Type1C in
    // FontFile3 (CFF). Diagnose the declared carrier without decoding its bytes.
    let mut carriers = [b"FontFile".as_slice(), b"FontFile2", b"FontFile3"]
        .into_iter()
        .filter(|key| descriptor.has(key));
    let Some(carrier) = carriers.next() else {
        return unembedded(doc, font);
    };
    if carriers.next().is_some() {
        return Err(said!("Type1 font has conflicting embedded font programs"));
    }
    let program = crate::encoding::resolve(
        doc,
        descriptor
            .get(carrier)
            .map_err(|_| said!("invalid embedded program in Type1 font"))?,
    )
    .as_stream()
    .map_err(|_| said!("invalid embedded program in Type1 font"))?;
    match carrier {
        b"FontFile" => return type1::embedded(doc, font),
        b"FontFile2" => return Err(said!("FontFile2 is not supported in Type1 fonts")),
        _ => {}
    }
    // A nonsymbolic font with a PDF encoding keeps the WinAnsi CFF path; a
    // symbolic one, or one on its program's built-in encoding (xdvipdfmx's TeX
    // math fonts), is read by glyph name like an embedded Type 1 program.
    let symbolic = descriptor
        .get(b"Flags")
        .and_then(Object::as_i64)
        .is_ok_and(|flags| flags & 4 != 0);
    match program.dict.get(b"Subtype").and_then(Object::as_name).ok() {
        Some(b"Type1C") if symbolic || !font.has(b"Encoding") => type1::compact(doc, font),
        // A glyph name outside that path's Latin set refuses nothing but the
        // path: the same font read by glyph name keeps the letter read-only
        // and its Latin text editable. Only a font the WinAnsi path refused
        // takes this route, so no verdict it gave changes.
        Some(b"Type1C") => match cff::embedded(doc, font) {
            Err(error) if error == cff::unnamed() => type1::compact(doc, font),
            result => result,
        },
        Some(b"OpenType") => Err(said!(
            "OpenType programs in Type1 fonts are not editable yet"
        )),
        _ => Err(said!("unsupported embedded program subtype in Type1 font")),
    }
}

enum Codes {
    Single(Box<[Option<u8>; 256]>),
    Double(std::collections::BTreeMap<u16, u8>),
    // Two-byte codes of a composite font kept for measuring only: every code
    // is opaque (`composite::read_only`).
    Opaque(Box<OpaqueCids>),
}

/// The advances of a composite font whose text stays read-only, in
/// thousandths of an em: its `/W` entries, `/DW` for every other CID, and the
/// horizontal extent of its `FontBBox`, which bounds every glyph it draws.
pub(super) struct OpaqueCids {
    default: f64,
    widths: std::collections::BTreeMap<u16, f64>,
    left: f64,
    right: f64,
}

impl OpaqueCids {
    fn glyph(&self, code: u16) -> Opaque {
        let width = self.widths.get(&code).copied().unwrap_or(self.default);
        Opaque {
            width,
            overhang: [self.left.min(0.), (self.right - width).max(0.)],
        }
    }
}

pub(super) fn gap_spaces() -> String {
    said!("This font shows spaces as gaps between words; use single spaces between words")
}
#[cfg(test)]
pub(super) const GAP_SPACES: &str =
    "This font shows spaces as gaps between words; use single spaces between words";

// Read-only text marks each opaque glyph with this character. The writable
// repertoire never contains it, so it cannot collide with offered text.
pub(super) const OPAQUE: char = '\u{FFFD}';

#[derive(Clone, Copy)]
pub(super) struct Opaque {
    // Advance and excursions beyond it, in thousandths of an em.
    pub width: f64,
    pub overhang: [f64; 2],
}

pub(super) struct Metrics {
    /// A glyph decoded as a space has ink (or its outline is unavailable).
    pub(super) painted_space: bool,
    unicode: Option<unicode::Metrics>,
    // Union of all offered glyphs, in thousandths of an em, including baseline.
    // Any width-fitting replacement is therefore covered by the same envelope.
    pub(super) vertical_bounds: Option<[f64; 2]>,
    widths: Box<[Option<f64>; 256]>,
    // Measured excursions beyond each advance, in thousandths of an em.
    // Embedded outlines or the individual standard-font AFM boxes supply them.
    horizontal_overhangs: Option<Box<[[f64; 2]; 256]>>,
    // Single-byte codes whose glyph is validated (advance and ink) but whose
    // text the editor cannot write: math symbols, letters outside Latin-1.
    // They measure source text so that a run using them stays read-only with
    // its ink reserved, instead of refusing the page. Never used to encode.
    opaque: Option<Box<[Option<Opaque>; 256]>>,
    // PDF codes to metric slots. Each font path validates its offered repertoire.
    // None: each code is its own Latin-1 slot (`decode_text`).
    codes: Option<Codes>,
    // The program's embedding rights forbid editing with it (`restricts`). Its
    // text is still read and measured, so a run in it can be replaced, but no
    // new text is ever encoded in it: `encode` refuses, and an automatic
    // layout sets the replacement in the bundled Noto instead.
    restricted: bool,
}

/// The message for a font whose embedding rights forbid editing with it.
pub(super) fn forbidden() -> String {
    said!("embedded font does not permit this editable use")
}

/// The message for a character the font encodes but its subset cannot draw.
pub(super) fn missing_glyph() -> String {
    said!("the font has no validated glyph for this character")
}

/// Whether OS/2 `fsType` rights, or a Type 1 or CFF program's `FSType`, forbid
/// editing with the font: anything beyond the editable-embedding bit (0x8) and
/// the no-subsetting bit (0x100), which a preserved document font never needs.
pub(super) fn restricts(rights: i64) -> bool {
    rights & !0x108 != 0
}

pub(super) mod added;
pub(super) mod fallback;
mod fallback_subset;
pub(super) mod installed;

impl Metrics {
    /// The same metrics, marked as a font no new text may be encoded in when
    /// `restricted`.
    pub(super) fn restricted(mut self, restricted: bool) -> Self {
        self.restricted = restricted;
        self
    }

    /// Whether the font's embedding rights forbid encoding new text in it.
    pub(super) fn is_restricted(&self) -> bool {
        self.restricted
    }

    /// Every character the font offers with a nonzero PDF width, and that
    /// width in thousandths of an em: what an installed copy of the same font
    /// must agree with (`installed::accept`). Ligature slots name no single
    /// character and are left out; so are opaque glyphs, which name none.
    pub(super) fn declared(&self) -> Vec<(char, f64)> {
        let mut declared = match &self.unicode {
            Some(metrics) => metrics.declared(),
            None => self
                .widths
                .iter()
                .enumerate()
                .filter_map(|(slot, width)| {
                    let slot = u8::try_from(slot).ok()?;
                    let width = (*width)?;
                    ligatures::text(slot)
                        .is_none()
                        .then(|| (super::slot_character(slot), width))
                })
                .collect(),
        };
        declared.retain(|(_, width)| *width > 0.);
        declared
    }

    fn text_slots(&self, text: &str) -> Result<Vec<u8>, String> {
        let bytes = super::encode_text(text)?;
        if !ligatures::GLYPHS
            .iter()
            .any(|(_, _, slot)| self.widths[*slot as usize].is_some())
        {
            return Ok(bytes);
        }
        ligatures::encode(bytes.len(), |range| {
            let slot = match &bytes[range] {
                [byte] => *byte,
                sequence => {
                    ligatures::GLYPHS
                        .iter()
                        .find(|(_, text, _)| text.as_bytes() == sequence)?
                        .2
                }
            };
            self.widths[usize::from(slot)].map(|_| slot)
        })
        .map_err(|_| missing_glyph())
    }

    pub(super) fn helvetica() -> Self {
        let mut widths = Box::new([None; 256]);
        for byte in (32..=126).chain(160..=255) {
            widths[byte as usize] = Some(crate::textbox::advance(
                &char::from(byte).to_string(),
                1000.,
            ));
        }
        Self {
            restricted: false,
            opaque: None,
            painted_space: false,
            unicode: None,
            vertical_bounds: None,
            widths,
            horizontal_overhangs: None,
            codes: None,
        }
    }

    // Unembedded nonsymbolic Helvetica without Encoding uses Adobe's default,
    // not WinAnsi: ISO 32000-1, 9.6.6 and Annex D.1. A name literally called
    // StandardEncoding is not a predefined PDF encoding and stays refused.
    // Only characters in our existing printable Latin-1 domain are offered.
    #[cfg(test)]
    pub(super) fn helvetica_default() -> Self {
        Self::helvetica().standard_encoding()
    }

    /// One of the twelve Latin standard fonts (ISO 32000-1 9.6.2.2), measured
    /// by Adobe's metrics over the same printable WinAnsi codes as Helvetica.
    /// Every reader is required to have the font. It has no outlines here, so
    /// read-only text in it reserves the font's FontBBox (`standard_box`).
    pub(super) fn standard(base: &[u8]) -> Option<Self> {
        let index = standard::FONTS.iter().position(|(name, _)| *name == base)?;
        let (_, table) = &standard::FONTS[index];
        let mut metrics = Self::helvetica();
        for (slot, width) in (32..=126).chain(160..=255).zip(table) {
            metrics.widths[slot] = Some(f64::from(*width));
        }
        let mut overhangs = Box::new([[0.; 2]; 256]);
        for &(code, left, right) in standard::OVERHANGS[index] {
            overhangs[usize::from(code)] = [f64::from(left), f64::from(right)];
        }
        metrics.horizontal_overhangs = Some(overhangs);
        Some(metrics)
    }

    /// The FontBBox of a Latin standard font, in 1/1000 em. It bounds every
    /// glyph a reader draws for the font, so it stands in for the outlines
    /// this font has none of when its text has to be kept read-only.
    pub(super) fn standard_box(base: &[u8]) -> Option<[f64; 4]> {
        let (_, bounds) = standard::BOXES.iter().find(|(name, _)| *name == base)?;
        Some(bounds.map(f64::from))
    }

    // The same default encoding for every Latin standard font: its built-in
    // encoding is StandardEncoding.
    pub(super) fn standard_encoding(self) -> Self {
        let mut codes = Box::new([None; 256]);
        for code in 32..=126 {
            // These codes mean curly quotes, outside the supported domain.
            if !matches!(code, 39 | 96) {
                codes[code as usize] = Some(code);
            }
        }
        for (code, ch) in [
            (161, 161),
            (162, 162),
            (163, 163),
            (165, 165),
            (167, 167),
            (168, 164),
            (169, 39),
            (171, 171),
            (180, 183),
            (182, 182),
            (187, 187),
            (191, 191),
            (193, 96),
            (194, 180),
            (197, 175),
            (200, 168),
            (203, 184),
            (225, 198),
            (227, 170),
            (233, 216),
            (235, 186),
            (241, 230),
            (249, 248),
            (251, 223),
        ] {
            codes[code] = Some(ch);
        }
        let mut metrics = self;
        for (ch, width) in metrics.widths.iter_mut().enumerate() {
            if !codes.contains(&Some(ch as u8)) {
                *width = None;
            }
        }
        metrics.codes = Some(Codes::Single(codes));
        metrics
    }

    pub(super) fn decode(&self, bytes: &[u8]) -> Result<String, String> {
        if let Some(metrics) = &self.unicode {
            return metrics.source(bytes, 1., 0., 0.).map(|(text, _, _)| text);
        }
        let Some(codes) = &self.codes else {
            return super::decode_text(bytes);
        };
        if let Codes::Opaque(_) = codes {
            if bytes.len() % 2 != 0 || bytes.len() / 2 > super::MAX_TEXT {
                return Err(said!("invalid or oversized two-byte text"));
            }
            return Ok(std::iter::repeat_n(OPAQUE, bytes.len() / 2).collect());
        }
        if let Codes::Double(codes) = codes {
            if bytes.len() % 2 != 0 || bytes.len() / 2 > super::MAX_TEXT {
                return Err(said!("invalid or oversized two-byte text"));
            }
            let mut text = String::new();
            let mut characters = 0;
            for pair in bytes.chunks_exact(2) {
                let slot = *codes
                    .get(&u16::from_be_bytes([pair[0], pair[1]]))
                    .ok_or_else(|| said!("text contains an unmapped font code"))?;
                if let Some(sequence) = ligatures::text(slot) {
                    text.push_str(sequence);
                    characters += sequence.len();
                } else {
                    text.push(super::slot_character(slot));
                    characters += 1;
                }
                if characters > super::MAX_TEXT {
                    return Err(said!("expanded two-byte text exceeds its limit"));
                }
            }
            return Ok(text);
        }
        let Codes::Single(codes) = codes else {
            unreachable!()
        };
        if bytes.len() > super::MAX_TEXT {
            return Err(said!("mapped text exceeds its limit"));
        }
        let mut text = String::new();
        let mut characters = 0;
        for &code in bytes {
            let Some(slot) = codes[code as usize] else {
                if self.opaque(code).is_none() {
                    return Err(said!("text contains an unmapped font code"));
                }
                text.push(OPAQUE);
                characters += 1;
                continue;
            };
            if let Some(sequence) = ligatures::text(slot) {
                text.push_str(sequence);
                characters += sequence.len();
            } else {
                text.push(super::slot_character(slot));
                characters += 1;
            }
            if characters > super::MAX_TEXT {
                return Err(said!("expanded text exceeds its limit"));
            }
        }
        Ok(text)
    }

    /// The same metrics, writing each text that several glyphs share with the
    /// one glyph `shown`, a run's own codes, uses for it.
    pub(super) fn preferring(mut self, shown: &[u8]) -> Self {
        if let Some(unicode) = &mut self.unicode {
            unicode.prefer(shown);
        }
        self
    }

    /// Bytes per character code in a shown string.
    pub(super) fn code_len(&self) -> usize {
        match (&self.unicode, &self.codes) {
            (Some(metrics), _) => metrics.code_len(),
            (None, Some(Codes::Double(_) | Codes::Opaque(_))) => 2,
            _ => 1,
        }
    }

    /// Whether a space can be written as a glyph. TeX fonts and some subsets
    /// have none; their producers show word gaps as TJ displacements instead.
    pub(super) fn writes_space(&self) -> bool {
        // A legacy code map can still include a space whose PDF width is
        // zero or whose glyph was never validated. Unicode maps include only
        // offered glyphs in their encoder.
        if self.unicode.is_none() && self.width(b' ').is_err() {
            return false;
        }
        self.codes_for(" ").is_ok()
    }

    /// The TJ items that show `text`: one string, or, in a font that cannot
    /// write a space, its words separated by displacements of `gap` thousandths
    /// of an em. A leading, trailing or repeated space has no word to separate
    /// and is refused rather than written as an invisible shift.
    pub(super) fn items(&self, text: &str, gap: f64) -> Result<Vec<lopdf::Object>, String> {
        if !text.contains(' ') || self.writes_space() {
            return Ok(vec![lopdf::Object::string_literal(self.encode(text)?)]);
        }
        let mut items = Vec::new();
        for (index, word) in text.split(' ').enumerate() {
            if word.is_empty() {
                return Err(gap_spaces());
            }
            if index > 0 {
                items.push(lopdf::Object::from(-gap as f32));
            }
            items.push(lopdf::Object::string_literal(self.encode(word)?));
        }
        Ok(items)
    }

    /// Ignore a trailing advance only when the space itself cannot paint.
    pub(super) fn measured_text<'a>(&self, text: &'a str) -> &'a str {
        if self.painted_space && self.writes_space() {
            text
        } else {
            text.trim_end_matches(' ')
        }
    }

    /// Advance and ink of `text` as `items` shows it, in text space units.
    pub(super) fn gapped_layout(
        &self,
        text: &str,
        size: f64,
        spacing: f64,
        word_spacing: f64,
        gap: f64,
    ) -> Result<(f64, [f64; 2]), String> {
        if !text.contains(' ') || self.writes_space() {
            return self.spaced_layout(text, size, spacing, word_spacing);
        }
        let shift = gap * size / 1000.;
        let mut cursor = 0.;
        let mut bounds = [0_f64; 2];
        for (index, word) in text.split(' ').enumerate() {
            if word.is_empty() {
                return Err(gap_spaces());
            }
            if index > 0 {
                cursor += shift;
            }
            let (advance, [left, right]) = self.spaced_layout(word, size, spacing, word_spacing)?;
            if index == 0 {
                bounds = [left, right];
            } else {
                bounds = [bounds[0].min(cursor + left), bounds[1].max(cursor + right)];
            }
            cursor += advance;
        }
        Ok((cursor, bounds))
    }

    pub(super) fn check_editable_use(&self, text: &str) -> Result<(), String> {
        // An empty show paints no glyph, so it is no use of the font: a
        // deletion, or a writer restoring the cursor after a replacement.
        if self.restricted && !text.is_empty() {
            return Err(forbidden());
        }
        Ok(())
    }

    pub(super) fn encode(&self, text: &str) -> Result<Vec<u8>, String> {
        self.check_editable_use(text)?;
        self.codes_for(text)
    }

    // The codes that would show `text`, independent of embedding rights.
    fn codes_for(&self, text: &str) -> Result<Vec<u8>, String> {
        if self.codes.is_none() && self.unicode.is_none() && text.contains('\u{a0}') {
            // WinAnsi A0 names the ordinary space glyph. Only an explicit
            // Unicode mapping can preserve a newly requested nonbreaking space.
            return Err(missing_glyph());
        }

        if let Some(metrics) = &self.unicode {
            return metrics.encode(text);
        }
        let bytes = self.text_slots(text)?;
        let Some(codes) = &self.codes else {
            // The unmapped font paths retain their existing Latin-1 repertoire.
            // A mapped-only metric slot must never escape as a literal PDF code.
            super::decode_text(&bytes)?;
            return Ok(bytes);
        };
        if let Codes::Opaque(_) = codes {
            return Err(said!("the font has no validated glyph for this character"));
        }
        if let Codes::Double(codes) = codes {
            let mut result = Vec::with_capacity(bytes.len() * 2);
            for byte in bytes {
                let (&code, _) = codes
                    .iter()
                    .find(|(_, value)| **value == byte)
                    .ok_or_else(|| said!("the font has no validated glyph for this character"))?;
                result.extend(code.to_be_bytes());
            }
            return Ok(result);
        }
        let Codes::Single(codes) = codes else {
            unreachable!()
        };
        bytes
            .iter()
            .map(|&slot| Self::single_code(codes, slot).ok_or_else(missing_glyph))
            .collect()
    }

    fn single_code(codes: &[Option<u8>; 256], slot: u8) -> Option<u8> {
        codes
            .iter()
            .position(|&value| value == Some(slot))
            .map(|code| code as u8)
    }

    fn width(&self, byte: u8) -> Result<f64, String> {
        self.widths[byte as usize]
            .ok_or_else(|| said!("the font has no validated glyph for this character"))
    }

    pub(super) fn advance(&self, text: &str, size: f64) -> Result<f64, String> {
        if let Some(metrics) = &self.unicode {
            return metrics
                .replacement(text, size, 0., 0.)
                .map(|(advance, _)| advance);
        }
        let mut width = 0.;
        for byte in self.text_slots(text)? {
            width += self.width(byte)?;
        }
        Ok(width * size / 1000.)
    }

    pub(super) fn horizontal_bounds(&self, text: &str, size: f64) -> Result<[f64; 2], String> {
        if let Some(metrics) = &self.unicode {
            return metrics
                .replacement(text, size, 0., 0.)
                .map(|(_, bounds)| bounds);
        }
        let mut bounds = [0_f64; 2];
        let mut cursor = 0.;
        for byte in self.text_slots(text)? {
            let width = self.width(byte)?;
            let [left, right] = self
                .horizontal_overhangs
                .as_ref()
                .map_or([0.; 2], |values| values[byte as usize]);
            bounds[0] = bounds[0].min(cursor + left);
            cursor += width;
            bounds[1] = bounds[1].max(cursor + right);
        }
        Ok(bounds.map(|value| value * size / 1000.))
    }

    // Tc is in unscaled text space and applies after every character, including
    // the last. It changes the advance, but trailing spacing is not glyph ink.
    // Work on decoded characters: an Identity-H code consumes two PDF bytes.
    pub(super) fn spaced_layout(
        &self,
        text: &str,
        size: f64,
        spacing: f64,
        word_spacing: f64,
    ) -> Result<(f64, [f64; 2]), String> {
        if let Some(metrics) = &self.unicode {
            return metrics.replacement(text, size, spacing, word_spacing);
        }
        if spacing == 0. && word_spacing == 0. {
            return Ok((
                self.advance(text, size)?,
                self.horizontal_bounds(text, size)?,
            ));
        }
        self.spaced_slots(&self.text_slots(text)?, size, spacing, word_spacing)
    }

    // A ligature and its separate letters can coexist in one font and extract
    // identically. Measuring re-encoded Unicode would change the source width.
    pub(super) fn source_layout(
        &self,
        bytes: &[u8],
        size: f64,
        spacing: f64,
        word_spacing: f64,
    ) -> Result<(String, f64, [f64; 2]), String> {
        if let Some(metrics) = &self.unicode {
            return metrics.source(bytes, size, spacing, word_spacing);
        }
        let text = self.decode(bytes)?;
        let (advance, bounds) = if let Some(Codes::Single(codes)) = &self.codes {
            let glyphs = bytes
                .iter()
                .map(|&code| match codes[code as usize] {
                    Some(slot) => self.glyph(slot, code == 32),
                    None => self
                        .opaque(code)
                        .map(|glyph| (glyph.width, glyph.overhang, code == 32))
                        .ok_or_else(|| said!("text contains an unmapped font code")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            self.spaced_glyphs(&glyphs, size, spacing, word_spacing)?
        } else if let Some(Codes::Double(codes)) = &self.codes {
            // Keep original glyph boundaries even when their Unicode text could
            // be re-encoded as a different combination of letters and ligatures.
            let slots = bytes
                .chunks_exact(2)
                .map(|pair| codes[&u16::from_be_bytes([pair[0], pair[1]])])
                .collect::<Vec<_>>();
            self.spaced_slots(&slots, size, spacing, word_spacing)?
        } else if let Some(Codes::Opaque(cids)) = &self.codes {
            // Identity-H has no single-byte code 32, so Tw applies to none.
            let glyphs = bytes
                .chunks_exact(2)
                .map(|pair| {
                    let glyph = cids.glyph(u16::from_be_bytes([pair[0], pair[1]]));
                    (glyph.width, glyph.overhang, false)
                })
                .collect::<Vec<_>>();
            self.spaced_glyphs(&glyphs, size, spacing, word_spacing)?
        } else {
            self.spaced_layout(&text, size, spacing, word_spacing)?
        };
        Ok((text, advance, bounds))
    }

    fn opaque(&self, code: u8) -> Option<Opaque> {
        self.opaque
            .as_ref()
            .and_then(|opaque| opaque[code as usize])
    }

    // One offered glyph: advance and excursions in thousandths of an em, and
    // whether word spacing applies to it.
    fn glyph(&self, slot: u8, word: bool) -> Result<(f64, [f64; 2], bool), String> {
        let overhang = self
            .horizontal_overhangs
            .as_ref()
            .map_or([0.; 2], |values| values[slot as usize]);
        Ok((self.width(slot)?, overhang, word))
    }

    fn spaced_slots(
        &self,
        slots: &[u8],
        size: f64,
        spacing: f64,
        word_spacing: f64,
    ) -> Result<(f64, [f64; 2]), String> {
        // ISO 32000-1, 9.3.3: Tw applies to single-byte PDF code 32,
        // regardless of its Unicode mapping. Identity-H has no such code.
        let word_slot = match &self.codes {
            None => Some(32),
            // A slot can have several source codes. For a replacement only
            // the code the encoder actually chooses can receive Tw.
            Some(Codes::Single(codes)) => {
                codes[32].filter(|&slot| Self::single_code(codes, slot) == Some(32))
            }
            Some(Codes::Double(_) | Codes::Opaque(_)) => None,
        };
        let glyphs = slots
            .iter()
            .map(|&slot| self.glyph(slot, word_slot == Some(slot)))
            .collect::<Result<Vec<_>, _>>()?;
        self.spaced_glyphs(&glyphs, size, spacing, word_spacing)
    }

    fn spaced_glyphs(
        &self,
        glyphs: &[(f64, [f64; 2], bool)],
        size: f64,
        spacing: f64,
        word_spacing: f64,
    ) -> Result<(f64, [f64; 2]), String> {
        if !spacing.is_finite() || spacing.abs() > size * 0.25 {
            return Err(said!(
                "character spacing exceeds a quarter of the font size"
            ));
        }
        // Positive Tw can encode a tab-sized gap with Tf=1 and a scaled Tm.
        // Bound its value and the resulting cursor separately. Keep the
        // existing negative-spacing subset and positive per-glyph steps.
        if !word_spacing.is_finite() || word_spacing < -size * 0.25 || word_spacing > 1_000_000. {
            return Err(said!("word spacing exceeds editable limits"));
        }
        let mut cursor = 0.;
        let mut bounds = [0_f64; 2];
        for &(width, [left, right], word) in glyphs {
            let width = width * size / 1000.;
            let step = width + spacing + if word { word_spacing } else { 0. };
            if step <= 0. {
                return Err(said!("backtracking character spacing is not editable yet"));
            }
            bounds[0] = bounds[0].min(cursor + left * size / 1000.);
            bounds[1] = bounds[1].max(cursor + width + right * size / 1000.);
            cursor += step;
            if !cursor.is_finite() || cursor > 1_000_000. {
                return Err(said!("spaced text advance exceeds its limit"));
            }
        }
        Ok((cursor, bounds))
    }
}

// outline_glyph returns None for both empty and malformed glyphs. Only equal,
// in-bounds loca offsets prove the no-data case; an outline failure does not.
// A simple glyph of one contour with one point paints nothing either, and is
// how YuGothic subsets carry their space: read from the glyf header itself
// (numberOfContours, then after the bounding box endPtsOfContours[0]).
fn empty_glyph(face: &Face<'_>, glyph: GlyphId) -> Option<bool> {
    // An installed OpenType font's CFF outlines (`installed_face`): only a
    // complete outline parse that draws nothing proves a blank glyph.
    if let Some(table) = face.tables().cff {
        return outlines::cff_bounds(&table, glyph)
            .ok()
            .map(|ink| ink.is_none());
    }
    let raw = face.raw_face();
    let loca = ttf_parser::loca::Table::parse(
        face.tables().maxp.number_of_glyphs,
        face.tables().head.index_to_location_format,
        raw.table(Tag::from_bytes(b"loca"))?,
    )?;
    let next = glyph.0.checked_add(1)?;
    let (start, end) = match loca {
        ttf_parser::loca::Table::Short(offsets) => (
            u32::from(offsets.get(glyph.0)?) * 2,
            u32::from(offsets.get(next)?) * 2,
        ),
        ttf_parser::loca::Table::Long(offsets) => (offsets.get(glyph.0)?, offsets.get(next)?),
    };
    let glyf = raw.table(Tag::from_bytes(b"glyf"))?;
    let data = glyf.get(usize::try_from(start).ok()?..usize::try_from(end).ok()?)?;
    Some(data.is_empty() || (data.get(0..2)? == [0, 1] && data.get(10..12)? == [0, 0]))
}

/// A simple TrueType or Type 1 font the document names but does not embed,
/// as Word does for Arial and Times New Roman. Every reader positions its
/// glyphs by the PDF `Widths` and draws them with a substitute, so the widths
/// are the metrics, exactly as the built-in ones are for standard Helvetica.
/// Only nonsymbolic WinAnsi fonts are read, over the printable Latin-1 range;
/// a code with no width is not offered. There are no outlines; the
/// descriptor's FontBBox stands in for every glyph's ink.
pub(super) fn unembedded(doc: &Document, font: &Dictionary) -> Result<Metrics, String> {
    let invalid = || said!("unsupported unembedded font");
    if font.get(b"Type").and_then(Object::as_name).ok() != Some(b"Font")
        || !matches!(
            font.get(b"Subtype").and_then(Object::as_name).ok(),
            Some(b"TrueType" | b"Type1")
        )
        || font.get(b"BaseFont").and_then(Object::as_name).is_err()
        || font.get(b"Encoding").and_then(Object::as_name).ok() != Some(b"WinAnsiEncoding")
        || font.iter().any(|(key, _)| {
            !matches!(
                key.as_slice(),
                b"Type"
                    | b"Subtype"
                    | b"BaseFont"
                    | b"Encoding"
                    | b"Name"
                    | b"FirstChar"
                    | b"LastChar"
                    | b"Widths"
                    | b"FontDescriptor"
            )
        })
    {
        return Err(invalid());
    }
    let descriptor = dictionary(doc, font.get(b"FontDescriptor").map_err(|_| invalid())?)?;
    if descriptor.get(b"Type").and_then(Object::as_name).ok() != Some(b"FontDescriptor")
        || descriptor.get(b"FontName").ok() != font.get(b"BaseFont").ok()
        || descriptor
            .get(b"Flags")
            .and_then(Object::as_i64)
            .map_err(|_| invalid())?
            & (4 | 32)
            != 32
    {
        // Both callers reach this only for a descriptor without a program.
        return Err(invalid());
    }
    let first = font
        .get(b"FirstChar")
        .and_then(Object::as_i64)
        .map_err(|_| invalid())?;
    let last = font
        .get(b"LastChar")
        .and_then(Object::as_i64)
        .map_err(|_| invalid())?;
    if first < 0 || last > 255 || first > last {
        return Err(invalid());
    }
    let widths = crate::encoding::resolve(doc, font.get(b"Widths").map_err(|_| invalid())?)
        .as_array()
        .map_err(|_| invalid())?;
    if widths.len() != (last - first + 1) as usize {
        return Err(invalid());
    }
    // FontBBox bounds every glyph the font has, so it stands in for the
    // outlines this font does not carry: text in it can then be kept read-only
    // with that box reserved, and nothing drawn is ever outside it.
    let [left, bottom, right, top] = font_box(doc, descriptor).ok_or_else(invalid)?;
    let mut result = Box::new([None; 256]);
    let mut overhangs = Box::new([[0_f64; 2]; 256]);
    for code in (32..=126).chain(160..=255) {
        if code < first || code > last {
            continue;
        }
        let width = number(&widths[(code - first) as usize])?;
        if !(0. ..=2000.).contains(&width) {
            return Err(invalid());
        }
        if width > 0. {
            result[code as usize] = Some(width);
            overhangs[code as usize] = [left.min(0.), (right - width).max(0.)];
        }
    }
    Ok(Metrics {
        restricted: false,
        opaque: None,
        painted_space: true,
        unicode: None,
        vertical_bounds: Some([bottom.min(0.), top.max(0.)]),
        widths: result,
        horizontal_overhangs: Some(overhangs),
        codes: None,
    })
}

/// A descriptor's `FontBBox`, ordered and within 4000 units each way. It
/// bounds every glyph the font has, so it stands in for outlines the editor
/// does not read.
fn font_box(doc: &Document, descriptor: &Dictionary) -> Option<[f64; 4]> {
    let bbox = crate::encoding::resolve(doc, descriptor.get(b"FontBBox").ok()?)
        .as_array()
        .ok()?
        .iter()
        .map(|value| number(value).ok())
        .collect::<Option<Vec<_>>>()?;
    let [left, bottom, right, top] = bbox[..] else {
        return None;
    };
    if left > right || bottom > top || [left, bottom, right, top].iter().any(|v| v.abs() > 4000.) {
        return None;
    }
    Some([left, bottom, right, top])
}

/// A simple font the editor cannot write with -- a program it does not
/// validate, a character map it cannot read, rights that forbid editing --
/// kept for measuring only. Every code is opaque: its advance is the font's
/// own `/Widths` entry (or the descriptor's `/MissingWidth`), and its ink is
/// held to the descriptor's `FontBBox`, which bounds every glyph. The program
/// is never read, so nothing in it is trusted. Text in such a font stays
/// read-only with that box reserved, instead of refusing the whole page.
pub(super) fn read_only(doc: &Document, font: &Dictionary) -> Option<Metrics> {
    if !matches!(
        font.get(b"Subtype").and_then(Object::as_name).ok()?,
        b"Type1" | b"MMType1" | b"TrueType"
    ) {
        return None;
    }
    let descriptor = dictionary(doc, font.get(b"FontDescriptor").ok()?).ok()?;
    let first = font.get(b"FirstChar").and_then(Object::as_i64).ok()?;
    let last = font.get(b"LastChar").and_then(Object::as_i64).ok()?;
    if first < 0 || last > 255 || first > last {
        return None;
    }
    let widths = crate::encoding::resolve(doc, font.get(b"Widths").ok()?)
        .as_array()
        .ok()?;
    if widths.len() != (last - first + 1) as usize {
        return None;
    }
    let [left, bottom, right, top] = font_box(doc, descriptor)?;
    let missing = match descriptor.get(b"MissingWidth") {
        Ok(value) => number(value).ok()?,
        Err(_) => 0.,
    };
    let mut opaque = Box::new([None; 256]);
    for code in 0..=255_i64 {
        let width = if (first..=last).contains(&code) {
            number(&widths[(code - first) as usize]).ok()?
        } else {
            missing
        };
        if !(0. ..=4000.).contains(&width) {
            return None;
        }
        opaque[code as usize] = Some(Opaque {
            width,
            overhang: [left.min(0.), (right - width).max(0.)],
        });
    }
    Some(opaque_metrics(opaque, bottom, top))
}

/// Metrics for read-only text only: every code opaque, none offered, the ink
/// held between `bottom` and `top` of the font's box.
fn opaque_metrics(opaque: Box<[Option<Opaque>; 256]>, bottom: f64, top: f64) -> Metrics {
    Metrics {
        restricted: false,
        opaque: Some(opaque),
        painted_space: true,
        unicode: None,
        vertical_bounds: Some([bottom.min(0.), top.max(0.)]),
        widths: Box::new([None; 256]),
        horizontal_overhangs: None,
        codes: Some(Codes::Single(Box::new([None; 256]))),
    }
}

/// Symbol or ZapfDingbats named without a program, as ReportLab sets bullets:
/// measured for read-only text only, like [`read_only`], from Adobe's widths
/// for each code of the font's built-in encoding and its box
/// (`standard::SYMBOLIC`). Only the plain standard font, with no key that
/// could change what a code shows.
pub(super) fn symbolic(font: &Dictionary) -> Option<Metrics> {
    if font.get(b"Subtype").and_then(Object::as_name).ok()? != b"Type1"
        || font
            .iter()
            .any(|(key, _)| !matches!(key.as_slice(), b"Type" | b"Subtype" | b"BaseFont" | b"Name"))
    {
        return None;
    }
    let base = font.get(b"BaseFont").and_then(Object::as_name).ok()?;
    let (_, widths, [left, bottom, right, top]) = standard::SYMBOLIC
        .iter()
        .find(|(name, _, _)| *name == base)?;
    let (left, bottom, right, top) = (
        f64::from(*left),
        f64::from(*bottom),
        f64::from(*right),
        f64::from(*top),
    );
    let mut opaque = Box::new([None; 256]);
    for (code, width) in widths.iter().enumerate() {
        if *width > 0 {
            let width = f64::from(*width);
            opaque[code] = Some(Opaque {
                width,
                overhang: [left.min(0.), (right - width).max(0.)],
            });
        }
    }
    Some(opaque_metrics(opaque, bottom, top))
}

/// Whether a simple font's descriptor names no embedded program.
pub(super) fn is_unembedded(doc: &Document, font: &Dictionary) -> bool {
    font.get(b"FontDescriptor")
        .ok()
        .and_then(|value| dictionary(doc, value).ok())
        .is_some_and(|descriptor| {
            ![b"FontFile".as_slice(), b"FontFile2", b"FontFile3"]
                .iter()
                .any(|key| descriptor.has(key))
        })
}

/// WinAnsi's own codes, each its own slot: ASCII, WinAnsi punctuation and
/// Latin-1, without 0x80 (the minus slot). The space and hyphen aliases 0xA0
/// and 0xAD still read as Latin-1, as they did before this table, but are
/// never offered (`embedded`): their glyph is not proven by a Unicode lookup.
fn winansi_codes() -> Box<[Option<u8>; 256]> {
    let mut codes = Box::new([None; 256]);
    for code in (0x20..=0x7E).chain(0xA0..=0xFF) {
        codes[code as usize] = Some(code);
    }
    for (code, _) in super::WINANSI_EXTRA {
        codes[code as usize] = Some(code);
    }
    codes
}

/// MacRomanEncoding's characters beyond ASCII, by code. The codes that name a
/// character only in the Mac OS encoding (ISO 32000-1, 9.6.6.4, Table 115), and
/// 0xDB, which is the currency sign in one and the euro in the other, name
/// `OPAQUE`: their glyphs are measured and never written.
fn macroman_codes() -> mapping::Kept {
    let mut codes: mapping::Kept = Box::new([None; 256]);
    let high = crate::encoding::MACROMAN_HIGH
        .iter()
        .flat_map(|row| row.chars());
    for (code, ch) in (0x80_u8..=0xFF).zip(high) {
        let shared = !matches!(
            code,
            0xAD | 0xB0 | 0xB2 | 0xB3 | 0xB6
                ..=0xBA | 0xBD | 0xC3 | 0xC5 | 0xC6 | 0xD7 | 0xDB | 0xF0
        );
        codes[code as usize] = Some(if shared { ch } else { OPAQUE });
    }
    codes
}

pub(super) fn embedded(doc: &Document, font: &Dictionary) -> Result<Metrics, String> {
    let invalid = || said!("unsupported embedded TrueType font or character mapping");
    let custom = !font.has(b"Encoding") && font.has(b"ToUnicode");
    let mac_roman =
        font.get(b"Encoding").and_then(Object::as_name).ok() == Some(b"MacRomanEncoding");
    let named_unicode = !custom && !mac_roman && font.has(b"ToUnicode");
    // WinAnsi without ToUnicode: the encoding alone names each code's
    // character (ISO 32000-1 Annex D.2), so its glyph is found the same way.
    let named_winansi = !custom && !mac_roman && !named_unicode;
    if font.get(b"Type").and_then(Object::as_name).ok() != Some(b"Font")
        || (!mac_roman
            && !custom
            && font.get(b"Encoding").and_then(Object::as_name).ok() != Some(b"WinAnsiEncoding"))
        || font.get(b"BaseFont").and_then(Object::as_name).is_err()
        || font.iter().any(|(key, _)| {
            !((custom || named_unicode) && key == b"ToUnicode")
                && !matches!(
                    key.as_slice(),
                    b"Type"
                        | b"Subtype"
                        | b"BaseFont"
                        | b"Encoding"
                        | b"Name"
                        | b"FirstChar"
                        | b"LastChar"
                        | b"Widths"
                        | b"FontDescriptor"
                )
        })
    {
        return Err(invalid());
    }
    let descriptor = dictionary(doc, font.get(b"FontDescriptor").map_err(|_| invalid())?)?;
    let flags = descriptor
        .get(b"Flags")
        .and_then(Object::as_i64)
        .map_err(|_| invalid())?;
    // ISO 32000-1, 9.6.6.4: standard mappings require nonsymbolic flags.
    // The custom path requires symbolic byte lookup through one Macintosh cmap.
    // WinAnsi may retain a Mac cmap only when every offered ASCII glyph agrees
    // with the Windows cmap, which Word and Office write together. No name
    // fallback is used.
    if flags & (4 | 32 | 262144) != if custom { 4 } else { 32 }
        || descriptor.get(b"Type").and_then(Object::as_name).ok() != Some(b"FontDescriptor")
        || descriptor.get(b"FontName").ok() != font.get(b"BaseFont").ok()
        || descriptor.has(b"FontFile")
        || descriptor.has(b"FontFile3")
    {
        return Err(invalid());
    }
    let bytes = program(doc, descriptor)?;
    let (face, restricted) = rights_face(&bytes, mac_roman || custom)?;
    let cmap = face.tables().cmap.ok_or_else(invalid)?;
    if cmap.subtables.len() > 8
        || cmap.subtables.into_iter().count() != usize::from(cmap.subtables.len())
    {
        return Err(invalid());
    }
    let primary = cmap
        .subtables
        .into_iter()
        .find(|table| {
            if mac_roman || custom {
                table.platform_id == PlatformId::Macintosh && table.encoding_id == 0
            } else {
                table.platform_id == PlatformId::Windows && table.encoding_id == 1
            }
        })
        .ok_or_else(invalid)?;
    // Refuse other legacy mappings rather than guessing which renderer selects
    // them. All accepted maps must agree on each offered ASCII glyph.
    if cmap.subtables.into_iter().any(|table| {
        !table.is_unicode()
            && !(table.platform_id == PlatformId::Macintosh && table.encoding_id == 0)
    }) {
        return Err(invalid());
    }
    // PDF 1.6 section 5.5.5: a symbolic font without a (3,0) map uses
    // the string bytes directly in (1,0). ToUnicode supplies text semantics,
    // not glyph selection. Never infer Unicode from a symbolic glyph number.
    if custom && cmap.subtables.len() != 1 {
        return Err(invalid());
    }
    // Codes whose character has no metric slot, by that character: those of a
    // custom map (`mapping::parse_keeping`) and MacRoman's beyond ASCII. Each is
    // measured below like an offered code. Its letters are offered with the rest
    // of the font (`lettered`); any other, a bullet among them, is kept as an
    // opaque glyph, so a run showing one is read-only with its ink reserved.
    let mut kept: mapping::Kept = Box::new([None; 256]);
    let codes = if custom || named_unicode {
        let stream = crate::encoding::resolve(doc, font.get(b"ToUnicode").map_err(|_| invalid())?)
            .as_stream()
            .map_err(|_| invalid())?;
        Some(if custom {
            let (codes, unwritten) = mapping::parse_keeping(stream)?;
            kept = unwritten;
            codes
        } else {
            mapping::parse_named(stream)?
        })
    } else if named_winansi {
        Some(winansi_codes())
    } else {
        kept = macroman_codes();
        None
    };
    let first = font
        .get(b"FirstChar")
        .and_then(Object::as_i64)
        .map_err(|_| invalid())?;
    let last = font
        .get(b"LastChar")
        .and_then(Object::as_i64)
        .map_err(|_| invalid())?;
    if first < 0 || last > 255 || first > last {
        return Err(invalid());
    }
    let widths = crate::encoding::resolve(doc, font.get(b"Widths").map_err(|_| invalid())?)
        .as_array()
        .map_err(|_| invalid())?;
    if widths.len() != (last - first + 1) as usize {
        return Err(invalid());
    }
    let unit = 1000. / f64::from(face.units_per_em());
    let mut result = Box::new([None; 256]);
    let mut painted_space = false;
    let mut vertical_bounds = [0_f64; 2];
    let mut horizontal_overhangs = Box::new([[0_f64; 2]; 256]);
    // MacRoman shares only ASCII codes; WinAnsi, with or without ToUnicode,
    // selects by each code's Unicode value; symbolic maps select the PDF code
    // and its Unicode value separately. WinAnsi's nonbreaking-space/soft-hyphen
    // aliases are never offered.
    let mut opaque = Box::new([None; 256]);
    let mut letters = BTreeMap::new();
    let mut drawn = [0_u16; 256];
    for code_byte in 0_u8..=255 {
        if mac_roman && code_byte > 126 {
            // Quartz sets every letter of a page MacRoman has in one subset and
            // leaves the encoding's other codes a width of zero. A code whose
            // glyph cannot be measured, or that a Unicode map of the program
            // gives another glyph, is not offered, as an ASCII one is not.
            let Some(ch) =
                kept[code_byte as usize].filter(|_| (first..=last).contains(&i64::from(code_byte)))
            else {
                continue;
            };
            let width = number(&widths[(i64::from(code_byte) - first) as usize])?;
            let Some(glyph) = primary
                .glyph_index(u32::from(code_byte))
                .filter(|glyph| glyph.0 != 0 && glyph.0 < face.number_of_glyphs())
            else {
                continue;
            };
            let agrees = cmap
                .subtables
                .into_iter()
                .filter(|table| table.is_unicode())
                .all(|table| table.glyph_index(u32::from(ch)) == Some(glyph));
            if width == 0. || !agrees {
                continue;
            }
            let advance = f64::from(face.glyph_hor_advance(glyph).ok_or_else(invalid)?) * unit;
            if width < 0. || width > 2000. || (width - advance).abs() > 1. {
                return Err(said!(
                    "embedded font widths disagree with its glyph metrics"
                ));
            }
            let Some((overhang, [low, high])) = kept_ink(&face, glyph, width, unit) else {
                continue;
            };
            vertical_bounds = [vertical_bounds[0].min(low), vertical_bounds[1].max(high)];
            let empty = outlines::bounds(&face, glyph).is_none();
            if ch == OPAQUE || empty != unicode::spacing_character(ch) {
                opaque[code_byte as usize] = Some(Opaque { width, overhang });
            } else {
                drawn[code_byte as usize] = glyph.0;
                letters.insert(code_byte, (ch, width, overhang));
            }
            continue;
        }
        if let Some(ch) = kept[code_byte as usize] {
            // A kept code that cannot be measured as exactly as an offered one
            // refuses the font, which is what it did before codes were kept:
            // its text is then read-only through `read_only`, never unmeasured.
            // Whatever glyph the program draws for the code is the one
            // measured, `.notdef` included: nothing is ever written with it.
            let glyph = primary
                .glyph_index(u32::from(code_byte))
                .ok_or_else(invalid)?;
            if i64::from(code_byte) < first || i64::from(code_byte) > last {
                return Err(invalid());
            }
            let width = number(&widths[(i64::from(code_byte) - first) as usize])?;
            let advance = f64::from(face.glyph_hor_advance(glyph).ok_or_else(invalid)?) * unit;
            if width <= 0. || width > 2000. || (width - advance).abs() > 1. {
                return Err(said!(
                    "embedded font widths disagree with its glyph metrics"
                ));
            }
            let (overhang, [low, high]) =
                kept_ink(&face, glyph, width, unit).ok_or_else(invalid)?;
            vertical_bounds = [vertical_bounds[0].min(low), vertical_bounds[1].max(high)];
            // A letter the encoding of the page's main font does not hold: Quartz
            // sets the ğ, ş and İ of a Turkish text in a subset of their own.
            if ch.is_alphabetic() && glyph.0 != 0 && outlines::bounds(&face, glyph).is_some() {
                drawn[code_byte as usize] = glyph.0;
                letters.insert(code_byte, (ch, width, overhang));
            } else {
                opaque[code_byte as usize] = Some(Opaque { width, overhang });
            }
            continue;
        }
        let byte = if let Some(codes) = &codes {
            let Some(byte) = codes[code_byte as usize] else {
                continue;
            };
            byte
        } else if (32..=126).contains(&code_byte) {
            code_byte
        } else {
            continue;
        };
        if named_winansi && matches!(byte, 0xA0 | 0xAD) {
            continue;
        }
        // ISO 32000-1 9.6.6.4: a nonsymbolic WinAnsi font selects glyphs in the
        // (3,1) cmap by the Unicode value of the code's WinAnsi glyph name. For
        // ASCII and Latin-1 that value is the code itself.
        let code = if named_unicode || named_winansi {
            u32::from(super::slot_character(byte))
        } else {
            u32::from(code_byte)
        };
        let Some(glyph) = primary.glyph_index(code) else {
            continue;
        };
        // Format 6 returns glyph zero for holes; it is .notdef, not a usable
        // character (unlike the None returned by other cmap formats).
        if glyph.0 == 0 {
            continue;
        }
        // A Macintosh (1,0) map numbers non-ASCII characters differently, so
        // agreement beyond ASCII is required only of the Unicode maps.
        if glyph.0 >= face.number_of_glyphs()
            || cmap
                .subtables
                .into_iter()
                .filter(|table| code < 128 || table.is_unicode())
                .any(|table| table.glyph_index(code) != Some(glyph))
        {
            return Err(invalid());
        }
        if i64::from(code_byte) < first || i64::from(code_byte) > last {
            continue;
        }
        let width = number(&widths[(i64::from(code_byte) - first) as usize])?;
        // Subset exporters leave zero-width holes even when the original cmap
        // and glyph remain embedded. Such a code is unavailable for editing;
        // it must not prevent using the other, independently validated codes.
        if width == 0. {
            continue;
        }
        let advance = f64::from(face.glyph_hor_advance(glyph).ok_or_else(invalid)?) * unit;
        if width <= 0. || width > 2000. || (width - advance).abs() > 1. {
            return Err(said!(
                "embedded font widths disagree with its glyph metrics"
            ));
        }
        // Match the other embedded-font paths: bounded excursions are allowed,
        // then each source/replacement is checked against its actual ink bounds.
        match outlines::bounds(&face, glyph) {
            Some([left, bottom, right, top])
                if left * unit >= -250.
                    && right * unit <= width + 250.
                    && bottom * unit >= -500.
                    && top * unit <= 1000. =>
            {
                vertical_bounds[0] = vertical_bounds[0].min(bottom * unit);
                vertical_bounds[1] = vertical_bounds[1].max(top * unit);
                painted_space |= byte == b' ';
                horizontal_overhangs[byte as usize] =
                    [(left * unit).min(0.), (right * unit - width).max(0.)];
            }
            None if byte == b' ' && empty_glyph(&face, glyph) == Some(true) => {}
            _ => continue,
        }
        drawn[code_byte as usize] = glyph.0;
        result[byte as usize] = Some(width);
    }
    if !letters.is_empty() {
        // Slots number Latin-1 and WinAnsi's punctuation, and have no room for
        // these letters: the font is written by Unicode value instead, with the
        // same codes, widths and ink bounds.
        for code in 0_u8..=255 {
            let slot = codes
                .as_ref()
                .map_or(Some(code), |codes| codes[code as usize]);
            if let Some((slot, width)) = slot.and_then(|slot| Some((slot, result[slot as usize]?)))
            {
                let ink = horizontal_overhangs[slot as usize];
                letters.insert(code, (super::slot_character(slot), width, ink));
            }
        }
        return Ok(Metrics {
            restricted: false,
            opaque: None,
            painted_space,
            unicode: Some(lettered(&letters, &drawn, &opaque)),
            vertical_bounds: Some(vertical_bounds),
            widths: Box::new([None; 256]),
            horizontal_overhangs: None,
            codes: None,
        }
        .restricted(restricted));
    }
    Ok(Metrics {
        restricted: false,
        opaque: opaque.iter().any(Option::is_some).then_some(opaque),
        painted_space,
        unicode: None,
        vertical_bounds: Some(vertical_bounds),
        widths: result,
        horizontal_overhangs: Some(horizontal_overhangs),
        codes: codes.map(Codes::Single),
    }
    .restricted(restricted))
}

/// A single-byte font's glyphs by Unicode value: what each code of `letters`
/// shows, its width and its ink, with the glyph `drawn` for it, and the codes
/// that are only measured.
fn lettered(
    letters: &BTreeMap<u8, (char, f64, [f64; 2])>,
    drawn: &[u16; 256],
    opaque: &[Option<Opaque>; 256],
) -> unicode::Metrics {
    let mut codes = BTreeMap::new();
    let mut glyphs = BTreeMap::new();
    let mut identities = BTreeMap::new();
    for (&code, &(ch, width, ink)) in letters {
        let at = u16::from(code);
        codes.insert(at, ch.to_string());
        glyphs.insert(at, (width, ink));
        identities.insert(at, (drawn[usize::from(code)], width.to_bits()));
    }
    let kept = (0_u16..)
        .zip(opaque)
        .filter_map(|(code, glyph)| glyph.map(|glyph| (code, (glyph.width, glyph.overhang))));
    unicode::Metrics::single(codes, glyphs, identities).keeping(kept)
}

/// The ink of a kept code's glyph in thousandths of an em: how far it reaches
/// past its advance on either side, and from below the baseline to above it.
/// The limits are an offered glyph's own, so keeping a code never widens what
/// the font's text may occupy. `None` when the glyph has neither an outline
/// within them nor a proof that it draws nothing: a composite glyph that only
/// places an empty one, as Liberation Sans draws its no-break space, is such a
/// glyph, and still costs the font.
fn kept_ink(
    face: &Face<'_>,
    glyph: GlyphId,
    width: f64,
    unit: f64,
) -> Option<([f64; 2], [f64; 2])> {
    let Some(ink) = outlines::bounds(face, glyph) else {
        return empty_glyph(face, glyph)?.then_some(([0.; 2], [0.; 2]));
    };
    let [left, bottom, right, top] = ink.map(|edge| edge * unit);
    (left >= -250. && right <= width + 250. && bottom >= -500. && top <= 1000.)
        .then_some(([left.min(0.), (right - width).max(0.)], [bottom, top]))
}

fn program(doc: &Document, descriptor: &Dictionary) -> Result<Vec<u8>, String> {
    let invalid = || said!("unsupported embedded TrueType program");
    if descriptor.has(b"FontFile") || descriptor.has(b"FontFile3") {
        return Err(invalid());
    }
    let stream =
        crate::encoding::resolve(doc, descriptor.get(b"FontFile2").map_err(|_| invalid())?)
            .as_stream()
            .map_err(|_| invalid())?;
    // Same strict decoder as page content: 2 MiB encoded, 1 MiB decoded.
    let bytes = filters::decode(stream, super::MAX_CONTENT)?;
    if stream.dict.has(b"Length1")
        && stream.dict.get(b"Length1").and_then(Object::as_i64).ok() != Some(bytes.len() as i64)
    {
        return Err(invalid());
    }
    Ok(bytes)
}

fn face(bytes: &[u8], allow_apple: bool) -> Result<Face<'_>, String> {
    let (face, restricted) = rights_face(bytes, allow_apple)?;
    if restricted {
        return Err(forbidden());
    }
    Ok(face)
}

/// An installed font's subset as the writer reads it (`fallback::Font::installed`):
/// a TrueType program exactly as `face` reads any, or the OpenType program
/// with CFF outlines `subsetter` makes of a CFF font. Only `installed::accept`
/// calls the writer, on a subset it has just built from a font it has held to
/// its own rules (outlines, rights, widths), so nothing is re-checked here.
pub(super) fn installed_face(bytes: &[u8]) -> Result<Face<'_>, String> {
    if bytes.get(..4) != Some(b"OTTO") {
        return face(bytes, false);
    }
    Face::parse(bytes, 0)
        .ok()
        .filter(|face| face.tables().cff.is_some())
        .ok_or_else(|| said!("unsupported installed OpenType program"))
}

// A validated program, and whether its OS/2 rights forbid editing with it.
// A document font is read either way; `Metrics::restricted` keeps new text
// out of one that forbids it.
fn rights_face(bytes: &[u8], allow_apple: bool) -> Result<(Face<'_>, bool), String> {
    let invalid = || said!("unsupported embedded TrueType program");
    let apple_true = allow_apple && bytes.get(..4) == Some(b"true");
    if !apple_true && bytes.get(..4) != Some(&[0, 1, 0, 0]) {
        return Err(invalid()); // No collections, CFF or alternate sfnt flavours.
    }
    let face = Face::parse(bytes, 0).map_err(|_| invalid())?;
    if face.tables().glyf.is_none()
        || [b"fvar", b"COLR", b"CBDT", b"sbix", b"SVG "]
            .iter()
            .any(|tag| face.raw_face().table(Tag::from_bytes(tag)).is_some())
    {
        return Err(invalid());
    }
    // Document fonts are preserved; only the bundled OFL fonts are subsetted.
    // The no-subsetting bit is therefore compatible with document-font reuse.
    // OS/2 is optional in Apple's TrueType format and in an embedded program
    // (ISO 32000-1 9.9 lists the tables a reader needs; Typst drops OS/2 from
    // every subset). A program that declares no rights is edited as one that
    // declares no restriction, as Type 1 and CFF programs without an FSType
    // are; present restrictions mark the font restricted (THREAT-MODEL
    // residual risk 23).
    // https://developer.apple.com/fonts/TrueType-Reference-Manual/RM06/Chap6.html
    let mut restricted = false;
    if let Some(os2) = face.raw_face().table(Tag::from_bytes(b"OS/2")) {
        let rights = os2.get(8..10).ok_or_else(invalid)?;
        restricted = restricts(i64::from(u16::from_be_bytes([rights[0], rights[1]])));
    }
    Ok((face, restricted))
}
