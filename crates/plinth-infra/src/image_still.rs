//! The first frame of an animated image, as a still PNG: what the panel
//! paints in its place when the user reduces motion. Unlike `image_check`,
//! this decodes pixels, so it runs only for the template on screen, never
//! while templates load.

use std::io::Cursor;

use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, Frames, ImageFormat};
use plinth_domain::ImageKind;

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
}
