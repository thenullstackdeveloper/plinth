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

/// When every animation of a still SVG ends, in the shortest time the engine
/// counts. Then it is held as it was: the picture is the one of the first
/// instant, and nothing of it is left to draw again. Nothing that begins
/// later ever does, since it would end before.
const HELD: &str = "0.000001s";

/// Pauses the CSS animations of an SVG at their first instant. In a cascade
/// layer, and before any of the document's own, it also wins over the
/// author's `!important`, unless a sheet the author linked before the root
/// has it in a layer.
const PAUSED: &str =
    "@layer plinth-still{*,*::before,*::after{animation-play-state:paused!important}}";

/// An animated SVG held at its first instant: the same SVG, with each of its
/// animations ended and held as it starts (`HELD`) and a style sheet that
/// pauses its CSS ones. The sheet comes before the root, not in it, so the
/// selectors that count elements (`:nth-child`) still find the author's.
/// Everything else is copied as it is, so it is as sharp as the original and
/// takes the same shape.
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
                    hold(&element, text, &mut copied, &mut still);
                }
                depth += 1;
            }
            Event::Empty(element) => {
                if depth == 0 {
                    return None;
                }
                hold(&element, text, &mut copied, &mut still);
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

/// Copies `text` into `still` up to the last change of `element`, a tag of
/// `text`, so that it ends and is held as it starts. Nothing if it is no
/// animation.
fn hold(element: &BytesStart<'_>, text: &str, copied: &mut usize, still: &mut String) {
    if !SVG_ANIMATIONS.contains(&element.local_name().as_ref()) {
        return;
    }
    // A name or a value is a slice of `text`, so its address says where it is.
    let place = |slice: &[u8]| {
        let start = slice.as_ptr() as usize - text.as_ptr() as usize;
        start..start + slice.len()
    };
    let mut changes = Vec::new();
    let mut ends = false;
    let mut fills = false;
    for attribute in element.attributes().flatten() {
        let at = place(&attribute.value);
        let value = &text[at.clone()];
        let held = match attribute.key.as_ref() {
            b"begin" => begin_of_its_own(value),
            b"end" => {
                ends = true;
                held_end(value)
            }
            // It would keep the animation going past its end.
            b"min" => Some("0s".to_string()),
            b"fill" => {
                fills = true;
                Some("freeze".to_string())
            }
            _ => None,
        };
        if let Some(held) = held {
            changes.push((at, held));
        }
    }
    let mut missing = String::new();
    if !ends {
        missing.push_str(&format!(r#" end="{HELD}""#));
    }
    if !fills {
        missing.push_str(r#" fill="freeze""#);
    }
    // The attributes come in the order of the tag, after its name.
    let name = place(element.name().as_ref()).end;
    changes.insert(0, (name..name, missing));
    for (at, held) in changes {
        still.push_str(&text[*copied..at.start]);
        still.push_str(&held);
        *copied = at.end;
    }
}

/// The value of a held `end`: what it has at or before the start, for an
/// animation that is over by then, and `HELD`. Only `HELD` if an entity of
/// the document's own hides what it has. `None` if it has nothing after the
/// start: the animation never runs, so it stays as it is.
fn held_end(value: &str) -> Option<String> {
    let value = unescape(value).unwrap_or_default();
    let mut ends: Vec<&str> = value
        .split(';')
        .map(str::trim)
        .filter(|end| seconds(end).is_some_and(|time| time <= 0.0))
        .collect();
    if ends.len() == value.split(';').count() {
        return None;
    }
    ends.push(HELD);
    Some(escape(ends.join(";")).into_owned())
}

/// The value of `begin` without what waits for another animation to end or
/// to repeat, now that all end at once; `indefinite`, which is never, if
/// nothing is left. `None` if it has none, or if an entity of the document's
/// own hides what it has: it stays as it is.
fn begin_of_its_own(value: &str) -> Option<String> {
    let value = unescape(value).ok()?;
    let own: Vec<&str> = value
        .split(';')
        .map(str::trim)
        .filter(|begin| !waits_for_an_end(begin))
        .collect();
    if own.len() == value.split(';').count() {
        return None;
    }
    Some(if own.is_empty() {
        "indefinite".to_string()
    } else {
        escape(own.join(";")).into_owned()
    })
}

/// Whether a `begin` hangs on the end of another animation, as `x.end` or
/// `x.end+1s`, or on a repeat of it, as `x.repeat(2)`.
fn waits_for_an_end(begin: &str) -> bool {
    begin.contains(".repeat(")
        || begin.match_indices(".end").any(|(at, end)| {
            let rest = begin[at + end.len()..].trim_start();
            rest.is_empty() || rest.starts_with(['+', '-'])
        })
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

    /// Checks that the animation `written`, in a document with an entity `d`
    /// of its own, comes out as `still`, and that nothing else changes.
    fn assert_animation(written: &str, still: &str) {
        let doctype = r#"<!DOCTYPE svg [<!ENTITY d "2s">]>"#;
        let root = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">"#;
        assert_eq!(
            first_instant(&format!("{doctype}{root}<rect>{written}</rect></svg>")),
            Some(format!("{doctype}{PAUSE}{root}<rect>{still}</rect></svg>")),
            "{written}"
        );
    }

    #[test]
    fn every_svg_animation_ends_and_freezes_as_it_starts() {
        // What is missing goes right after the name, `end` before `fill`.
        for (written, still) in [
            // With no attribute at all, and with others.
            (
                r#"<animate/>"#,
                r#"<animate end="0.000001s" fill="freeze"/>"#,
            ),
            (
                r#"<animate dur="2s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="2s"/>"#,
            ),
            (
                r#"<animate
  dur="2s"
/>"#,
                r#"<animate end="0.000001s" fill="freeze"
  dur="2s"
/>"#,
            ),
            // Every animation, by its local name, empty or not.
            (
                r#"<animateTransform type="rotate" from="0" to="360" dur="2s"/>"#,
                r#"<animateTransform end="0.000001s" fill="freeze" type="rotate" from="0" to="360" dur="2s"/>"#,
            ),
            (
                r##"<animateMotion dur="2s"><mpath href="#p"/></animateMotion>"##,
                r##"<animateMotion end="0.000001s" fill="freeze" dur="2s"><mpath href="#p"/></animateMotion>"##,
            ),
            (
                r#"<set attributeName="x" to="2" begin="1s"/>"#,
                r#"<set end="0.000001s" fill="freeze" attributeName="x" to="2" begin="1s"/>"#,
            ),
            (
                r#"<s:animate xmlns:s="http://www.w3.org/2000/svg" dur="2s"/>"#,
                r#"<s:animate end="0.000001s" fill="freeze" xmlns:s="http://www.w3.org/2000/svg" dur="2s"/>"#,
            ),
            // One after another, each its own.
            (
                r#"<animate dur="1s"/><set to="2"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="1s"/><set end="0.000001s" fill="freeze" to="2"/>"#,
            ),
            // What is there changes in its place, with its quotes.
            (
                r#"<animate end="5s" dur="2s" fill="remove"/>"#,
                r#"<animate end="0.000001s" dur="2s" fill="freeze"/>"#,
            ),
            (
                r#"<animate fill='remove' dur='2s' end='5s'/>"#,
                r#"<animate fill='freeze' dur='2s' end='0.000001s'/>"#,
            ),
            (
                r#"<animate dur="2s" end="5s"/>"#,
                r#"<animate fill="freeze" dur="2s" end="0.000001s"/>"#,
            ),
            (
                r#"<animate dur="2s" fill="remove"/>"#,
                r#"<animate end="0.000001s" dur="2s" fill="freeze"/>"#,
            ),
            (
                r#"<animate fill="freeze" dur="2s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="2s"/>"#,
            ),
            (
                r#"<animate fill="&d;" dur="2s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="2s"/>"#,
            ),
        ] {
            assert_animation(written, still);
        }
    }

    #[test]
    fn the_end_of_an_svg_animation_keeps_only_what_is_not_after_the_start() {
        for (written, still) in [
            // A time after 0 goes, in every form.
            (
                r#"<animate end="2s;300ms;1.5min;1h;2;+1s;00:02;01:02:03.5"/>"#,
                r#"<animate fill="freeze" end="0.000001s"/>"#,
            ),
            // With nothing after 0 it never runs, so it still does not.
            (
                r#"<animate end="0s"/>"#,
                r#"<animate fill="freeze" end="0s"/>"#,
            ),
            // One at 0 or before stays as it was written, in its order, beside what goes.
            (
                r#"<animate end="-1s;-300ms;-1.5min;-1h;-2;-00:02;-01:02:03.5;0;+0s;00:00;1s"/>"#,
                r#"<animate fill="freeze" end="-1s;-300ms;-1.5min;-1h;-2;-00:02;-01:02:03.5;0;+0s;00:00;0.000001s"/>"#,
            ),
            (
                r#"<animate end="5s;0s;1s;-1s"/>"#,
                r#"<animate fill="freeze" end="0s;-1s;0.000001s"/>"#,
            ),
            // Without the spaces around it.
            (
                r#"<animate end=" -1s ; 4s ;
0s "/>"#,
                r#"<animate fill="freeze" end="-1s;0s;0.000001s"/>"#,
            ),
            // What is no time goes.
            (
                r#"<animate end="indefinite"/>"#,
                r#"<animate fill="freeze" end="0.000001s"/>"#,
            ),
            (
                r#"<animate end=""/>"#,
                r#"<animate fill="freeze" end="0.000001s"/>"#,
            ),
            (
                r#"<animate end="click;x.end-1s;x.begin;-1e3;-inf;-;-s;-1s"/>"#,
                r#"<animate fill="freeze" end="-1s;0.000001s"/>"#,
            ),
            // Character references are read as what they stand for.
            (
                r#"<animate end="&#45;1s;&#x32;s"/>"#,
                r#"<animate fill="freeze" end="-1s;0.000001s"/>"#,
            ),
            // With an entity, whether the document declares it or not, nothing of it is known.
            (
                r#"<animate end="&d;"/>"#,
                r#"<animate fill="freeze" end="0.000001s"/>"#,
            ),
            (
                r#"<animate end="-1s;&d;"/>"#,
                r#"<animate fill="freeze" end="0.000001s"/>"#,
            ),
            (
                r#"<animate end="-1s;&unknown;"/>"#,
                r#"<animate fill="freeze" end="0.000001s"/>"#,
            ),
        ] {
            assert_animation(written, still);
        }
    }

    #[test]
    fn the_min_of_an_svg_animation_is_nothing() {
        // It would make the animation last longer.
        for (written, still) in [
            (
                r#"<animate min="1s" dur="2s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" min="0s" dur="2s"/>"#,
            ),
            (
                r#"<animate dur='2s' min='300ms' max='3s'/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur='2s' min='0s' max='3s'/>"#,
            ),
            (
                r#"<animate min="&d;"/>"#,
                r#"<animate end="0.000001s" fill="freeze" min="0s"/>"#,
            ),
        ] {
            assert_animation(written, still);
        }
    }

    #[test]
    fn an_svg_animation_does_not_begin_when_another_ends_or_repeats() {
        // Every animation ends at once, so what follows an end would play.
        for (written, still) in [
            // With nothing left, it never begins.
            (
                r#"<animate begin="x.end"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="x.end+1s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="x.end-0.5s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="x.end + 2s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin=" x.end "/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="x.repeat(2)"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="x.repeat(2)+1s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="my-bar.end"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="x.end;y.repeat(1)"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin='x.end'/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin='indefinite'/>"#,
            ),
            // The other parts stay.
            (
                r#"<animate begin="0s;x.end+0.5s;click;x.end"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="0s;click"/>"#,
            ),
            (
                r#"<animate begin="x.end;x.begin+0.2s;-1s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="x.begin+0.2s;-1s"/>"#,
            ),
            // With character references, read as what they stand for and written escaped.
            (
                r#"<animate begin="x&#46;end"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="a&amp;b.begin;x.end"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="a&amp;b.begin"/>"#,
            ),
        ] {
            assert_animation(written, still);
        }
    }

    #[test]
    fn a_begin_that_waits_for_no_end_stays_as_it_is() {
        for (written, still) in [
            (
                r#"<animate begin="-1.5s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="-1.5s"/>"#,
            ),
            (
                r#"<animate begin="-1s;300ms;00:02"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="-1s;300ms;00:02"/>"#,
            ),
            (
                r#"<animate begin="x.begin"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="x.begin"/>"#,
            ),
            (
                r#"<animate begin="x.begin+0.2s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="x.begin+0.2s"/>"#,
            ),
            (
                r#"<animate begin=" +1s ; x.begin + 2s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin=" +1s ; x.begin + 2s"/>"#,
            ),
            (
                r#"<animate begin="indefinite"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="indefinite"/>"#,
            ),
            (
                r#"<animate begin="click"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="click"/>"#,
            ),
            (
                r#"<animate begin=""/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin=""/>"#,
            ),
            // Of an animation called `end`, not of its end.
            (
                r#"<animate begin="end.begin"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="end.begin"/>"#,
            ),
            // Not one byte, its character references included.
            (
                r#"<animate begin="&#50;s;x.b&#101;gin"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="&#50;s;x.b&#101;gin"/>"#,
            ),
            // An entity of the document's own is not known, so nothing of its value is touched.
            (
                r#"<animate begin="&d;"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="&d;"/>"#,
            ),
            (
                r#"<animate begin="&d;;x.end"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="&d;;x.end"/>"#,
            ),
            (
                r#"<animate begin="&unknown;;x.end"/>"#,
                r#"<animate end="0.000001s" fill="freeze" begin="&unknown;;x.end"/>"#,
            ),
        ] {
            assert_animation(written, still);
        }
    }

    #[test]
    fn a_name_that_only_looks_like_an_end_is_waited_for() {
        // `bar.ending` is the name of an animation, and this one begins with it.
        let root = r#"<svg xmlns="http://www.w3.org/2000/svg">"#;
        let still = first_instant(&format!(r#"{root}<set begin="bar.ending.begin"/></svg>"#))
            .expect("a still SVG");
        assert!(still.contains(r#"begin="bar.ending.begin""#), "{still}");
    }

    #[test]
    fn an_svg_animation_with_empty_attributes_is_held_too() {
        let root = r#"<svg xmlns="http://www.w3.org/2000/svg">"#;
        let still = first_instant(&format!(
            r#"{root}<animate begin="" end="" min='' fill=""/></svg>"#
        ))
        .expect("a still SVG");
        assert!(
            still.ends_with(r#"<animate begin="" end="0.000001s" min='0s' fill="freeze"/></svg>"#),
            "{still}"
        );
    }

    #[test]
    fn the_other_attributes_of_an_svg_animation_stay() {
        // No time is made longer or shorter.
        for (written, still) in [
            (
                r#"<animate dur="300ms"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="300ms"/>"#,
            ),
            (
                r#"<animate dur="99h"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="99h"/>"#,
            ),
            (
                r#"<animate dur="01:02:03.5"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="01:02:03.5"/>"#,
            ),
            (
                r#"<animate dur="&#50;s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="&#50;s"/>"#,
            ),
            (
                r#"<animate dur="&d;"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="&d;"/>"#,
            ),
            (
                r#"<animate dur="indefinite"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="indefinite"/>"#,
            ),
            (
                r#"<animate dur="2s" repeatDur="5s" max="3s"/>"#,
                r#"<animate end="0.000001s" fill="freeze" dur="2s" repeatDur="5s" max="3s"/>"#,
            ),
            (
                r#"<animate attributeName="x" values="0;10;0" keyTimes="0;0.5;1" dur="2s" repeatCount="indefinite"/>"#,
                r#"<animate end="0.000001s" fill="freeze" attributeName="x" values="0;10;0" keyTimes="0;0.5;1" dur="2s" repeatCount="indefinite"/>"#,
            ),
            (
                r#"<animate id="a" begin="-1s;x.end" dur="2s" end="0s;5s" min="1s" max="3s" repeatCount="3" fill="remove"/>"#,
                r#"<animate id="a" begin="-1s" dur="2s" end="0s;0.000001s" min="0s" max="3s" repeatCount="3" fill="freeze"/>"#,
            ),
        ] {
            assert_animation(written, still);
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
        // None of these is a time outside an animation.
        let after = concat!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 4 4\" preserveAspectRatio=\"none\">",
            "\n  <title>Fire &amp; ice &#169; &fill; é</title>\n",
            "  <!-- a <comment> & more -->\n",
            "  <?tool keep=\"1\"?>\n",
            "  <style><![CDATA[g > rect { fill: red } /* & < */]]></style>\n",
            "  <g begin=\"x.end\" dur=\"2s\" end=\"5s\" min=\"1s\" fill=\"red\"><rect width='4' height=\"4\" aria-label=\"a &lt; b\"/></g>\n",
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
                    "\u{feff}{before}{PAUSE}{root}<animate end=\"0.000001s\" fill=\"freeze\" dur=\"2s\"/></svg>"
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
