//! A signature image read from a file, for a caller with no webview.
//!
//! The signature chooser decodes an imported image with the webview's own
//! decoder (`src/lib/signature.ts`, `signaturedialog.ts`). The command-line
//! tool has no webview, so `sign --image` decodes here instead, inside a
//! worker (`Request::SignatureImage`): an image file is input like any other.
//!
//! What is shared with the chooser is everything but the decoder. The limits
//! below are `signature.ts`'s own, the header is read by the same grammar
//! before anything is decoded, transparent margins are trimmed, and the result
//! is scaled to the same 512 by 256 pixels and held to [`Image::valid`].
//! Two things differ: a JPEG's EXIF orientation is not applied, and the
//! scaling is an area average where the chooser uses the canvas's.

use crate::signature::Image;
use std::io::Cursor;
use zune_core::{colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

/// The largest file read, `MAX_IMPORT_BYTES` in `signature.ts`.
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
/// The most pixels decoded, `MAX_IMPORT_PIXELS` in `signature.ts`.
pub const MAX_PIXELS: u64 = 8 * 1024 * 1024;
/// The longest side decoded.
pub const MAX_SIDE: u32 = 8192;
/// The size the chooser hands on: `accept` in `signaturedialog.ts`.
const WIDTH: u32 = 512;
const HEIGHT: u32 = 256;

/// The chooser's sentence for an image it will not take.
pub const INVALID: &str =
    "it is not a valid, still PNG or JPEG image smaller than 10 MB and 8 megapixels";

/// The sentence for an image with nothing in it to draw.
pub const CLEAR: &str = "it is transparent everywhere, so nothing would be drawn";

const PNG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// What a file may be before it is decoded, and the sentence refusing one.
pub struct Limits {
    /// Bytes in the file.
    pub bytes: u64,
    /// Pixels on either side.
    pub side: u32,
    /// Pixels in all.
    pub pixels: u64,
    /// The refusal, naming the limits.
    pub invalid: &'static str,
}

/// A signature image's limits: the chooser's.
pub const SIGNATURE: Limits = Limits {
    bytes: MAX_BYTES,
    side: MAX_SIDE,
    pixels: MAX_PIXELS,
    invalid: INVALID,
};

/// A picture file's limits, larger than a signature's because a photograph
/// from a phone is the common case. At most 160 MiB of decoded pixels.
pub const PICTURE: Limits = Limits {
    bytes: 50 * 1024 * 1024,
    side: 16384,
    pixels: 40 * 1024 * 1024,
    invalid: "it is not a valid, still PNG or JPEG image smaller than 50 MB and 40 megapixels",
};

fn bounded(width: u32, height: u32, limits: &Limits) -> Result<(u32, u32), String> {
    if width == 0
        || height == 0
        || width > limits.side
        || height > limits.side
        || u64::from(width) * u64::from(height) > limits.pixels
    {
        return Err(limits.invalid.into());
    }
    Ok((width, height))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn be16(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(
        bytes.get(at..at + 2)?.try_into().ok()?,
    )))
}

/// The image's size, read from its header before anything is decoded.
/// `signatureDimensions` in `signature.ts`, rule for rule.
///
/// # Errors
///
/// [`INVALID`]: too large, not a PNG or JPEG, animated, or not framed whole.
pub fn dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    dimensions_within(bytes, &SIGNATURE)
}

/// [`dimensions`] with any limits: the grammar is the same for a picture.
///
/// # Errors
///
/// `limits.invalid`, for what [`dimensions`] refuses with these limits.
pub fn dimensions_within(bytes: &[u8], limits: &Limits) -> Result<(u32, u32), String> {
    let invalid = || limits.invalid.to_string();
    if bytes.len() as u64 > limits.bytes {
        return Err(invalid());
    }
    if bytes.len() >= 33 && bytes.starts_with(&PNG) {
        if be32(bytes, 8) != Some(13) || bytes.get(12..16) != Some(b"IHDR") {
            return Err(invalid());
        }
        let size = bounded(
            be32(bytes, 16).ok_or_else(invalid)?,
            be32(bytes, 20).ok_or_else(invalid)?,
            limits,
        )?;
        let (mut data, mut end, mut offset) = (false, false, 8);
        while offset < bytes.len() {
            let length = be32(bytes, offset).ok_or_else(invalid)? as usize;
            let kind = bytes.get(offset + 4..offset + 8).ok_or_else(invalid)?;
            if offset + 12 > bytes.len()
                || length > bytes.len() - offset - 12
                || kind == b"acTL"
                || (offset != 8 && kind == b"IHDR")
            {
                return Err(invalid());
            }
            data |= kind == b"IDAT";
            offset += length + 12;
            if kind == b"IEND" {
                end = length == 0 && offset == bytes.len();
                break;
            }
        }
        return if data && end {
            Ok(size)
        } else {
            Err(invalid())
        };
    }
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return Err(invalid());
    }
    let (mut size, mut scan, mut offset) = (None, false, 2);
    while offset < bytes.len() {
        if scan {
            while offset < bytes.len() && bytes[offset] != 0xff {
                offset += 1;
            }
        }
        if bytes.get(offset) != Some(&0xff) {
            return Err(invalid());
        }
        while bytes.get(offset) == Some(&0xff) {
            offset += 1;
        }
        let marker = *bytes.get(offset).ok_or_else(invalid)?;
        offset += 1;
        if scan && (marker == 0 || (0xd0..=0xd7).contains(&marker)) {
            continue;
        }
        if marker == 0xd9 {
            return match size {
                Some(size) if scan && offset == bytes.len() => Ok(size),
                _ => Err(invalid()),
            };
        }
        let length = be16(bytes, offset).ok_or_else(invalid)? as usize;
        if length < 2 || offset + length > bytes.len() {
            return Err(invalid());
        }
        if marker == 0xda {
            if size.is_none() {
                return Err(invalid());
            }
            scan = true;
        }
        if (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            if !matches!(marker, 0xc0..=0xc2)
                || size.is_some()
                || length < 8
                || bytes[offset + 2] != 8
            {
                return Err(invalid());
            }
            size = Some(bounded(
                be16(bytes, offset + 5).ok_or_else(invalid)?,
                be16(bytes, offset + 3).ok_or_else(invalid)?,
                limits,
            )?);
        }
        // DNL changes a frame's height; it is outside the supported grammar.
        if marker == 0xdc {
            return Err(invalid());
        }
        offset += length;
    }
    Err(invalid())
}

fn embedded_profile(
    bytes: &[u8],
    gray: bool,
    format: &str,
) -> Result<moxcms::ColorProfile, String> {
    use moxcms::{ColorProfile, DataColorSpace};
    let profile = ColorProfile::new_from_slice(bytes)
        .map_err(|e| said!("the {format} colour profile could not be read: {e}"))?;
    let expected = if gray {
        DataColorSpace::Gray
    } else {
        DataColorSpace::Rgb
    };
    if profile.color_space != expected {
        return Err(said!(
            "the {format} colour profile does not match its samples"
        ));
    }
    Ok(profile)
}

/// An embedded ICC profile takes precedence over PNG's fallback calibration.
fn png_profile(info: &png::Info<'_>, gray: bool) -> Result<Option<moxcms::ColorProfile>, String> {
    use moxcms::{ColorProfile, ToneReprCurve, XyY, Xyzd};
    if let Some(bytes) = info.icc_profile.as_deref() {
        return embedded_profile(bytes, gray, "PNG").map(Some);
    }
    let Some(cal) = crate::imagepages::png_calibration(info, gray)? else {
        return Ok(None);
    };
    let [x, y, z] = cal.white;
    let white = Xyzd::new(x, y, z);
    let curve = ToneReprCurve::Parametric(vec![cal.gamma]);
    let mut profile = if let Some(primaries) = cal.primaries {
        let [red, green, blue] = primaries.map(|[a, b, c]| Xyzd::new(a, b, c));
        let mut profile = ColorProfile::new_srgb();
        let xy = XyY::new(x / (x + y + z), y / (x + y + z), y);
        profile.update_rgb_colorimetry_triplet(xy, red, green, blue);
        profile.red_trc = Some(curve.clone());
        profile.green_trc = Some(curve.clone());
        profile.blue_trc = Some(curve);
        profile
    } else {
        let mut profile = ColorProfile::new_gray_with_gamma(cal.gamma);
        profile.gray_trc = Some(curve);
        profile
    };
    profile.media_white_point = Some(white);
    Ok(Some(profile))
}

/// Expand and convert one row at a time. Walking backwards keeps unread gray
/// samples intact as their two-byte pixels are expanded into four bytes.
fn srgb_rgba(
    mut data: Vec<u8>,
    width: usize,
    layout: moxcms::Layout,
    profile: Option<&moxcms::ColorProfile>,
    format: &str,
) -> Result<Vec<u8>, String> {
    use moxcms::{ColorProfile, Layout};
    if layout == Layout::Rgba && profile.is_none() {
        return Ok(data);
    }
    let error =
        |e: moxcms::CmsError| said!("the {format} colour profile could not be applied: {e}");
    let transform = profile
        .map(|source| {
            source.create_transform_8bit(
                layout,
                &ColorProfile::new_srgb(),
                Layout::Rgba,
                Default::default(),
            )
        })
        .transpose()
        .map_err(error)?;
    let stride = width * layout.channels();
    let height = data.len() / stride;
    data.resize(height * width * 4, 0);
    let mut row = vec![0; stride];
    for y in (0..height).rev() {
        row.copy_from_slice(&data[y * stride..(y + 1) * stride]);
        let dest = &mut data[y * width * 4..(y + 1) * width * 4];
        if let Some(transform) = &transform {
            transform.transform(&row, dest).map_err(error)?;
        } else {
            for (source, pixel) in row
                .chunks_exact(layout.channels())
                .zip(dest.chunks_exact_mut(4))
            {
                match source {
                    [r, g, b] => pixel.copy_from_slice(&[*r, *g, *b, 255]),
                    [g, a] => pixel.copy_from_slice(&[*g, *g, *g, *a]),
                    [g] => pixel.copy_from_slice(&[*g, *g, *g, 255]),
                    _ => unreachable!("unprofiled RGBA already returned"),
                }
            }
        }
    }
    Ok(data)
}

fn png(
    bytes: &[u8],
    (width, height): (u32, u32),
    refusal: &str,
) -> Result<(Vec<u8>, u8, f64), String> {
    let invalid = |_| refusal.to_string();
    let pixels = width as usize * height as usize;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    // The header bounded the pixels; this bounds what the decoder may hold.
    decoder.set_limits(png::Limits {
        bytes: pixels * 4 + (1 << 20),
    });
    let mut reader = decoder.read_info().map_err(invalid)?;
    if reader.info().width != width || reader.info().height != height {
        return Err(refusal.into());
    }
    let size = reader.output_buffer_size().ok_or(refusal)?;
    if size > pixels * 4 {
        return Err(refusal.into());
    }
    let mut decoded = vec![0; size];
    let frame = reader.next_frame(&mut decoded).map_err(invalid)?;
    if frame.bit_depth != png::BitDepth::Eight {
        return Err(refusal.into());
    }
    reader.finish().map_err(invalid)?;
    let (orientation, density) = crate::imagepages::png_properties(reader.info());
    let gray = match frame.color_type {
        png::ColorType::Rgba if size == pixels * 4 => false,
        png::ColorType::GrayscaleAlpha if size == pixels * 2 => true,
        _ => return Err(refusal.into()),
    };
    let profile = png_profile(reader.info(), gray)?;
    let layout = if gray {
        moxcms::Layout::GrayAlpha
    } else {
        moxcms::Layout::Rgba
    };
    let rgba = srgb_rgba(decoded, width as usize, layout, profile.as_ref(), "PNG")?;
    Ok((rgba, orientation, density.map_or(1., |(x, y)| y / x)))
}

fn jpeg(
    bytes: &[u8],
    (width, height): (u32, u32),
    refusal: &str,
) -> Result<(Vec<u8>, u8, f64), String> {
    let invalid = |_| refusal.to_string();
    let facts = crate::imagepages::jpeg_facts(bytes)?;
    let gray = facts.components == 1;
    let profile = facts
        .profile()?
        .map(|bytes| embedded_profile(&bytes, gray, "JPEG"))
        .transpose()?;
    if facts.components != 3 && !gray && profile.is_some() {
        return Err(said!(
            "the {format} colour profile does not match its samples",
            format = "JPEG"
        ));
    }
    let layout = if gray {
        moxcms::Layout::Gray
    } else {
        moxcms::Layout::Rgb
    };
    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .set_max_width(width as usize)
        .set_max_height(height as usize)
        .jpeg_set_max_scans(64)
        .jpeg_set_out_colorspace(if gray {
            ColorSpace::Luma
        } else {
            ColorSpace::RGB
        });
    let mut source = Cursor::new(bytes);
    let mut decoder = JpegDecoder::new_with_options(&mut source, options);
    decoder.decode_headers().map_err(invalid)?;
    let info = decoder.info().ok_or(refusal)?;
    let pixels = width as usize * height as usize;
    if u32::from(info.width) != width
        || u32::from(info.height) != height
        || decoder.output_buffer_size() != Some(pixels * layout.channels())
    {
        return Err(refusal.into());
    }
    let mut data = vec![0; pixels * layout.channels()];
    decoder.decode_into(&mut data).map_err(invalid)?;
    let rgba = srgb_rgba(data, width as usize, layout, profile.as_ref(), "JPEG")?;
    Ok((
        rgba,
        facts.orientation,
        facts.dpi.map_or(1., |(x, y)| y / x),
    ))
}

// `trimSignature` in `signature.ts`: the box of the pixels that are not
// fully transparent, or nothing when there are none.
fn trimmed(width: u32, height: u32, rgba: &[u8]) -> Option<[u32; 4]> {
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    for y in 0..height {
        for x in 0..width {
            if rgba[(y as usize * width as usize + x as usize) * 4 + 3] > 0 {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
    }
    (right > left).then_some([left, top, right, bottom])
}

// The trimmed box scaled down to fit 512 by 256, never up, each new pixel the
// average of the source pixels it covers, weighted by their alpha so that a
// transparent pixel's colour does not tint the edge.
fn scaled(width: u32, rgba: &[u8], [left, top, right, bottom]: [u32; 4]) -> Image {
    let (w, h) = (right - left, bottom - top);
    let scale = (f64::from(WIDTH) / f64::from(w))
        .min(f64::from(HEIGHT) / f64::from(h))
        .min(1.);
    let out_w = ((f64::from(w) * scale).round() as u32).max(1);
    let out_h = ((f64::from(h) * scale).round() as u32).max(1);
    averaged(width, rgba, [left, top, right, bottom], (out_w, out_h))
}

/// The box `[left, top, right, bottom]` of a `width`-wide raster, scaled to
/// `out_w` by `out_h` by an alpha-weighted area average.
fn averaged(
    width: u32,
    rgba: &[u8],
    [left, top, right, bottom]: [u32; 4],
    (out_w, out_h): (u32, u32),
) -> Image {
    let (w, h) = (right - left, bottom - top);
    let mut out = Vec::with_capacity(out_w as usize * out_h as usize * 4);
    // In units of 1/to of a source pixel, both edges are integers.
    let samples = |i: u32, from: u32, to: u32| {
        let step = u64::from(to);
        let start = u64::from(i) * u64::from(from);
        let end = start + u64::from(from);
        (start / step..end.div_ceil(step)).map(move |source| {
            let overlap = end.min((source + 1) * step) - start.max(source * step);
            (source as u32, overlap)
        })
    };
    let area = u64::from(w) * u64::from(h);
    for y in 0..out_h {
        for x in 0..out_w {
            let (mut sum, mut alpha) = ([0_u64; 3], 0_u64);
            for (sy, dy) in samples(y, h, out_h) {
                for (sx, dx) in samples(x, w, out_w) {
                    let at = ((top + sy) as usize * width as usize + (left + sx) as usize) * 4;
                    let weight = u64::from(rgba[at + 3]) * dx * dy;
                    for (total, value) in sum.iter_mut().zip(&rgba[at..at + 3]) {
                        *total += u64::from(*value) * weight;
                    }
                    alpha += weight;
                }
            }
            for total in sum {
                out.push((total + alpha / 2).checked_div(alpha).unwrap_or(0) as u8);
            }
            out.push(((alpha + area / 2) / area) as u8);
        }
    }
    Image {
        width: out_w,
        height: out_h,
        rgba: out,
    }
}

/// The signature image in a PNG or JPEG file's bytes.
///
/// # Errors
///
/// [`INVALID`] for what [`dimensions`] refuses and for a file the decoder
/// does not read whole, or a sentence saying that the image shows nothing.
pub fn decode(bytes: &[u8]) -> Result<Image, String> {
    let size = dimensions(bytes)?;
    let rgba = if bytes.starts_with(&PNG) {
        png(bytes, size, INVALID)?.0
    } else {
        jpeg(bytes, size, INVALID)?.0
    };
    // An image with nothing visible keeps its whole box, and is refused with
    // one that scaling averaged away: `valid` wants a pixel that shows.
    let visible = trimmed(size.0, size.1, &rgba).unwrap_or([0, 0, size.0, size.1]);
    let image = scaled(size.0, &rgba, visible);
    if !image.valid() {
        return Err(CLEAR.into());
    }
    Ok(image)
}

/// The size a picture is held at: its own when it fits, otherwise the largest
/// with the same proportions inside `PICTURE_SIDE` a side and
/// `PICTURE_PIXELS` in all. Rounded down, so the product cannot round up past
/// the limit, and never larger than the picture.
#[must_use]
pub fn placed_size(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (f64::from(width), f64::from(height));
    let side = f64::from(crate::signature::PICTURE_SIDE);
    let scale = (side / w)
        .min(side / h)
        .min((crate::signature::PICTURE_PIXELS as f64 / (w * h)).sqrt())
        .min(1.);
    (
        ((w * scale).floor() as u32).max(1),
        ((h * scale).floor() as u32).max(1),
    )
}

/// Turns a raster upright by its EXIF orientation, 1 to 8, as a viewer shows
/// the photograph. 5 to 8 swap the sides.
#[must_use]
pub fn oriented(image: Image, orientation: u8) -> Image {
    if !(2..=8).contains(&orientation) {
        return image;
    }
    let (w, h) = (image.width as usize, image.height as usize);
    let swapped = orientation >= 5;
    let (out_w, out_h) = if swapped { (h, w) } else { (w, h) };
    let mut rgba = vec![0; image.rgba.len()];
    for y in 0..out_h {
        for x in 0..out_w {
            // Which source pixel lands at (x, y): the EXIF table, read as
            // where each corner goes.
            let (sx, sy) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let from = (sy * w + sx) * 4;
            let to = (y * out_w + x) * 4;
            rgba[to..to + 4].copy_from_slice(&image.rgba[from..from + 4]);
        }
    }
    Image {
        width: out_w as u32,
        height: out_h as u32,
        rgba,
    }
}

/// A picture in a PNG or JPEG file's bytes, upright and scaled to
/// [`placed_size`]: what a page holds.
///
/// [`decode`]'s path with [`PICTURE`]'s limits, no trimming, and the picture's
/// EXIF orientation applied, since a photograph from a phone is usually
/// stored on its side.
///
/// # Errors
///
/// `PICTURE.invalid` for what the grammar or the decoder refuses, and
/// [`CLEAR`] for a picture with nothing to see.
pub fn decode_picture(bytes: &[u8]) -> Result<Image, String> {
    Ok(placed_picture(bytes)?.0)
}

/// The decoded pixels and their upright display width divided by height.
///
/// # Errors
/// Returns the same input and decoder refusals as [`decode_picture`].
pub fn placed_picture(bytes: &[u8]) -> Result<(Image, f64), String> {
    let size = dimensions_within(bytes, &PICTURE)?;
    let (rgba, orientation, pixel_aspect) = if bytes.starts_with(&PNG) {
        png(bytes, size, PICTURE.invalid)?
    } else {
        jpeg(bytes, size, PICTURE.invalid)?
    };
    let image = averaged(
        size.0,
        &rgba,
        [0, 0, size.0, size.1],
        placed_size(size.0, size.1),
    );
    let image = oriented(image, orientation);
    if !image.valid_picture() {
        return Err(CLEAR.into());
    }
    let aspect = f64::from(size.0) / f64::from(size.1) * pixel_aspect;
    let upright_aspect = if orientation >= 5 {
        aspect.recip()
    } else {
        aspect
    };
    Ok((image, upright_aspect))
}

#[cfg(test)]
mod tests;
