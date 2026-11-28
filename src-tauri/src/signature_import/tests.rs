use super::*;

const RGB: &[u8] = include_bytes!("../textedit/images/synthetic-rgb.jpg");
const GRAY: &[u8] = include_bytes!("../textedit/images/synthetic-gray.jpg");
const PROGRESSIVE: &[u8] = include_bytes!("../textedit/images/synthetic-progressive.jpg");

fn encoded(
    width: u32,
    height: u32,
    color: png::ColorType,
    depth: png::BitDepth,
    data: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    if color == png::ColorType::Indexed {
        encoder.set_palette(vec![255, 0, 0, 0, 0, 255]);
        encoder.set_trns(vec![255, 0]);
    }
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    out
}

fn rgba(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let data: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| pixel(x, y))
        .collect();
    encoded(
        width,
        height,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &data,
    )
}

#[test]
fn a_png_is_trimmed_to_what_it_shows_and_keeps_its_pixels() {
    // A 3 by 2 mark inside a transparent 10 by 8 image.
    let mark = |x: u32, y: u32| (4..7).contains(&x) && (3..5).contains(&y);
    let image = decode(&rgba(10, 8, |x, y| {
        if mark(x, y) {
            [10 * x as u8, 20 * y as u8, 7, 200]
        } else {
            [255, 255, 255, 0]
        }
    }))
    .unwrap();
    assert_eq!((image.width, image.height), (3, 2));
    assert_eq!(
        image.rgba,
        [
            [40, 60, 7, 200],
            [50, 60, 7, 200],
            [60, 60, 7, 200],
            [40, 80, 7, 200],
            [50, 80, 7, 200],
            [60, 80, 7, 200],
        ]
        .concat()
    );
    assert!(image.valid());
}

#[test]
fn a_large_image_is_scaled_to_fit_512_by_256_and_never_up() {
    for ((width, height), expected) in [
        ((1024, 256), (512, 128)),
        ((100, 600), (43, 256)),
        ((2000, 1500), (341, 256)),
        ((512, 256), (512, 256)),
        ((7, 5), (7, 5)),
    ] {
        let image = decode(&rgba(width, height, |_, _| [30, 60, 90, 255])).unwrap();
        assert_eq!((image.width, image.height), expected, "{width}x{height}");
        assert!(image.valid());
        assert!(image.rgba.chunks_exact(4).all(|p| p == [30, 60, 90, 255]));
    }
    // An average weighted by alpha: opaque red beside transparent blue is
    // half-transparent red, not purple.
    let image = decode(&rgba(1024, 2, |x, y| {
        if (x + y) % 2 == 0 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 0]
        }
    }))
    .unwrap();
    assert_eq!((image.width, image.height), (512, 1));
    assert!(image.rgba.chunks_exact(4).all(|p| p == [255, 0, 0, 128]));
}

#[test]
fn every_png_colour_type_and_depth_is_read_as_straight_rgba() {
    use png::{
        BitDepth::{Eight, Sixteen},
        ColorType,
    };
    for (color, depth, data, expected) in [
        (
            ColorType::Rgb,
            Eight,
            vec![1, 2, 3, 4, 5, 6],
            vec![1, 2, 3, 255, 4, 5, 6, 255],
        ),
        (
            ColorType::Grayscale,
            Eight,
            vec![9, 200],
            vec![9, 9, 9, 255, 200, 200, 200, 255],
        ),
        (
            ColorType::GrayscaleAlpha,
            Eight,
            vec![9, 50, 200, 60],
            vec![9, 9, 9, 50, 200, 200, 200, 60],
        ),
        (
            ColorType::Indexed,
            Eight,
            vec![0, 0],
            vec![255, 0, 0, 255, 255, 0, 0, 255],
        ),
        (
            ColorType::Rgba,
            Sixteen,
            vec![
                0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xff, 0xff, 0, 1, 0, 2, 0, 3, 0x80, 0,
            ],
            vec![0x12, 0x56, 0x9a, 0xff, 0, 0, 0, 0x80],
        ),
    ] {
        let image = decode(&encoded(2, 1, color, depth, &data)).unwrap();
        assert_eq!(image.rgba, expected, "{color:?} {depth:?}");
    }
    // A palette's transparent entry is transparent, and trimmed away.
    let image = decode(&encoded(2, 1, png::ColorType::Indexed, Eight, &[1, 0])).unwrap();
    assert_eq!((image.width, image.rgba), (1, vec![255, 0, 0, 255]));
}

#[test]
fn a_jpeg_is_read_opaque_at_its_own_size() {
    for (name, bytes) in [("rgb", RGB), ("gray", GRAY), ("progressive", PROGRESSIVE)] {
        let (width, height) = dimensions(bytes).unwrap();
        let image = decode(bytes).unwrap();
        assert!(image.valid(), "{name}");
        assert!(image.rgba.chunks_exact(4).all(|p| p[3] == 255), "{name}");
        let scale = (512. / f64::from(width))
            .min(256. / f64::from(height))
            .min(1.);
        assert_eq!(
            (image.width, image.height),
            (
                (f64::from(width) * scale).round() as u32,
                (f64::from(height) * scale).round() as u32
            ),
            "{name}"
        );
    }
    // Not uniform: the pixels are the picture's.
    let image = decode(RGB).unwrap();
    assert!(image
        .rgba
        .chunks_exact(4)
        .any(|p| p[..3] != image.rgba[..3]));
}

#[test]
fn what_the_chooser_refuses_is_refused_before_decoding() {
    let good = rgba(4, 4, |_, _| [1, 2, 3, 255]);
    assert!(decode(&good).is_ok());
    let sized = |width: u32, height: u32| {
        let mut bytes = good.clone();
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        bytes
    };
    let animated = {
        let mut bytes = good[..33].to_vec();
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes.extend_from_slice(b"acTL");
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&good[33..]);
        bytes
    };
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("a PDF", b"%PDF-1.7\n%%EOF\n".to_vec()),
        ("too wide", sized(8193, 1)),
        ("too tall", sized(1, 8193)),
        ("too many pixels", sized(4096, 2049)),
        ("no width", sized(0, 4)),
        ("animated", animated),
        ("cut short", good[..good.len() - 5].to_vec()),
        ("without its end", good[..good.len() - 12].to_vec()),
        ("followed by more", [good.as_slice(), b"more"].concat()),
        ("a cut JPEG", RGB[..RGB.len() - 2].to_vec()),
        ("a JPEG followed by more", [RGB, b"more"].concat()),
        ("a JPEG with no scan", RGB[..20].to_vec()),
    ];
    for (name, bytes) in cases {
        assert_eq!(dimensions(&bytes).unwrap_err(), INVALID, "{name}");
        assert_eq!(decode(&bytes).unwrap_err(), INVALID, "{name}");
    }
    // The largest sizes that pass the header are still images to try.
    assert_eq!(dimensions(&sized(8192, 1)).unwrap(), (8192, 1));
    assert_eq!(dimensions(&sized(4096, 2048)).unwrap(), (4096, 2048));
    // The byte limit is the chooser's 10 MB: a sound PNG made that large by
    // a comment chunk is refused for its size alone. Control: one byte under.
    let commented = |total: usize| {
        let body = total - good.len() - 12;
        let mut bytes = good[..good.len() - 12].to_vec();
        bytes.extend_from_slice(&(body as u32).to_be_bytes());
        bytes.extend_from_slice(b"tEXt");
        bytes.resize(bytes.len() + body + 4, 0);
        bytes.extend_from_slice(&good[good.len() - 12..]);
        bytes
    };
    assert_eq!(dimensions(&commented(MAX_BYTES as usize)).unwrap(), (4, 4));
    assert_eq!(
        dimensions(&commented(MAX_BYTES as usize + 1)).unwrap_err(),
        INVALID
    );
}

#[test]
fn a_file_the_header_passes_and_the_decoder_does_not_is_refused() {
    // Damaged pixel data under a sound chunk grammar.
    let mut bytes = rgba(64, 64, |x, y| [x as u8, y as u8, 3, 255]);
    let data = bytes.windows(4).position(|w| w == b"IDAT").unwrap() + 4;
    for byte in &mut bytes[data + 2..data + 12] {
        *byte ^= 0x5a;
    }
    assert!(dimensions(&bytes).is_ok());
    assert_eq!(decode(&bytes).unwrap_err(), INVALID);
    // A header that states another size than the pixels have.
    let mut bytes = rgba(4, 4, |_, _| [1, 2, 3, 255]);
    bytes[19] = 5;
    assert_eq!(dimensions(&bytes).unwrap(), (5, 4));
    assert_eq!(decode(&bytes).unwrap_err(), INVALID);
    // Something to draw that scaling averages away: one faint pixel in a
    // large picture. The result would be a raster that shows nothing.
    let faint = rgba(2048, 1024, |x, y| [9, 9, 9, u8::from(x == 5 && y == 5)]);
    assert!(decode(&faint).is_ok());
    let faint = rgba(2048, 1024, |x, y| {
        [
            9,
            9,
            9,
            u8::from((x == 5 && y == 5) || (x == 2000 && y == 1000)),
        ]
    });
    assert_eq!(decode(&faint).unwrap_err(), CLEAR);
    // Nothing to draw.
    let clear = rgba(4, 4, |_, _| [9, 9, 9, 0]);
    assert!(decode(&clear)
        .unwrap_err()
        .contains("transparent everywhere"));
}

// One file of headers, read here and by `signature.test.ts`: the chooser's
// reader and this one take the same files and read the same size from them.
// A limit or a rule changed on one side alone fails that side's test.
#[test]
fn the_shared_headers_are_read_as_the_chooser_reads_them() {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Part {
        Zeros(usize),
        Hex(String),
    }
    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        parts: Vec<Part>,
        size: Option<(u32, u32)>,
    }
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../testdata/signature/headers.json")).unwrap();
    let (mut read, mut refused) = (0, 0);
    for case in &cases {
        let mut bytes = Vec::new();
        for part in &case.parts {
            match part {
                Part::Zeros(count) => bytes.resize(bytes.len() + count, 0),
                Part::Hex(hex) => bytes.extend(
                    (0..hex.len())
                        .step_by(2)
                        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap()),
                ),
            }
        }
        match case.size {
            Some(size) => {
                assert_eq!(dimensions(&bytes), Ok(size), "{}", case.name);
                read += 1;
            }
            None => {
                assert_eq!(dimensions(&bytes), Err(INVALID.into()), "{}", case.name);
                refused += 1;
            }
        }
    }
    // A file that lost its cases would compare nothing and pass.
    assert_eq!((read, refused), (10, 36));
}

#[test]
fn a_picture_keeps_its_size_up_to_a_pages_limits_and_its_proportions_past_them() {
    use crate::signature::{PICTURE_PIXELS, PICTURE_SIDE};
    assert_eq!(placed_size(600, 300), (600, 300));
    assert_eq!(placed_size(1, 1), (1, 1));
    // The side limit, and the pixel limit, each the one that binds.
    assert_eq!(placed_size(8192, 2048), (PICTURE_SIDE, 1024));
    for (w, h) in [(4000, 3000), (16384, 16384), (16384, 40), (3000, 4000)] {
        let (pw, ph) = placed_size(w, h);
        assert!(pw <= PICTURE_SIDE && ph <= PICTURE_SIDE, "{w} x {h}");
        assert!(pw as usize * ph as usize <= PICTURE_PIXELS, "{w} x {h}");
        let (want, got) = (f64::from(w) / f64::from(h), f64::from(pw) / f64::from(ph));
        assert!(
            (want - got).abs() / want < 0.01,
            "{w} x {h} became {pw} x {ph}"
        );
    }
}

#[test]
fn every_exif_orientation_turns_the_pixels_upright() {
    // Two columns, three rows, each pixel its own number in red.
    let image = Image {
        width: 2,
        height: 3,
        rgba: (0..6).flat_map(|n| [n, 0, 0, 255]).collect(),
    };
    let reds = |image: &Image| {
        (
            image.width,
            image.height,
            image.rgba.chunks_exact(4).map(|p| p[0]).collect::<Vec<_>>(),
        )
    };
    // 0 1        The source, row by row. Each answer is the picture as a
    // 2 3        viewer shows it, per the EXIF table.
    // 4 5
    let want: [(u32, u32, Vec<u8>); 8] = [
        (2, 3, vec![0, 1, 2, 3, 4, 5]),
        (2, 3, vec![1, 0, 3, 2, 5, 4]),
        (2, 3, vec![5, 4, 3, 2, 1, 0]),
        (2, 3, vec![4, 5, 2, 3, 0, 1]),
        (3, 2, vec![0, 2, 4, 1, 3, 5]),
        (3, 2, vec![4, 2, 0, 5, 3, 1]),
        (3, 2, vec![5, 3, 1, 4, 2, 0]),
        (3, 2, vec![1, 3, 5, 0, 2, 4]),
    ];
    for (orientation, want) in (1..=8).zip(want) {
        assert_eq!(
            reds(&oriented(image.clone(), orientation)),
            want,
            "orientation {orientation}"
        );
    }
    // A value outside the table leaves the picture as it is.
    assert_eq!(reds(&oriented(image.clone(), 9)), reds(&image));
}

#[test]
fn a_picture_file_is_read_with_a_pictures_limits() {
    // Past a signature's 512 by 256 and kept whole as a picture.
    let wide = rgba(600, 300, |x, _| [x as u8, 0, 0, 255]);
    let image = decode_picture(&wide).unwrap();
    assert_eq!((image.width, image.height), (600, 300));
    assert!(image.valid_picture());
    // Not trimmed: a picture's transparent margin is part of it.
    let framed = rgba(10, 10, |x, y| {
        [
            9,
            9,
            9,
            if (3..7).contains(&x) && (3..7).contains(&y) {
                255
            } else {
                0
            },
        ]
    });
    assert_eq!(
        decode_picture(&framed).map(|i| (i.width, i.height)),
        Ok((10, 10))
    );
    // Nothing to see, and a header past the picture limits.
    assert_eq!(
        decode_picture(&rgba(4, 4, |_, _| [0; 4])),
        Err(CLEAR.into())
    );
    let mut huge = rgba(4, 4, |_, _| [1, 2, 3, 255]);
    huge[16..20].copy_from_slice(&16385_u32.to_be_bytes());
    assert_eq!(decode_picture(&huge), Err(PICTURE.invalid.into()));
}

#[test]
fn placed_jpeg_converts_its_embedded_profile_and_stays_opaque() {
    use moxcms::ColorProfile;
    fn profiled(jpeg: &[u8], profile: ColorProfile) -> Image {
        let bytes = profile.encode().unwrap();
        let payload = [b"ICC_PROFILE\0\x01\x01".as_slice(), &bytes].concat();
        let length = u16::try_from(payload.len() + 2).unwrap().to_be_bytes();
        let jpeg = [&jpeg[..2], &[0xff, 0xe2], &length, &payload, &jpeg[2..]].concat();
        decode_picture(&jpeg).unwrap()
    }
    let original = decode_picture(RGB).unwrap();
    let srgb = profiled(RGB, ColorProfile::new_srgb());
    let adobe = profiled(RGB, ColorProfile::new_adobe_rgb());
    assert!(original
        .rgba
        .iter()
        .zip(&srgb.rgba)
        .all(|(a, b)| a.abs_diff(*b) <= 1));
    assert!(original
        .rgba
        .iter()
        .zip(&adobe.rgba)
        .any(|(a, b)| a.abs_diff(*b) > 8));
    for image in [
        srgb,
        adobe,
        profiled(GRAY, ColorProfile::new_gray_with_gamma(1.0)),
    ] {
        assert!(image.rgba.chunks_exact(4).all(|p| p[3] == 255));
    }
}

#[test]
fn a_photograph_stored_on_its_side_is_turned_upright() {
    // The fixture with an EXIF segment saying "turn a quarter clockwise" (6),
    // put straight after the start marker as a camera puts it.
    let tiff: &[u8] = &[
        b'I', b'I', 42, 0, 8, 0, 0, 0, // little endian, directory at 8
        1, 0, // one entry
        0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, // Orientation, SHORT, 1, 6
        0, 0, 0, 0, // no next directory
    ];
    let payload = [b"Exif\0\0".as_slice(), tiff].concat();
    let mut turned = RGB[..2].to_vec();
    turned.extend_from_slice(&[0xff, 0xe1]);
    turned.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    turned.extend_from_slice(&payload);
    turned.extend_from_slice(&RGB[2..]);
    assert_eq!(
        crate::imagepages::jpeg_facts(&turned).unwrap().orientation,
        6
    );
    let upright = decode_picture(RGB).unwrap();
    assert_eq!(
        decode_picture(&turned).unwrap(),
        oriented(upright.clone(), 6)
    );
    // The control: a fixture the turn leaves unchanged could not show it.
    assert_ne!(oriented(upright.clone(), 6), upright);
}

#[test]
fn placed_png_converts_calibrated_samples_to_srgb_and_preserves_alpha() {
    fn place(info: png::Info<'_>, samples: &[u8]) -> [u8; 4] {
        let mut bytes = Vec::new();
        png::Encoder::with_info(&mut bytes, info)
            .unwrap()
            .write_header()
            .unwrap()
            .write_image_data(samples)
            .unwrap();
        decode_picture(&bytes).unwrap().rgba.try_into().unwrap()
    }
    let mut info = png::Info::with_size(1, 1);
    info.color_type = png::ColorType::GrayscaleAlpha;
    info.source_gamma = Some(png::ScaledFloat::new(1.0));
    let gray = place(info.clone(), &[128, 91]);
    assert!(gray[..3].iter().all(|v| v.abs_diff(188) <= 1), "{gray:?}");
    assert_eq!(gray[3], 91);

    info.color_type = png::ColorType::Rgba;
    info.source_chromaticities = Some(png::SourceChromaticities::new(
        (0.3127, 0.3290),
        (0.15, 0.06),
        (0.30, 0.60),
        (0.64, 0.33),
    ));
    let blue = place(info.clone(), &[128, 0, 0, 91]);
    assert!(
        blue[0] <= 1 && blue[1] <= 1 && blue[2].abs_diff(188) <= 1,
        "{blue:?}"
    );
    assert_eq!(blue[3], 91);

    // The same samples tagged with an sRGB ICC profile keep their red,
    // despite both fallback chunks specifying linear samples and swapped primaries.
    info.icc_profile = Some(moxcms::ColorProfile::new_srgb().encode().unwrap().into());
    let srgb = place(info, &[128, 0, 0, 91]);
    assert!(
        srgb[0].abs_diff(128) <= 1 && srgb[1] <= 1 && srgb[2] <= 1,
        "{srgb:?}"
    );
    assert_eq!(srgb[3], 91);
}

#[test]
fn fractional_resizing_weights_both_the_ink_and_its_opacity_by_area() {
    let image = decode(&rgba(513, 1, |x, _| {
        if x == 0 {
            [0, 0, 0, 255]
        } else {
            [255; 4]
        }
    }))
    .unwrap();
    assert_eq!(image.width, 512);
    assert_eq!(&image.rgba[..8], &[0, 0, 0, 255, 255, 255, 255, 255]);
    let pixels = [255, 0, 0, 255, 0, 255, 0, 0, 0, 0, 255, 255];
    let scaled = averaged(1, &pixels, [0, 0, 1, 3], (1, 2));
    assert_eq!(scaled.rgba, [255, 0, 0, 170, 0, 0, 255, 170]);
}
