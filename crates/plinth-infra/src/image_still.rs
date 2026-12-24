//! What the panel paints in place of an animated image when the user reduces
//! motion: the first frame of a GIF, an APNG or a WebP, as a still PNG, or an
//! SVG held at its first instant, which stays an SVG. Unlike `image_check`,
//! this decodes pixels and rewrites markup, so it runs only for the template
//! on screen, never while templates load.

use std::io::Cursor;

use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, Frames, ImageFormat};
use plinth_domain::ImageKind;
use quick_xml::escape::{escape, unescape};
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use crate::image_check::SVG_ANIMATIONS;

/// The first frame of an animated GIF, APNG or WebP, composed as the
/// animation shows it and written as a PNG of the image's size. `None` for
/// a JPEG or an SVG, for a PNG without animation, and for bytes the decoder
/// cannot read: the image is then painted as it is.
pub fn first_frame_png(bytes: &[u8], kind: ImageKind) -> Option<Vec<u8>> {
    let frames = frames_of(bytes, kind)?;
    let first = frames.into_iter().next()?.ok()?;
    let mut png = Cursor::new(Vec::new());
    first
        .into_buffer()
        .write_to(&mut png, ImageFormat::Png)
        .ok()?;
    Some(png.into_inner())
}

/// The frames of an animation in `bytes`, if `kind` has them. A PNG
/// without `acTL` gives none.
fn frames_of(bytes: &[u8], kind: ImageKind) -> Option<Frames<'_>> {
    let reader = Cursor::new(bytes);
    Some(match kind {
        ImageKind::Gif => GifDecoder::new(reader).ok()?.into_frames(),
        ImageKind::Png => PngDecoder::new(reader).ok()?.apng().ok()?.into_frames(),
        ImageKind::Webp => WebPDecoder::new(reader).ok()?.into_frames(),
        ImageKind::Jpeg | ImageKind::Svg => return None,
    })
}

/// How many times as long every time of an SVG animation is made. A second
/// of the animation then takes some thirty years, so it stays on its first
/// instant, whatever that is: with a `begin` before 0, already on its way.
const SLOWED: f64 = 1e9;

/// The longest time written, in seconds: the engine counts them in
/// microseconds, in 64 bits.
const LONGEST: f64 = 9e12;

/// The attributes of an SVG animation that hold times.
const SVG_TIMES: [&[u8]; 6] = [b"begin", b"end", b"dur", b"min", b"max", b"repeatDur"];

/// Pauses the CSS animations of an SVG at their first instant. In a cascade
/// layer, and before any of the document's own, it also wins over the
/// author's `!important`, unless a sheet the author linked before the root
/// has it in a layer.
const PAUSED: &str =
    "@layer plinth-still{*,*::before,*::after{animation-play-state:paused!important}}";

/// An animated SVG held at its first instant: the same SVG, with the times
/// of its animations `SLOWED` and a style sheet that pauses its CSS ones. The
/// sheet comes before the root, not in it, so the selectors that count
/// elements (`:nth-child`) still find the author's. Everything else is copied
/// as it is, so it is as sharp as the original and takes the same shape.
/// `None` for bytes that are not well-formed XML in UTF-8 with an `svg` root
/// that holds something: the image is then painted as it is.
pub fn first_instant_svg(bytes: &[u8]) -> Option<Vec<u8>> {
    let whole = std::str::from_utf8(bytes).ok()?;
    let mut still = String::with_capacity(whole.len() + 256);
    // The reader leaves a byte order mark out of its positions, so it is
    // copied apart.
    let text = match whole.strip_prefix('\u{feff}') {
        Some(rest) => {
            still.push('\u{feff}');
            rest
        }
        None => whole,
    };
    let mut reader = Reader::from_str(text);
    // How much of `text` is already in `still`.
    let mut copied = 0;
    let mut depth = 0usize;
    let mut has_root = false;
    loop {
        let start = usize::try_from(reader.buffer_position()).ok()?;
        match reader.read_event().ok()? {
            Event::Start(element) => {
                if depth == 0 {
                    if has_root || element.local_name().as_ref() != b"svg" {
                        return None;
                    }
                    has_root = true;
                    still.push_str(&text[copied..start]);
                    copied = start;
                    still.push_str(&pausing_sheet());
                } else {
                    slow_down(&element, text, &mut copied, &mut still);
                }
                depth += 1;
            }
            Event::Empty(element) => {
                if depth == 0 {
                    return None;
                }
                slow_down(&element, text, &mut copied, &mut still);
            }
            Event::End(_) => depth = depth.checked_sub(1)?,
            Event::Eof => break,
            _ => {}
        }
    }
    if !has_root || depth > 0 {
        return None;
    }
    still.push_str(&text[copied..]);
    Some(still.into_bytes())
}

/// The instruction that gives a document the sheet of `PAUSED`, in its own
/// address: every byte that is no letter, digit or `-_.~` as `%XX`.
fn pausing_sheet() -> String {
    let mut sheet = String::from(r#"<?xml-stylesheet type="text/css" href="data:text/css,"#);
    for byte in PAUSED.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            sheet.push(char::from(byte));
        } else {
            sheet.push_str(&format!("%{byte:02X}"));
        }
    }
    sheet.push_str(r#""?>"#);
    sheet
}

/// Copies `text` into `still` up to the last time of `element`, a tag of
/// `text`, with those times `SLOWED`. Nothing if it is no animation.
fn slow_down(element: &BytesStart<'_>, text: &str, copied: &mut usize, still: &mut String) {
    if !SVG_ANIMATIONS.contains(&element.local_name().as_ref()) {
        return;
    }
    for attribute in element.attributes().flatten() {
        if !SVG_TIMES.contains(&attribute.key.as_ref()) {
            continue;
        }
        // The value is a slice of `text`, so its address says where it is.
        let start = attribute.value.as_ptr() as usize - text.as_ptr() as usize;
        let end = start + attribute.value.len();
        still.push_str(&text[*copied..start]);
        still.push_str(&slowed_value(&text[start..end]));
        *copied = end;
    }
}

/// The value of an attribute with its times `SLOWED`, read with its character
/// references (`&#50;s`) resolved. As it is with an entity of the document's
/// own, whose value is not known here.
fn slowed_value(value: &str) -> String {
    match unescape(value) {
        Ok(times) => escape(slowed_times(&times)).into_owned(),
        Err(_) => value.to_string(),
    }
}

/// A list of times, separated by `;`, each `SLOWED`. Of one chained to
/// something else, as `x.end+0.5s`, only the offset is; what is no time,
/// such as `indefinite` or `click`, stays.
fn slowed_times(list: &str) -> String {
    let parts: Vec<String> = list
        .split(';')
        .map(|part| {
            if let Some(time) = seconds(part.trim()) {
                return slowed(time);
            }
            let offset = part
                .rfind(['+', '-'])
                .and_then(|at| Some((at + 1, seconds(part[at + 1..].trim())?)));
            match offset {
                Some((at, time)) => format!("{}{}", &part[..at], slowed(time)),
                None => part.to_string(),
            }
        })
        .collect();
    parts.join(";")
}

fn slowed(time: f64) -> String {
    format!("{:.0}s", (time * SLOWED).clamp(-LONGEST, LONGEST))
}

/// The seconds of a time as SMIL writes it: `2s`, `300ms`, `1.5min`, `1h`,
/// `2`, `00:02` or `01:02:03.5`, with an optional sign. `None` if it is none.
fn seconds(time: &str) -> Option<f64> {
    let (sign, time) = match time.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, time.strip_prefix('+').unwrap_or(time)),
    };
    if time.contains(':') {
        let fields: Vec<f64> = time.split(':').map(number).collect::<Option<_>>()?;
        return (fields.len() <= 3)
            .then(|| sign * fields.iter().fold(0.0, |total, field| total * 60.0 + field));
    }
    // `ms` before `s`, which also ends it.
    let units = [("ms", 0.001), ("min", 60.0), ("h", 3600.0), ("s", 1.0)];
    let (value, unit) = units
        .iter()
        .find_map(|(unit, length)| Some((time.strip_suffix(unit)?, *length)))
        .unwrap_or((time, 1.0));
    Some(sign * number(value)? * unit)
}

/// A number of digits with an optional point, and nothing `f64` reads
/// besides: no sign, exponent, `inf` or `nan`.
fn number(text: &str) -> Option<f64> {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'.')
        .then(|| text.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_check::test_images::{chunk, idat, ihdr, jpeg, png, png_from, vp8x, webp};
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame, ImageFormat, Rgba, RgbaImage};

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
    const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

    /// The pixels of `png`, which must be a PNG.
    fn pixels_of(png: &[u8]) -> RgbaImage {
        image::load_from_memory_with_format(png, ImageFormat::Png)
            .expect("a PNG")
            .to_rgba8()
    }

    /// Whether every pixel of `image` is `colour`.
    fn all(image: &RgbaImage, colour: Rgba<u8>) -> bool {
        image.pixels().all(|p| *p == colour)
    }

    /// A GIF of 4 × 4 in two frames, red then blue, played forever, made by
    /// the GIF encoder of `image`.
    fn red_then_blue_gif() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut out);
            encoder.set_repeat(Repeat::Infinite).unwrap();
            for colour in [RED, BLUE] {
                let frame = Frame::from_parts(
                    RgbaImage::from_pixel(4, 4, colour),
                    0,
                    0,
                    Delay::from_numer_denom_ms(100, 1),
                );
                encoder.encode_frame(frame).unwrap();
            }
        }
        out
    }

    fn adler32(bytes: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in bytes {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    /// The rows of a `side` × `side` RGBA image all of `colour`, with no
    /// filter, as one stored zlib block.
    fn zlib_of(side: u32, colour: Rgba<u8>) -> Vec<u8> {
        let row: Vec<u8> = std::iter::once(0u8)
            .chain((0..side).flat_map(|_| colour.0))
            .collect();
        let raw: Vec<u8> = (0..side).flat_map(|_| row.clone()).collect();
        let len = u16::try_from(raw.len()).unwrap();
        let mut zlib = vec![0x78, 0x01, 1];
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw);
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        zlib
    }

    /// An `fcTL` of number `sequence` for a frame of the whole `side` ×
    /// `side` canvas, shown a tenth of a second, replacing what was there.
    fn fctl(sequence: u32, side: u32) -> Vec<u8> {
        let mut data = sequence.to_be_bytes().to_vec();
        data.extend_from_slice(&side.to_be_bytes());
        data.extend_from_slice(&side.to_be_bytes());
        data.extend_from_slice(&[0; 8]);
        data.extend_from_slice(&[0, 1, 0, 10, 0, 0]);
        chunk(b"fcTL", &data)
    }

    /// An APNG of 4 × 4 in two frames, the red of `test_images::idat` in its
    /// `IDAT`, then blue in an `fdAT`, played forever, written chunk by chunk.
    fn red_then_blue_apng() -> Vec<u8> {
        let mut fdat = 2u32.to_be_bytes().to_vec();
        fdat.extend_from_slice(&zlib_of(4, BLUE));
        png_from(&[
            ihdr(4, 4),
            chunk(b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]),
            fctl(0, 4),
            idat(4, 4),
            fctl(1, 4),
            chunk(b"fdAT", &fdat),
            chunk(b"IEND", &[]),
        ])
    }

    /// The `VP8L` chunk of `fixtures/lossless-3x2.webp`, header and all.
    fn lossless_3x2_vp8l() -> Vec<u8> {
        let file = include_bytes!("fixtures/lossless-3x2.webp");
        let mut rest = &file[12..];
        while rest.len() >= 8 {
            let len = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
            let padded = 8 + len + len % 2;
            if &rest[..4] == b"VP8L" {
                return rest[..padded].to_vec();
            }
            rest = &rest[padded..];
        }
        panic!("no VP8L in the fixture");
    }

    /// An animated WebP of 3 × 2: the image of `fixtures/lossless-3x2.webp`
    /// as each of two `ANMF` frames, after its `ANIM`, played forever.
    fn animated_webp() -> Vec<u8> {
        let image = lossless_3x2_vp8l();
        let mut anmf = vec![0; 6];
        anmf.extend_from_slice(&2u32.to_le_bytes()[..3]);
        anmf.extend_from_slice(&1u32.to_le_bytes()[..3]);
        anmf.extend_from_slice(&100u32.to_le_bytes()[..3]);
        anmf.push(0);
        anmf.extend_from_slice(&image);
        webp(&[
            (b"VP8X", vp8x(0x02, 3, 2)),
            (b"ANIM", vec![0, 0, 0, 0, 0, 0]),
            (b"ANMF", anmf.clone()),
            (b"ANMF", anmf),
        ])
    }

    #[test]
    fn the_first_frame_of_an_animated_gif_is_its_first_colour() {
        let still = first_frame_png(&red_then_blue_gif(), ImageKind::Gif).expect("a still");
        let image = pixels_of(&still);
        assert_eq!(image.dimensions(), (4, 4));
        assert!(all(&image, RED), "{:?}", image.get_pixel(0, 0));
    }

    #[test]
    fn the_first_frame_of_an_apng_is_its_first_colour() {
        let still = first_frame_png(&red_then_blue_apng(), ImageKind::Png).expect("a still");
        let image = pixels_of(&still);
        assert_eq!(image.dimensions(), (4, 4));
        // The red of `test_images::idat`.
        assert!(
            all(&image, Rgba([200, 40, 40, 255])),
            "{:?}",
            image.get_pixel(0, 0)
        );
    }

    #[test]
    fn the_first_frame_of_an_animated_webp_has_its_size() {
        let bytes = animated_webp();
        let still = first_frame_png(&bytes, ImageKind::Webp).expect("a still");
        let image = pixels_of(&still);
        assert_eq!(image.dimensions(), (3, 2));
        // The pixels of the fixture itself, decoded as a still WebP.
        let fixture = image::load_from_memory_with_format(
            include_bytes!("fixtures/lossless-3x2.webp"),
            ImageFormat::WebP,
        )
        .unwrap()
        .to_rgba8();
        assert_eq!(image, fixture);
    }

    #[test]
    fn a_still_png_a_jpeg_and_an_svg_have_no_first_frame() {
        let svg =
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><animate/></svg>"#;
        assert_eq!(first_frame_png(&png(4, 4), ImageKind::Png), None);
        assert_eq!(first_frame_png(&jpeg(0xC0, 8, 4, 4), ImageKind::Jpeg), None);
        assert_eq!(first_frame_png(svg, ImageKind::Svg), None);
        // Whatever the bytes, a JPEG or an SVG is never decoded.
        assert_eq!(first_frame_png(&red_then_blue_gif(), ImageKind::Jpeg), None);
        assert_eq!(first_frame_png(&red_then_blue_gif(), ImageKind::Svg), None);
    }

    #[test]
    fn broken_bytes_have_no_first_frame() {
        let gif = red_then_blue_gif();
        let apng = red_then_blue_apng();
        let webp = animated_webp();
        let at = |bytes: &[u8], mark: &[u8]| {
            bytes
                .windows(mark.len())
                .position(|w| w == mark)
                .expect("the mark")
        };
        // Cut inside the first frame's pixels: the header reads, the frame does not.
        let gif_frame = at(&gif, &[0x2C, 0, 0, 0, 0, 4, 0, 4, 0]) + 12;
        let apng_frame = at(&apng, b"IDAT") + 10;
        let webp_frame = at(&webp, b"VP8L") + 12;
        for (bytes, kind) in [
            (&gif[..20], ImageKind::Gif),
            (&apng[..60], ImageKind::Png),
            (&webp[..40], ImageKind::Webp),
            (&gif[..gif_frame], ImageKind::Gif),
            (&apng[..apng_frame], ImageKind::Png),
            (&webp[..webp_frame], ImageKind::Webp),
            (&b"not an image"[..], ImageKind::Gif),
            (&b"not an image"[..], ImageKind::Png),
            (&b"not an image"[..], ImageKind::Webp),
            (&gif[..], ImageKind::Png),
        ] {
            assert_eq!(first_frame_png(bytes, kind), None, "{kind:?}");
        }
    }

    /// The instruction that pauses the CSS of an SVG, over any of its own:
    /// `@layer plinth-still{*,*::before,*::after{animation-play-state:paused!important}}`
    /// as a style sheet in a `data:` URL.
    const PAUSE: &str = r#"<?xml-stylesheet type="text/css" href="data:text/css,%40layer%20plinth-still%7B%2A%2C%2A%3A%3Abefore%2C%2A%3A%3Aafter%7Banimation-play-state%3Apaused%21important%7D%7D"?>"#;

    /// The first instant of `svg`, as text.
    fn first_instant(svg: &str) -> Option<String> {
        first_instant_svg(svg.as_bytes()).map(|still| String::from_utf8(still).expect("UTF-8"))
    }

    #[test]
    fn an_svg_animation_is_slowed_to_its_first_instant() {
        // Each animation as written, and as it comes out: every time in
        // seconds, a thousand million times as long, and nothing else changed.
        for (written, slowed) in [
            // Each unit, and none, which is seconds.
            (r#"<animate dur="2s"/>"#, r#"<animate dur="2000000000s"/>"#),
            (r#"<animate dur="2"/>"#, r#"<animate dur="2000000000s"/>"#),
            (
                r#"<animate dur="300ms"/>"#,
                r#"<animate dur="300000000s"/>"#,
            ),
            (
                r#"<animate dur="1min"/>"#,
                r#"<animate dur="60000000000s"/>"#,
            ),
            (
                r#"<animate dur="1h"/>"#,
                r#"<animate dur="3600000000000s"/>"#,
            ),
            // The clock forms.
            (
                r#"<animate dur="00:02"/>"#,
                r#"<animate dur="2000000000s"/>"#,
            ),
            (
                r#"<animate dur="01:02:03"/>"#,
                r#"<animate dur="3723000000000s"/>"#,
            ),
            // With decimals.
            (
                r#"<animate dur="1.5s"/>"#,
                r#"<animate dur="1500000000s"/>"#,
            ),
            (
                r#"<animate dur="0.5min"/>"#,
                r#"<animate dur="30000000000s"/>"#,
            ),
            (
                r#"<animate dur="00:02.5"/>"#,
                r#"<animate dur="2500000000s"/>"#,
            ),
            (
                r#"<animate dur="01:02:03.5"/>"#,
                r#"<animate dur="3723500000000s"/>"#,
            ),
            // A begin before the image loads: it shows the same instant.
            (
                r#"<animate begin="-1.5s" dur="2s"/>"#,
                r#"<animate begin="-1500000000s" dur="2000000000s"/>"#,
            ),
            (
                r#"<animate begin="0s" dur="2s" end="5s"/>"#,
                r#"<animate begin="0s" dur="2000000000s" end="5000000000s"/>"#,
            ),
            // Lists, each part on its own.
            (
                r#"<animate begin="-1s;300ms;00:02" end="1s;4s"/>"#,
                r#"<animate begin="-1000000000s;300000000s;2000000000s" end="1000000000s;4000000000s"/>"#,
            ),
            // Chained to another animation: only the offset is a time.
            (
                r#"<animate begin="x.begin+0.2s" end="x.end-1s"/>"#,
                r#"<animate begin="x.begin+200000000s" end="x.end-1000000000s"/>"#,
            ),
            (
                r#"<animate begin="0s;x.end+0.5s;click;x.end"/>"#,
                r#"<animate begin="0s;x.end+500000000s;click;x.end"/>"#,
            ),
            // With character references, read as what they stand for.
            (
                r#"<animate dur="&#50;s"/>"#,
                r#"<animate dur="2000000000s"/>"#,
            ),
            (
                r#"<animate dur="&#x32;s"/>"#,
                r#"<animate dur="2000000000s"/>"#,
            ),
            // An entity stays, whether the document declares it or not.
            (r#"<animate dur="&d;"/>"#, r#"<animate dur="&d;"/>"#),
            (
                r#"<animate dur="&unknown;"/>"#,
                r#"<animate dur="&unknown;"/>"#,
            ),
            // What is no time stays.
            (
                r#"<animate begin="indefinite" dur="indefinite" end="click"/>"#,
                r#"<animate begin="indefinite" dur="indefinite" end="click"/>"#,
            ),
            // The other attributes stay, whatever they look like.
            (
                r#"<animate attributeName="x" values="0;10;0" keyTimes="0;0.5;1" dur="2s" repeatCount="3"/>"#,
                r#"<animate attributeName="x" values="0;10;0" keyTimes="0;0.5;1" dur="2000000000s" repeatCount="3"/>"#,
            ),
            // Every animation, by its local name, empty or not.
            (
                r#"<animateTransform type="rotate" from="0" to="360" dur="2s"/>"#,
                r#"<animateTransform type="rotate" from="0" to="360" dur="2000000000s"/>"#,
            ),
            (
                r##"<animateMotion dur="2s"><mpath href="#p"/></animateMotion>"##,
                r##"<animateMotion dur="2000000000s"><mpath href="#p"/></animateMotion>"##,
            ),
            (
                r#"<set attributeName="x" to="2" begin="1s"/>"#,
                r#"<set attributeName="x" to="2" begin="1000000000s"/>"#,
            ),
            (
                r#"<s:animate xmlns:s="http://www.w3.org/2000/svg" dur="2s"/>"#,
                r#"<s:animate xmlns:s="http://www.w3.org/2000/svg" dur="2000000000s"/>"#,
            ),
        ] {
            let doctype = r#"<!DOCTYPE svg [<!ENTITY d "2s">]>"#;
            let root = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">"#;
            assert_eq!(
                first_instant(&format!("{doctype}{root}<rect>{written}</rect></svg>")),
                Some(format!("{doctype}{PAUSE}{root}<rect>{slowed}</rect></svg>")),
                "{written}"
            );
        }
    }

    #[test]
    fn every_time_of_an_svg_animation_is_slowed() {
        for (written, slowed) in [
            // What ends or cuts an animation grows with it, or it would stop.
            (
                r#"<animate dur="2s" repeatDur="5s" min="1s" max="3s"/>"#,
                r#"<animate dur="2000000000s" repeatDur="5000000000s" min="1000000000s" max="3000000000s"/>"#,
            ),
            // Spaces around a time, and a sign that says nothing.
            (
                r#"<animate begin=" +1s ; x.end + 2s"/>"#,
                r#"<animate begin="1000000000s; x.end +2000000000s"/>"#,
            ),
            // A dash in a name is no sign, and these are no numbers.
            (
                r#"<animate begin="my-bar.end;inf;1e3;s"/>"#,
                r#"<animate begin="my-bar.end;inf;1e3;s"/>"#,
            ),
            // An entity of the document's own is not known, so nothing of its value is touched, and
            // what had to be escaped still is.
            (
                r#"<animate begin="&d;+1s;2s"/>"#,
                r#"<animate begin="&d;+1s;2s"/>"#,
            ),
            (
                r#"<animate begin="a&amp;b.end+1s"/>"#,
                r#"<animate begin="a&amp;b.end+1000000000s"/>"#,
            ),
            // Never past what the engine counts.
            (
                r#"<animate dur="99h"/>"#,
                r#"<animate dur="9000000000000s"/>"#,
            ),
        ] {
            let root = r#"<svg xmlns="http://www.w3.org/2000/svg">"#;
            assert_eq!(
                first_instant(&format!("{root}{written}</svg>")),
                Some(format!("{PAUSE}{root}{slowed}</svg>")),
                "{written}"
            );
        }
    }

    #[test]
    fn the_css_of_an_svg_is_paused_from_outside_its_root() {
        let css = "@keyframes a{to{opacity:0}}rect{animation:a 1s infinite}";
        // Nothing goes inside the root, with a prefix or without: an element
        // there would move the author's selectors by position.
        for svg in [
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><style>{css}</style></svg>"#
            ),
            format!(
                r#"<svg:svg xmlns:svg="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><svg:style>{css}</svg:style></svg:svg>"#
            ),
        ] {
            assert_eq!(first_instant(&svg), Some(format!("{PAUSE}{svg}")), "{svg}");
        }
    }

    #[test]
    fn the_rest_of_an_svg_stays_the_same() {
        let before = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!-- made by hand -->\n",
            "<!DOCTYPE svg [<!ENTITY fill \"red\">]>\n",
        );
        // Neither `begin` nor `dur` is a time outside an animation.
        let after = concat!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 4 4\" preserveAspectRatio=\"none\">",
            "\n  <title>Fire &amp; ice &#169; &fill; é</title>\n",
            "  <!-- a <comment> & more -->\n",
            "  <?tool keep=\"1\"?>\n",
            "  <style><![CDATA[g > rect { fill: red } /* & < */]]></style>\n",
            "  <g begin=\"1s\" dur=\"2s\"><rect width='4' height=\"4\" aria-label=\"a &lt; b\"/></g>\n",
            "</svg>\n",
        );
        assert_eq!(
            first_instant(&format!("{before}{after}")),
            Some(format!("{before}{PAUSE}{after}"))
        );
    }

    #[test]
    fn an_svg_with_a_byte_order_mark_has_its_first_instant() {
        let root = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" aria-label="é">"#;
        for before in [
            "",
            r#"<?xml version="1.0"?>"#,
            // With more than one byte where the mark would shift the start of the root.
            "<?tool é?>",
        ] {
            assert_eq!(
                first_instant(&format!(
                    "\u{feff}{before}{root}<animate dur=\"2s\"/></svg>"
                )),
                Some(format!(
                    "\u{feff}{before}{PAUSE}{root}<animate dur=\"2000000000s\"/></svg>"
                )),
                "{before}"
            );
        }
    }

    #[test]
    fn what_is_no_svg_has_no_first_instant() {
        let whole =
            r#"<svg xmlns="http://www.w3.org/2000/svg"><rect><animate dur="1s"/></rect></svg>"#;
        let mut not_utf8 = whole.as_bytes().to_vec();
        let at = whole.find("<rect>").unwrap();
        not_utf8.insert(at, 0xFF);
        for bytes in [
            &b""[..],
            &b"not an image"[..],
            &b"\x89PNG\r\n\x1a\n"[..],
            // In UTF-8 but for one byte.
            &not_utf8[..],
            // Not well formed: cut short, and closed in the wrong order.
            br#"<svg xmlns="http://www.w3.org/2000/svg"><rect><animate dur="1s"/></rect>"#,
            br#"<svg xmlns="http://www.w3.org/2000/svg"><rect><animate dur="1s"/></svg></rect>"#,
            // Another root.
            br#"<html><svg xmlns="http://www.w3.org/2000/svg"><animate dur="1s"/></svg></html>"#,
        ] {
            assert_eq!(
                first_instant_svg(bytes),
                None,
                "{}",
                String::from_utf8_lossy(bytes)
            );
        }
        // The control: the same SVG, whole, has one.
        assert!(first_instant(whole).is_some(), "the whole SVG has one");
    }
}
