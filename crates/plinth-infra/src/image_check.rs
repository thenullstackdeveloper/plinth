//! What an image file really is, read from its header and the structure
//! around its pixels, or from the markup of an SVG: the format (PNG, WebP,
//! JPEG, GIF or SVG), the size it declares, how many bytes it has and
//! whether it is animated. No pixel is decoded, and nothing is decided here:
//! the domain's `ImagePolicy` decides from these facts what a template may
//! use, and the webview decodes the rest.

use plinth_domain::{ImageFacts, ImageKind, UnsupportedImage};
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::reader::NsReader;

/// Bytes that cannot be described.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    /// The bytes are not in any format Plinth reads.
    #[error("not an image")]
    NotAnImage,
    /// The bytes start like a known format but break its rules.
    #[error("{0}")]
    Malformed(UnsupportedImage),
}

pub(crate) const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Reads the format, the size and the animation of an image from its header,
/// and its length from `bytes`.
///
/// A PNG must start with `IHDR` and declare a size other than zero. An
/// `acTL` chunk before the image data makes it animated (an APNG), and the
/// reading stops there.
///
/// A WebP is a `RIFF` whose size is that of the file less 8, of form
/// `WEBP`, whose first chunk is `VP8 ` (lossy), `VP8L` (lossless) or `VP8X`
/// (extended). An extended file with its animation flag, or any file with
/// an `ANIM` or `ANMF` chunk, is animated, and the reading stops at the
/// first of them.
///
/// A JPEG starts with `FF D8` and takes its size from its first frame
/// header, which has to be baseline, extended sequential or progressive
/// (`C0`, `C1` or `C2`) of 8 bits: any other is an `unsupported JPEG`,
/// because the webview may not paint it. A JPEG is never animated.
///
/// A GIF is a `GIF87a` or a `GIF89a` and takes its size from its logical
/// screen. Its blocks are walked until the trailer or the end of the bytes,
/// and more than one image in them makes it animated.
///
/// Any other bytes are read as an SVG: well-formed XML in UTF-8 whose root
/// is `svg`, which must be in the SVG namespace (the webview paints no other
/// as an image). Its size is its `width` and `height` when both are numbers,
/// or else the last two numbers of its `viewBox`. An animation element or a
/// CSS `@keyframes` makes it animated.
pub fn describe(bytes: &[u8]) -> Result<ImageFacts, ImageError> {
    let (kind, width, height, animated) = if let Some(chunks) = bytes.strip_prefix(PNG_SIGNATURE) {
        describe_png(chunks)?
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        describe_webp(bytes)?
    } else if let Some(markers) = bytes.strip_prefix(JPEG_START) {
        describe_jpeg(markers)?
    } else if let Some(blocks) = GIF_SIGNATURES
        .iter()
        .find_map(|signature| bytes.strip_prefix(*signature))
    {
        describe_gif(blocks)?
    } else {
        describe_svg(bytes)?
    };
    Ok(ImageFacts {
        kind,
        width,
        height,
        byte_len: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        animated,
    })
}

/// The format, the width, the height and whether it is animated.
type Header = (ImageKind, u32, u32, bool);

/// One chunk of a PNG or a WebP: its type and its data, without the length,
/// the CRC and the padding, and all of it as it is in the file.
pub(crate) struct Chunk<'a> {
    pub(crate) kind: &'a [u8],
    pub(crate) data: &'a [u8],
    pub(crate) whole: &'a [u8],
}

/// The chunks after the signature, until the bytes end or one is cut short.
pub(crate) fn png_chunks(mut rest: &[u8]) -> impl Iterator<Item = Result<Chunk<'_>, ImageError>> {
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let truncated = Err(ImageError::Malformed(UnsupportedImage::Truncated));
        let Some((head, tail)) = rest.split_at_checked(8) else {
            rest = &[];
            return Some(truncated);
        };
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        // The data and its 4-byte CRC.
        let Some((data, after)) = tail
            .split_at_checked(len)
            .and_then(|(data, after)| Some((data, after.get(4..)?)))
        else {
            rest = &[];
            return Some(truncated);
        };
        let whole = &rest[..rest.len() - after.len()];
        rest = after;
        Some(Ok(Chunk {
            kind: &head[4..8],
            data,
            whole,
        }))
    })
}

fn describe_png(chunks: &[u8]) -> Result<Header, ImageError> {
    let mut chunks = png_chunks(chunks);
    let first = chunks
        .next()
        .unwrap_or(Err(ImageError::Malformed(UnsupportedImage::Truncated)))?;
    if first.kind != b"IHDR" || first.data.len() != 13 {
        return Err(ImageError::Malformed(UnsupportedImage::PngFirstChunk));
    }
    let width = u32::from_be_bytes([first.data[0], first.data[1], first.data[2], first.data[3]]);
    let height = u32::from_be_bytes([first.data[4], first.data[5], first.data[6], first.data[7]]);
    if width == 0 || height == 0 {
        return Err(ImageError::Malformed(UnsupportedImage::ZeroSize));
    }
    // An APNG declares its animation in `acTL`, before the first `IDAT`.
    for chunk in chunks {
        let chunk = chunk?;
        match chunk.kind {
            b"acTL" => return Ok((ImageKind::Png, width, height, true)),
            b"IDAT" | b"IEND" => break,
            _ => {}
        }
    }
    Ok((ImageKind::Png, width, height, false))
}

/// The `VP8X` flag of an animated file.
const VP8X_ANIMATION: u8 = 0x02;

pub(crate) fn le16(bytes: &[u8]) -> u32 {
    u32::from(u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub(crate) fn le24(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

/// The chunks of a WebP after `WEBP`, each padded to an even length, until
/// the bytes end or one is cut short.
pub(crate) fn webp_chunks(mut rest: &[u8]) -> impl Iterator<Item = Result<Chunk<'_>, ImageError>> {
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let truncated = Err(ImageError::Malformed(UnsupportedImage::Truncated));
        let Some((head, tail)) = rest.split_at_checked(8) else {
            rest = &[];
            return Some(truncated);
        };
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        let Some((data, after)) = tail.split_at_checked(len) else {
            rest = &[];
            return Some(truncated);
        };
        // An odd chunk is followed by one byte of padding.
        let after = if len % 2 == 1 {
            after.get(1..).unwrap_or(&[])
        } else {
            after
        };
        let whole = &rest[..rest.len() - after.len()];
        rest = after;
        Some(Ok(Chunk {
            kind: &head[..4],
            data,
            whole,
        }))
    })
}

/// The size that the pixels of a WebP declare, in a `VP8 ` or a `VP8L` chunk.
pub(crate) fn webp_image_size(chunk: &Chunk<'_>) -> Result<(u32, u32), ImageError> {
    let truncated = ImageError::Malformed(UnsupportedImage::Truncated);
    match chunk.kind {
        b"VP8 " => {
            // A frame tag of 3 bytes, the start code, then the size in the
            // low 14 bits of each of two 16-bit numbers.
            let data = chunk.data.get(..10).ok_or(truncated)?;
            if data[0] & 1 != 0 || data[3..6] != [0x9d, 0x01, 0x2a] {
                return Err(ImageError::Malformed(UnsupportedImage::NotAKeyFrame));
            }
            Ok((le16(&data[6..8]) & 0x3fff, le16(&data[8..10]) & 0x3fff))
        }
        b"VP8L" => {
            // The signature, then the size less one in 14 bits each.
            let data = chunk.data.get(..5).ok_or(truncated)?;
            if data[0] != 0x2f {
                return Err(ImageError::Malformed(UnsupportedImage::NoVp8lSignature));
            }
            let bits = u32::from_le_bytes([data[1], data[2], data[3], data[4]]);
            Ok(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        _ => Err(ImageError::Malformed(UnsupportedImage::WebpFirstChunk)),
    }
}

fn describe_webp(bytes: &[u8]) -> Result<Header, ImageError> {
    let declared = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if usize::try_from(declared).ok() != Some(bytes.len() - 8) {
        return Err(ImageError::Malformed(UnsupportedImage::RiffSize));
    }
    let mut chunks = webp_chunks(&bytes[12..]);
    let first = chunks
        .next()
        .unwrap_or(Err(ImageError::Malformed(UnsupportedImage::Truncated)))?;
    let truncated = ImageError::Malformed(UnsupportedImage::Truncated);
    let (width, height) = match first.kind {
        b"VP8 " | b"VP8L" => webp_image_size(&first)?,
        b"VP8X" => {
            // The flags, three reserved bytes, then the size less one in 24
            // bits each.
            let data = first.data.get(..10).ok_or(truncated)?;
            let size = (le24(&data[4..7]) + 1, le24(&data[7..10]) + 1);
            if data[0] & VP8X_ANIMATION != 0 {
                return Ok((ImageKind::Webp, size.0, size.1, true));
            }
            size
        }
        _ => return Err(ImageError::Malformed(UnsupportedImage::WebpFirstChunk)),
    };
    if width == 0 || height == 0 {
        return Err(ImageError::Malformed(UnsupportedImage::ZeroSize));
    }
    for chunk in chunks {
        if matches!(chunk?.kind, b"ANIM" | b"ANMF") {
            return Ok((ImageKind::Webp, width, height, true));
        }
    }
    Ok((ImageKind::Webp, width, height, false))
}

/// The start-of-image marker every JPEG begins with.
const JPEG_START: &[u8] = &[0xFF, 0xD8];

fn be16(bytes: &[u8]) -> u32 {
    u32::from(u16::from_be_bytes([bytes[0], bytes[1]]))
}

/// The markers after the start, until the first frame header (`SOFn`).
/// Each is `FF`, maybe after more `FF` of fill, and its code; all but the
/// restarts and `TEM` carry a segment whose 16-bit length counts itself.
fn describe_jpeg(mut rest: &[u8]) -> Result<Header, ImageError> {
    let truncated = ImageError::Malformed(UnsupportedImage::Truncated);
    let no_frame = ImageError::Malformed(UnsupportedImage::NoFrameHeader);
    loop {
        let (&first, after) = rest.split_first().ok_or(truncated)?;
        if first != 0xFF {
            return Err(no_frame);
        }
        let fill = after.iter().take_while(|&&b| b == 0xFF).count();
        let (&code, after) = after[fill..].split_first().ok_or(truncated)?;
        rest = after;
        match code {
            // A restart or `TEM`: a marker alone.
            0x01 | 0xD0..=0xD7 => continue,
            // Another start, the end, a scan or a stuffed zero before any frame.
            0x00 | 0xD8 | 0xD9 | 0xDA => return Err(no_frame),
            _ => {}
        }
        let len = rest
            .get(..2)
            .map(be16)
            .and_then(|len| usize::try_from(len).ok())
            .ok_or(truncated)?;
        let segment = rest.get(2..len).ok_or(truncated)?;
        rest = &rest[len..];
        match code {
            // Baseline, extended sequential and progressive, with Huffman codes.
            0xC0..=0xC2 => {
                // The precision, then the height and the width.
                let header = segment.get(..5).ok_or(truncated)?;
                if header[0] != 8 {
                    return Err(ImageError::Malformed(UnsupportedImage::UnsupportedJpeg));
                }
                let (height, width) = (be16(&header[1..3]), be16(&header[3..5]));
                if width == 0 || height == 0 {
                    return Err(ImageError::Malformed(UnsupportedImage::ZeroSize));
                }
                return Ok((ImageKind::Jpeg, width, height, false));
            }
            // Lossless, hierarchical, or with arithmetic codes.
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err(ImageError::Malformed(UnsupportedImage::UnsupportedJpeg));
            }
            _ => {}
        }
    }
}

pub(crate) const GIF_SIGNATURES: [&[u8]; 2] = [b"GIF87a", b"GIF89a"];

/// The bytes after a colour table, if `packed` says one follows: its flag in
/// the top bit, and its size, `2^(n + 1)` colours of 3 bytes, in the low 3.
pub(crate) fn skip_colour_table(rest: &[u8], packed: u8) -> Result<&[u8], ImageError> {
    if packed & 0x80 == 0 {
        return Ok(rest);
    }
    let len = 3usize << ((packed & 0x07) + 1);
    rest.get(len..)
        .ok_or(ImageError::Malformed(UnsupportedImage::Truncated))
}

/// The bytes after a run of sub-blocks: each its length in one byte, then
/// its data, until one of length 0.
pub(crate) fn skip_sub_blocks(mut rest: &[u8]) -> Result<&[u8], ImageError> {
    let truncated = ImageError::Malformed(UnsupportedImage::Truncated);
    loop {
        let (&len, after) = rest.split_first().ok_or(truncated)?;
        if len == 0 {
            return Ok(after);
        }
        rest = after.get(usize::from(len)..).ok_or(truncated)?;
    }
}

/// The logical screen after the signature, its colour table, then the
/// blocks: extensions (`21`) and images (`2C`), until the trailer (`3B`) or
/// the end of the bytes.
fn describe_gif(rest: &[u8]) -> Result<Header, ImageError> {
    let truncated = ImageError::Malformed(UnsupportedImage::Truncated);
    // The width, the height, the flags, the background colour and the aspect.
    let (screen, rest) = rest.split_at_checked(7).ok_or(truncated)?;
    let (width, height) = (le16(&screen[0..2]), le16(&screen[2..4]));
    if width == 0 || height == 0 {
        return Err(ImageError::Malformed(UnsupportedImage::ZeroSize));
    }
    let mut rest = skip_colour_table(rest, screen[4])?;
    let mut images = 0usize;
    while let Some((&introducer, after)) = rest.split_first() {
        rest = match introducer {
            0x3B => break,
            // The label, then the sub-blocks.
            0x21 => skip_sub_blocks(after.get(1..).ok_or(truncated)?)?,
            // The position, the size and the flags, maybe a colour table, the
            // LZW code size, then the data in sub-blocks.
            0x2C => {
                images += 1;
                let (descriptor, after) = after.split_at_checked(9).ok_or(truncated)?;
                let after = skip_colour_table(after, descriptor[8])?;
                skip_sub_blocks(after.get(1..).ok_or(truncated)?)?
            }
            _ => return Err(ImageError::Malformed(UnsupportedImage::UnknownBlock)),
        };
    }
    Ok((ImageKind::Gif, width, height, images > 1))
}

pub(crate) const SVG_NAMESPACE: &[u8] = b"http://www.w3.org/2000/svg";

/// The SVG elements that animate it.
pub(crate) const SVG_ANIMATIONS: [&[u8]; 4] =
    [b"animate", b"animateTransform", b"animateMotion", b"set"];

/// Bytes that are not well-formed XML in UTF-8 with an `svg` root are no
/// image. Before and after the root, only the declaration, a doctype,
/// comments, processing instructions and white space may come.
fn describe_svg(bytes: &[u8]) -> Result<Header, ImageError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ImageError::NotAnImage)?;
    let mut reader = NsReader::from_str(text);
    // The root's size, once read, and whether it is in the SVG namespace.
    let mut root: Option<(Option<(u32, u32)>, bool)> = None;
    let mut depth = 0usize;
    let mut animated = false;
    loop {
        let (namespace, event) = reader
            .read_resolved_event()
            .map_err(|_| ImageError::NotAnImage)?;
        let in_svg = namespace == ResolveResult::Bound(Namespace(SVG_NAMESPACE));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                if depth == 0 {
                    if root.is_some() || element.local_name().as_ref() != b"svg" {
                        return Err(ImageError::NotAnImage);
                    }
                    root = Some((svg_size(element)?, in_svg));
                }
                animated |= SVG_ANIMATIONS.contains(&element.local_name().as_ref());
                if matches!(event, Event::Start(_)) {
                    depth += 1;
                }
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::Text(ref text) if depth == 0 => {
                if !text.iter().all(u8::is_ascii_whitespace) {
                    return Err(ImageError::NotAnImage);
                }
            }
            Event::Text(ref text) => animated |= has_keyframes(text),
            Event::CData(ref data) if depth > 0 => animated |= has_keyframes(data),
            Event::CData(_) | Event::GeneralRef(_) if depth == 0 => {
                return Err(ImageError::NotAnImage);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let Some((size, in_svg)) = root.filter(|_| depth == 0) else {
        return Err(ImageError::NotAnImage);
    };
    if !in_svg {
        return Err(ImageError::Malformed(UnsupportedImage::NoSvgNamespace));
    }
    let (width, height) = size.ok_or(ImageError::Malformed(UnsupportedImage::ZeroSize))?;
    Ok((ImageKind::Svg, width, height, animated))
}

fn has_keyframes(text: &[u8]) -> bool {
    text.windows(b"@keyframes".len())
        .any(|window| window == b"@keyframes")
}

/// The size of the root, in whole pixels, if it has one other than zero: its
/// `width` and `height` if both are numbers, or else the last two numbers of
/// its `viewBox`. An attribute that breaks XML makes it no image.
fn svg_size(root: &BytesStart<'_>) -> Result<Option<(u32, u32)>, ImageError> {
    let (mut width, mut height, mut view_box) = (None, None, None);
    for attribute in root.attributes() {
        let attribute = attribute.map_err(|_| ImageError::NotAnImage)?;
        let value = std::str::from_utf8(&attribute.value).map_err(|_| ImageError::NotAnImage)?;
        match attribute.key.as_ref() {
            b"width" => width = svg_length(value),
            b"height" => height = svg_length(value),
            b"viewBox" => view_box = svg_view_box(value),
            _ => {}
        }
    }
    let size = match (width, height) {
        (Some(width), Some(height)) => Some((width, height)),
        _ => view_box,
    };
    // `as` saturates: a size too large for `u32` is too large for any use.
    Ok(size
        .map(|(width, height)| (width.ceil() as u32, height.ceil() as u32))
        .filter(|&(width, height)| width > 0 && height > 0))
}

/// A length of the root in pixels: a number that is not negative, maybe
/// followed by `px`.
fn svg_length(value: &str) -> Option<f64> {
    let value = value.trim();
    let number: f64 = value.strip_suffix("px").unwrap_or(value).parse().ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

/// The width and height of a `viewBox`: the last two of its four numbers,
/// separated by white space or commas.
fn svg_view_box(value: &str) -> Option<(f64, f64)> {
    let numbers = value
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect::<Option<Vec<f64>>>()?;
    match numbers[..] {
        [_, _, width, height] => Some((width, height)),
        _ => None,
    }
}

/// Small, valid images built byte by byte, for the tests of this crate.
#[cfg(test)]
pub(crate) mod test_images {
    /// CRC-32 (ISO-HDLC), as PNG uses it.
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn adler32(bytes: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in bytes {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    /// A PNG chunk: length, type, data and CRC.
    pub fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc_input = kind.to_vec();
        crc_input.extend_from_slice(data);
        out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
        out
    }

    pub fn ihdr(width: u32, height: u32) -> Vec<u8> {
        let mut data = width.to_be_bytes().to_vec();
        data.extend_from_slice(&height.to_be_bytes());
        // 8-bit RGBA, deflate, no filter method, no interlace.
        data.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(b"IHDR", &data)
    }

    /// The pixels of a `width` × `height` RGBA image, all opaque red, as a
    /// zlib stream of stored blocks.
    pub fn idat(width: u32, height: u32) -> Vec<u8> {
        let row: Vec<u8> = std::iter::once(0u8)
            .chain((0..width).flat_map(|_| [200u8, 40, 40, 255]))
            .collect();
        let raw: Vec<u8> = (0..height).flat_map(|_| row.clone()).collect();
        let mut zlib = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
        for (i, block) in blocks.iter().enumerate() {
            zlib.push(u8::from(i + 1 == blocks.len()));
            let len = u16::try_from(block.len()).unwrap();
            zlib.extend_from_slice(&len.to_le_bytes());
            zlib.extend_from_slice(&(!len).to_le_bytes());
            zlib.extend_from_slice(block);
        }
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        chunk(b"IDAT", &zlib)
    }

    /// The signature followed by `chunks`, as they are.
    pub fn png_from(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut out = super::PNG_SIGNATURE.to_vec();
        for c in chunks {
            out.extend_from_slice(c);
        }
        out
    }

    /// A valid `width` × `height` PNG.
    pub fn png(width: u32, height: u32) -> Vec<u8> {
        png_from(&[
            ihdr(width, height),
            idat(width, height),
            chunk(b"IEND", &[]),
        ])
    }

    /// A WebP of `chunks` (type and data), each padded to an even length,
    /// inside a `RIFF` whose size is that of the file less 8.
    pub fn webp(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut body = b"WEBP".to_vec();
        for (kind, data) in chunks {
            body.extend_from_slice(*kind);
            body.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
            body.extend_from_slice(data);
            if data.len() % 2 == 1 {
                body.push(0);
            }
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    /// A `VP8L` chunk's data: the signature and the size, less one, in 14
    /// bits each, with the alpha bit set so a missing mask shows.
    pub fn vp8l(width: u32, height: u32) -> Vec<u8> {
        let bits = (width - 1) | ((height - 1) << 14) | (1 << 28);
        let mut data = vec![0x2f];
        data.extend_from_slice(&bits.to_le_bytes());
        data
    }

    /// A `VP8X` chunk's data: `flags`, three reserved bytes, and the size,
    /// less one, in 24 bits each.
    pub fn vp8x(flags: u8, width: u32, height: u32) -> Vec<u8> {
        let mut data = vec![flags, 0, 0, 0];
        data.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
        data.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
        data
    }

    /// A still lossless `width` × `height` WebP.
    pub fn webp_image(width: u32, height: u32) -> Vec<u8> {
        webp(&[(b"VP8L", vp8l(width, height))])
    }

    /// A JPEG marker and its segment: `FF`, the code, then the length
    /// (which counts itself) and `data`.
    pub fn segment(code: u8, data: &[u8]) -> Vec<u8> {
        let mut out = vec![0xFF, code];
        out.extend_from_slice(&u16::try_from(data.len() + 2).unwrap().to_be_bytes());
        out.extend_from_slice(data);
        out
    }

    /// The markers of a JPEG with no image data: the start, a JFIF `APP0`,
    /// the frame header `FF <sof>` of `precision` bits, `width` × `height`
    /// and three components, a scan header and the end.
    pub fn jpeg(sof: u8, precision: u8, width: u16, height: u16) -> Vec<u8> {
        let mut frame = vec![precision];
        frame.extend_from_slice(&height.to_be_bytes());
        frame.extend_from_slice(&width.to_be_bytes());
        frame.extend_from_slice(&[3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        let mut out = vec![0xFF, 0xD8];
        out.extend(segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
        out.extend(segment(sof, &frame));
        out.extend(segment(0xDA, &[3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]));
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    /// The image data of a 1 × 1 GIF of colour 0: the LZW minimum code size,
    /// then the codes clear, 0 and end in one sub-block, and the terminator.
    const GIF_PIXEL: [u8; 5] = [2, 2, 0x44, 0x01, 0];

    /// A GIF89a of `width` × `height` with a global table of two colours, a
    /// comment, and `frames` frames, each a graphic control extension and an
    /// image of the whole screen; with more than one, a `NETSCAPE2.0` loop
    /// before them. Each frame holds the data of a 1 × 1 image: `describe`
    /// never decodes it.
    pub fn gif(width: u16, height: u16, frames: usize) -> Vec<u8> {
        let mut out = b"GIF89a".to_vec();
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        // A global table of 2 colours, black and white.
        out.extend_from_slice(&[0x80, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF]);
        out.extend_from_slice(b"\x21\xFE\x05hello\x00");
        if frames > 1 {
            out.extend_from_slice(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
        }
        for _ in 0..frames {
            // A delay of 10 hundredths.
            out.extend_from_slice(&[0x21, 0xF9, 4, 0, 10, 0, 0, 0]);
            out.push(0x2C);
            out.extend_from_slice(&[0, 0, 0, 0]);
            out.extend_from_slice(&width.to_le_bytes());
            out.extend_from_slice(&height.to_le_bytes());
            out.push(0);
            out.extend_from_slice(&GIF_PIXEL);
        }
        out.push(0x3B);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::test_images::{
        chunk, gif, idat, ihdr, jpeg, png, png_from, segment, vp8l, vp8x, webp, webp_image,
    };
    use super::*;

    #[test]
    fn describe_reads_png_dimensions() {
        let bytes = png(3, 2);
        assert_eq!(
            describe(&bytes),
            Ok(ImageFacts {
                kind: ImageKind::Png,
                width: 3,
                height: 2,
                byte_len: bytes.len() as u64,
                animated: false,
            })
        );
    }

    #[test]
    fn describe_reports_an_animated_png() {
        // `acTL`: two frames, played forever.
        let actl = chunk(b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]);
        let apng = png_from(&[ihdr(3, 2), actl.clone(), idat(3, 2), chunk(b"IEND", &[])]);
        assert_eq!(describe(&apng), animated(ImageKind::Png, &apng));
        // The reading stops at `acTL`: a chunk cut short after it is not read.
        let mut cut = png_from(&[ihdr(3, 2), actl]);
        cut.extend_from_slice(&idat(3, 2)[..5]);
        assert_eq!(describe(&cut), animated(ImageKind::Png, &cut));
    }

    #[test]
    fn describe_rejects_a_png_whose_first_chunk_is_not_ihdr() {
        let text = chunk(b"tEXt", b"Comment\0first");
        let bytes = png_from(&[text, ihdr(3, 2), idat(3, 2), chunk(b"IEND", &[])]);
        assert_eq!(
            describe(&bytes),
            Err(ImageError::Malformed(UnsupportedImage::PngFirstChunk))
        );
    }

    #[test]
    fn describe_rejects_zero_size() {
        for (width, height) in [(0, 2), (3, 0)] {
            assert_eq!(
                describe(&png_from(&[ihdr(width, height), chunk(b"IEND", &[])])),
                Err(ImageError::Malformed(UnsupportedImage::ZeroSize)),
                "{width}x{height}"
            );
        }
        // Only a lossy WebP writes its size without the minus one.
        for (width, height) in [(0, 2), (3, 0)] {
            assert_eq!(
                describe(&webp(&[(b"VP8 ", vp8(width, height))])),
                Err(ImageError::Malformed(UnsupportedImage::ZeroSize)),
                "webp {width}x{height}"
            );
        }
    }

    #[test]
    fn describe_rejects_bytes_that_are_not_an_image() {
        for bytes in [
            &b""[..],
            b"GIF88a\x01\x00\x01\x00",
            b"GIF8",
            b"\xFF",
            b"\xFF\xD9",
            b"BM\x3a\x00\x00\x00",
            b"plain text",
            &PNG_SIGNATURE[..7],
        ] {
            assert_eq!(describe(bytes), Err(ImageError::NotAnImage), "{bytes:?}");
        }
        // A PNG cut inside its header is a broken PNG, not another format.
        let cut = &png(3, 2)[..20];
        assert_eq!(
            describe(cut),
            Err(ImageError::Malformed(UnsupportedImage::Truncated))
        );
        // So is a WebP whose first chunk holds no image or breaks its header.
        let mut no_key_frame = vp8(3, 2);
        no_key_frame[0] |= 1;
        let mut no_start_code = vp8(3, 2);
        no_start_code[3] = 0;
        let mut no_signature = vp8l(3, 2);
        no_signature[0] = 0;
        for (bytes, reason) in [
            (
                webp(&[(b"EXIF", vec![0; 10])]),
                UnsupportedImage::WebpFirstChunk,
            ),
            (webp(&[]), UnsupportedImage::Truncated),
            (
                webp(&[(b"VP8 ", vp8(3, 2)[..9].to_vec())]),
                UnsupportedImage::Truncated,
            ),
            (
                webp(&[(b"VP8L", vp8l(3, 2)[..4].to_vec())]),
                UnsupportedImage::Truncated,
            ),
            (
                webp(&[(b"VP8X", vp8x(0, 3, 2)[..9].to_vec())]),
                UnsupportedImage::Truncated,
            ),
            (
                webp(&[(b"VP8 ", no_key_frame)]),
                UnsupportedImage::NotAKeyFrame,
            ),
            (
                webp(&[(b"VP8 ", no_start_code)]),
                UnsupportedImage::NotAKeyFrame,
            ),
            (
                webp(&[(b"VP8L", no_signature)]),
                UnsupportedImage::NoVp8lSignature,
            ),
        ] {
            assert_eq!(
                describe(&bytes),
                Err(ImageError::Malformed(reason)),
                "{reason}"
            );
        }
    }

    fn still(
        bytes: &[u8],
        kind: ImageKind,
        width: u32,
        height: u32,
    ) -> Result<ImageFacts, ImageError> {
        Ok(ImageFacts {
            kind,
            width,
            height,
            byte_len: bytes.len() as u64,
            animated: false,
        })
    }

    /// A 3 × 2 animation of `kind`, as long as `bytes`.
    fn animated(kind: ImageKind, bytes: &[u8]) -> Result<ImageFacts, ImageError> {
        Ok(ImageFacts {
            animated: true,
            ..still(bytes, kind, 3, 2)?
        })
    }

    /// A lossy `VP8 ` frame header: the frame tag of a key frame, the start
    /// code and the size in the low 14 bits of each 16, with scale bits set
    /// so a missing mask shows.
    fn vp8(width: u16, height: u16) -> Vec<u8> {
        let mut data = vec![0x50, 0x01, 0x00, 0x9d, 0x01, 0x2a];
        data.extend_from_slice(&(width | 0x4000).to_le_bytes());
        data.extend_from_slice(&(height | 0x8000).to_le_bytes());
        data.extend_from_slice(&[0; 8]);
        data
    }

    #[test]
    fn describe_reads_webp_lossy_lossless_and_extended_dimensions() {
        let lossy = webp(&[(b"VP8 ", vp8(300, 200))]);
        // In a simple lossy file the size sits in bytes 26 to 29.
        assert_eq!(&lossy[26..30], &[0x2c, 0x41, 0xc8, 0x80]);
        assert_eq!(describe(&lossy), still(&lossy, ImageKind::Webp, 300, 200));

        let lossless = webp(&[(b"VP8L", vp8l(1000, 16384))]);
        assert_eq!(
            describe(&lossless),
            still(&lossless, ImageKind::Webp, 1000, 16384)
        );

        let extended = webp(&[(b"VP8X", vp8x(0x10, 70000, 2)), (b"VP8L", vp8l(3, 2))]);
        assert_eq!(
            describe(&extended),
            still(&extended, ImageKind::Webp, 70000, 2)
        );

        // As Chromium writes it: `VP8X`, an `ICCP` profile and a `VP8L` image.
        let chromium = include_bytes!("fixtures/lossless-3x2.webp");
        assert_eq!(describe(chromium), still(chromium, ImageKind::Webp, 3, 2));
    }

    #[test]
    fn describe_reports_an_animated_webp_by_flag_and_by_anim_chunk() {
        // `VP8X` with its animation flag.
        let flagged = webp(&[(b"VP8X", vp8x(0x02, 3, 2)), (b"VP8L", vp8l(3, 2))]);
        assert_eq!(
            describe(&flagged),
            animated(ImageKind::Webp, &flagged),
            "flag"
        );
        // The reading stops at the flag: a chunk cut short after it, one that
        // declares more bytes than the file has, is not read.
        let mut cut = webp(&[(b"VP8X", vp8x(0x02, 3, 2)), (b"VP8L", vec![])]);
        let len = cut.len();
        cut[len - 4..].fill(0xff);
        assert_eq!(describe(&cut), animated(ImageKind::Webp, &cut), "flag, cut");
        // Without the flag, but with the chunks of an animation.
        let anim = webp(&[
            (b"VP8X", vp8x(0, 3, 2)),
            (b"ANIM", vec![0; 6]),
            (b"VP8L", vp8l(3, 2)),
        ]);
        assert_eq!(describe(&anim), animated(ImageKind::Webp, &anim), "ANIM");
        // The reading stops at the first `ANIM` too.
        let mut cut = webp(&[
            (b"VP8X", vp8x(0, 3, 2)),
            (b"ANIM", vec![0; 6]),
            (b"VP8L", vec![]),
        ]);
        let len = cut.len();
        cut[len - 4..].fill(0xff);
        assert_eq!(describe(&cut), animated(ImageKind::Webp, &cut), "ANIM, cut");
        let anmf = webp(&[
            (b"VP8X", vp8x(0, 3, 2)),
            (b"VP8L", vp8l(3, 2)),
            (b"ANMF", vec![0; 16]),
        ]);
        assert_eq!(describe(&anmf), animated(ImageKind::Webp, &anmf), "ANMF");
    }

    #[test]
    fn describe_rejects_a_webp_whose_riff_size_does_not_match() {
        let good = webp_image(3, 2);
        assert_eq!(describe(&good), still(&good, ImageKind::Webp, 3, 2));
        let declared = u32::from_le_bytes([good[4], good[5], good[6], good[7]]);
        for size in [declared + 2, declared - 2, u32::MAX] {
            let mut bytes = good.clone();
            bytes[4..8].copy_from_slice(&size.to_le_bytes());
            assert_eq!(
                describe(&bytes),
                Err(ImageError::Malformed(UnsupportedImage::RiffSize)),
                "{size}"
            );
        }
        // Bytes after the RIFF it declares do not make it longer.
        let mut longer = good.clone();
        longer.extend_from_slice(b"ANIM\0\0\0\0");
        assert_eq!(
            describe(&longer),
            Err(ImageError::Malformed(UnsupportedImage::RiffSize))
        );
    }

    #[test]
    fn describe_reads_a_baseline_and_a_progressive_jpeg() {
        // Baseline, extended sequential and progressive, all of 8 bits.
        for sof in [0xC0, 0xC1, 0xC2] {
            let bytes = jpeg(sof, 8, 40, 30);
            assert_eq!(
                describe(&bytes),
                still(&bytes, ImageKind::Jpeg, 40, 30),
                "SOF {sof:#x}"
            );
        }
        // Fill bytes before a marker, and markers without a segment, are skipped.
        let mut padded = vec![0xFF, 0xD8, 0xFF, 0xFF, 0xD0, 0xFF, 0x01];
        padded.extend_from_slice(&jpeg(0xC0, 8, 40, 30)[2..]);
        assert_eq!(
            describe(&padded),
            still(&padded, ImageKind::Jpeg, 40, 30),
            "padded"
        );
    }

    #[test]
    fn describe_rejects_a_jpeg_the_webview_may_not_paint() {
        // Lossless, hierarchical and arithmetic frames.
        for sof in [0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF] {
            assert_eq!(
                describe(&jpeg(sof, 8, 40, 30)),
                Err(ImageError::Malformed(UnsupportedImage::UnsupportedJpeg)),
                "SOF {sof:#x}"
            );
        }
        // Another precision than 8 bits.
        for precision in [12, 16] {
            assert_eq!(
                describe(&jpeg(0xC0, precision, 40, 30)),
                Err(ImageError::Malformed(UnsupportedImage::UnsupportedJpeg)),
                "{precision} bits"
            );
        }
    }

    #[test]
    fn describe_rejects_a_jpeg_cut_before_its_frame_header() {
        let whole = jpeg(0xC0, 8, 40, 30);
        // The frame header starts after SOI (2) and APP0 (18).
        let sof = 20;
        assert_eq!(&whole[sof..sof + 2], &[0xFF, 0xC0]);
        for len in [2, 3, 4, 10, sof, sof + 1, sof + 3, sof + 8] {
            assert_eq!(
                describe(&whole[..len]),
                Err(ImageError::Malformed(UnsupportedImage::Truncated)),
                "cut at {len}"
            );
        }
        // A frame header too short to hold the size.
        let mut short = vec![0xFF, 0xD8];
        short.extend(segment(0xC0, &[8, 0, 30]));
        assert_eq!(
            describe(&short),
            Err(ImageError::Malformed(UnsupportedImage::Truncated)),
            "short SOF"
        );
    }

    #[test]
    fn describe_rejects_a_jpeg_without_a_frame_header() {
        let mut scan_first = vec![0xFF, 0xD8];
        scan_first.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
        let mut not_a_marker = vec![0xFF, 0xD8];
        not_a_marker.extend_from_slice(&[0x12, 0x34]);
        for (case, bytes) in [
            ("end", vec![0xFF, 0xD8, 0xFF, 0xD9]),
            ("scan", scan_first),
            ("no marker", not_a_marker),
        ] {
            assert_eq!(
                describe(&bytes),
                Err(ImageError::Malformed(UnsupportedImage::NoFrameHeader)),
                "{case}"
            );
        }
        assert_eq!(
            describe(&jpeg(0xC0, 8, 0, 30)),
            Err(ImageError::Malformed(UnsupportedImage::ZeroSize))
        );
        assert_eq!(
            describe(&jpeg(0xC2, 8, 40, 0)),
            Err(ImageError::Malformed(UnsupportedImage::ZeroSize))
        );
    }

    #[test]
    fn describe_reads_a_still_and_an_animated_gif() {
        let one = gif(40, 30, 1);
        assert_eq!(describe(&one), still(&one, ImageKind::Gif, 40, 30), "one");
        let mut old = one.clone();
        old[..6].copy_from_slice(b"GIF87a");
        assert_eq!(describe(&old), still(&old, ImageKind::Gif, 40, 30), "87a");
        // Without the trailer, the bytes end after the last block.
        let open = &one[..one.len() - 1];
        assert_eq!(describe(open), still(open, ImageKind::Gif, 40, 30), "open");

        let two = gif(3, 2, 2);
        assert_eq!(describe(&two), animated(ImageKind::Gif, &two), "two");
        let three = gif(3, 2, 3);
        assert_eq!(describe(&three), animated(ImageKind::Gif, &three), "three");
        // Nothing after the trailer is read.
        let mut tail = one.clone();
        tail.extend_from_slice(b"\x2C\xFF\xFF");
        assert_eq!(
            describe(&tail),
            still(&tail, ImageKind::Gif, 40, 30),
            "tail"
        );
    }

    #[test]
    fn describe_reads_a_gif_with_a_local_colour_table() {
        let mut bytes = gif(3, 2, 1);
        // No global table: the frame brings its own of 4 colours.
        bytes[10] = 0;
        bytes.drain(13..19);
        let frame = bytes.iter().position(|&b| b == 0x2C).unwrap();
        bytes[frame + 9] = 0x81;
        bytes.splice(frame + 10..frame + 10, [7u8; 12]);
        assert_eq!(describe(&bytes), still(&bytes, ImageKind::Gif, 3, 2));
        // Two such frames are an animation.
        let one = bytes[frame - 8..bytes.len() - 1].to_vec();
        let mut two = bytes[..bytes.len() - 1].to_vec();
        two.extend_from_slice(&one);
        two.push(0x3B);
        assert_eq!(describe(&two), animated(ImageKind::Gif, &two));
    }

    #[test]
    fn describe_rejects_a_gif_cut_inside_a_block() {
        let whole = gif(3, 2, 2);
        // Every cut that is not between two blocks breaks one: after the
        // signature, the screen of 7 bytes and the table of 6 come the
        // comment, the loop, and a control and an image for each frame.
        let between: Vec<usize> = {
            let mut at = 6 + 7 + 6;
            let mut ends = vec![at];
            for len in [9, 19, 8, 10 + GIF_FRAME_DATA, 8, 10 + GIF_FRAME_DATA] {
                at += len;
                ends.push(at);
            }
            ends
        };
        assert_eq!(between.last(), Some(&(whole.len() - 1)));
        for len in 6..whole.len() - 1 {
            let cut = &whole[..len];
            if between.contains(&len) {
                assert!(describe(cut).is_ok(), "cut at {len}");
            } else {
                assert_eq!(
                    describe(cut),
                    Err(ImageError::Malformed(UnsupportedImage::Truncated)),
                    "cut at {len}"
                );
            }
        }
        // A sub-block that declares more bytes than the file has.
        let mut long = gif(3, 2, 1);
        let comment = long.iter().position(|&b| b == 0xFE).unwrap();
        long[comment + 1] = 0xF0;
        assert_eq!(
            describe(&long),
            Err(ImageError::Malformed(UnsupportedImage::Truncated))
        );
    }

    #[test]
    fn describe_rejects_a_gif_with_an_unknown_block_or_zero_size() {
        let mut unknown = gif(3, 2, 1);
        let end = unknown.len() - 1;
        unknown.insert(end, 0x00);
        assert_eq!(
            describe(&unknown),
            Err(ImageError::Malformed(UnsupportedImage::UnknownBlock))
        );
        for (width, height) in [(0, 2), (3, 0)] {
            assert_eq!(
                describe(&gif(width, height, 1)),
                Err(ImageError::Malformed(UnsupportedImage::ZeroSize)),
                "{width}x{height}"
            );
        }
    }

    /// The bytes of a frame's image data in `gif`.
    const GIF_FRAME_DATA: usize = 5;

    /// An `svg` root in the SVG namespace with `attributes` and `body`.
    fn svg(attributes: &str, body: &str) -> Vec<u8> {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}>{body}</svg>"#).into_bytes()
    }

    #[test]
    fn describe_reads_the_size_of_an_svg() {
        for (attributes, width, height) in [
            (r#"width="48" height="32""#, 48, 32),
            // Decimals round up, and `px` is the unit already.
            (r#"width="48.5px" height="32""#, 49, 32),
            (r#"width=" 7.01 " height="1e1""#, 8, 10),
            // Without both numbers, the last two of `viewBox`.
            (r#"viewBox="0 0 24 24""#, 24, 24),
            (r#"viewBox="0,0,24,24""#, 24, 24),
            (r#"viewBox=" -4 -4, 40.2  30 ""#, 41, 30),
            (r#"width="48" viewBox="0 0 24 16""#, 24, 16),
            (r#"width="100%" height="100%" viewBox="0 0 24 16""#, 24, 16),
            (r#"width="2em" height="32" viewBox="0 0 24 16""#, 24, 16),
            (r#"width="-1" height="32" viewBox="0 0 24 16""#, 24, 16),
        ] {
            let bytes = svg(attributes, "<rect width=\"1\" height=\"1\"/>");
            assert_eq!(
                describe(&bytes),
                still(&bytes, ImageKind::Svg, width, height),
                "{attributes}"
            );
        }
        // A root without content, and what may come before and after it.
        for text in [
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="5" height="6"/>"#,
            concat!(
                "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" ",
                "\"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n",
                "<!-- drawn by hand -->\n",
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"5\" height=\"6\">",
                "<g><title>x</title></g></svg>\n<!-- end -->\n",
            ),
            r#"<s:svg xmlns:s="http://www.w3.org/2000/svg" width="5" height="6"></s:svg>"#,
        ] {
            assert_eq!(
                describe(text.as_bytes()),
                still(text.as_bytes(), ImageKind::Svg, 5, 6),
                "{text}"
            );
        }
    }

    #[test]
    fn describe_rejects_an_svg_without_a_size() {
        for attributes in [
            "",
            r#"width="48""#,
            r#"width="2em" height="2em""#,
            r#"width="100%" height="100%""#,
            r#"width="0" height="32" viewBox="0 0 24 24""#,
            r#"width="48" height="0.0px""#,
            r#"width="-1" height="32""#,
            r#"width="inf" height="32""#,
            r#"viewBox="0 0 24""#,
            r#"viewBox="0 0 24 24 24""#,
            r#"viewBox="0 0 24 x""#,
            r#"viewBox="0 0 0 24""#,
            r#"viewBox="0 0 24 -24""#,
            r#"viewBox="0 0 NaN 24""#,
            r#"viewBox="0 0 inf 24""#,
        ] {
            assert_eq!(
                describe(&svg(attributes, "")),
                Err(ImageError::Malformed(UnsupportedImage::ZeroSize)),
                "{attributes}"
            );
        }
    }

    #[test]
    fn describe_rejects_an_svg_without_its_namespace() {
        for text in [
            r#"<svg width="48" height="32"/>"#,
            r#"<svg xmlns="http://www.w3.org/1999/xhtml" width="48" height="32"/>"#,
            r#"<x:svg xmlns:x="http://example.com/svg" width="48" height="32"/>"#,
            r#"<svg/>"#,
        ] {
            assert_eq!(
                describe(text.as_bytes()),
                Err(ImageError::Malformed(UnsupportedImage::NoSvgNamespace)),
                "{text}"
            );
        }
    }

    #[test]
    fn describe_takes_text_that_is_not_an_svg_for_no_image() {
        let well_sized = r#"xmlns="http://www.w3.org/2000/svg" width="4" height="4""#;
        for text in [
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/></html>"#.to_string(),
            r#"<svgx xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#.to_string(),
            // Not well-formed: unclosed, mismatched, two roots, text around the root.
            format!("<svg {well_sized}>"),
            format!("<svg {well_sized}><g></svg>"),
            format!("<svg {well_sized}><g></h></svg>"),
            format!("<svg {well_sized}/><svg {well_sized}/>"),
            format!("text <svg {well_sized}/>"),
            format!("<svg {well_sized}/> text"),
            format!("<svg {well_sized}/>&amp;"),
            format!("<svg {well_sized}/><![CDATA[x]]>"),
            format!(r#"<svg {well_sized} width="5"/>"#),
            format!("<svg {well_sized} width/>"),
        ] {
            assert_eq!(
                describe(text.as_bytes()),
                Err(ImageError::NotAnImage),
                "{text}"
            );
        }
        // Bytes that are not UTF-8.
        let mut latin = svg(r#"width="4" height="4""#, "");
        latin.insert(5, 0xE9);
        assert_eq!(describe(&latin), Err(ImageError::NotAnImage));
    }

    #[test]
    fn describe_reports_an_animated_svg() {
        let still_svg = svg(
            r#"width="4" height="4""#,
            "<rect width=\"4\" height=\"4\"/>",
        );
        assert_eq!(
            describe(&still_svg),
            still(&still_svg, ImageKind::Svg, 4, 4)
        );
        for body in [
            r#"<rect width="4" height="4"><animate attributeName="x" to="2" dur="1s"/></rect>"#,
            r#"<g><animateTransform attributeName="transform" type="rotate" to="90" dur="1s"/></g>"#,
            r#"<circle r="1"><animateMotion path="M0,0 L2,2" dur="1s"></animateMotion></circle>"#,
            r#"<rect width="4" height="4"><set attributeName="fill" to="red" begin="1s"/></rect>"#,
            "<style>@keyframes spin { to { transform: rotate(1turn) } }</style>",
            "<style><![CDATA[@keyframes spin { to { opacity: 0 } }]]></style>",
        ] {
            let bytes = svg(r#"width="3" height="2""#, body);
            assert_eq!(describe(&bytes), animated(ImageKind::Svg, &bytes), "{body}");
        }
    }
}
