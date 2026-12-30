//! An animated image at about ten frames a second: its own file without the
//! frames that nothing needs. Only the container is read and written again: no
//! pixel is decoded or compressed.

use std::ops::Range;

use plinth_domain::ImageKind;

use crate::image_check::{
    le16, le24, png_chunks, skip_colour_table, skip_sub_blocks, webp_chunks, webp_image_size,
    GIF_SIGNATURES, PNG_SIGNATURE,
};

/// The milliseconds from a turn to show a frame to the next one: ten a second.
const TURN: u64 = 100;
/// The most frames a second of an animation that is slow enough.
const SLOW_ENOUGH: u64 = 12;
/// Up to this many microseconds, the webview shows a frame for
/// [`NO_TIME_SHOWN`]: Chromium takes them for a file that says nothing.
const NO_TIME: u64 = 10_000;
const NO_TIME_SHOWN: u64 = 100_000;

/// `bytes` without the frames that can go, at about ten a second. `None` if it
/// cannot be done, or if there is no need.
///
/// A frame can go when nothing painted after it needs it: the next one covers
/// it, or it undoes itself, or it is the last one. Its time goes to the one
/// before it, so the loop lasts the same. What breaks the rules of its format,
/// or is not known here, is never guessed: the whole animation is left as it is.
pub fn slowed(bytes: &[u8], kind: ImageKind) -> Option<Vec<u8>> {
    match kind {
        ImageKind::Webp => slowed_webp(bytes),
        ImageKind::Png => slowed_apng(bytes),
        ImageKind::Gif => slowed_gif(bytes),
        ImageKind::Svg | ImageKind::Jpeg => None,
    }
}

/// The box a frame is painted in, in pixels of the whole image.
#[derive(Debug, Clone, Copy)]
struct Area {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

impl Area {
    /// Its right and its bottom, or `None` for one that is empty or has no end.
    fn end(self) -> Option<(u32, u32)> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let right = self.left.checked_add(self.width)?;
        Some((right, self.top.checked_add(self.height)?))
    }

    /// Whether all of `other` is in it. One that is empty is in none.
    fn holds(self, other: Area) -> bool {
        let (Some(end), Some(others)) = (self.end(), other.end()) else {
            return false;
        };
        self.left <= other.left && self.top <= other.top && end.0 >= others.0 && end.1 >= others.1
    }
}

/// What has to be known of a frame to say whether it can go.
struct Frame {
    area: Area,
    /// How long it is shown, in microseconds.
    time: u64,
    /// Nothing under its box is seen through it.
    covers: bool,
    /// What was under it comes back once it has been shown.
    undone: bool,
}

/// How long the webview shows a frame that asks for `time`, in microseconds.
fn shown_for(time: u64) -> u64 {
    if time <= NO_TIME {
        NO_TIME_SHOWN
    } else {
        time
    }
}

/// For each frame, those whose time it takes, itself first, or `None` if it
/// goes. Nothing at all if none can go, or if what is left would not be slow.
fn turns(frames: &[Frame]) -> Option<Vec<Option<Range<usize>>>> {
    let total: u64 = frames.iter().map(|frame| frame.time).sum();
    let is_slow = |count: usize| count as u64 * 1_000_000 <= total * SLOW_ENOUGH;
    if is_slow(frames.len()) {
        return None;
    }
    let mut turns: Vec<Option<Range<usize>>> = Vec::with_capacity(frames.len());
    let (mut kept, mut count) = (0, 0);
    let (mut now, mut next) = (0, 0);
    for (index, frame) in frames.iter().enumerate() {
        // Three frames of a fifteenth of a second are 200 ms, not a bit less.
        let at = (now + 500) / 1000;
        // The first one never does: its turn is the first.
        let can_go = frame.undone
            || frames
                .get(index + 1)
                .is_none_or(|after| after.covers && !after.undone && after.area.holds(frame.area));
        if at < next && can_go {
            turns.push(None);
            if let Some(Some(turn)) = turns.get_mut(kept) {
                turn.end = index + 1;
            }
        } else {
            turns.push(Some(index..index + 1));
            (kept, count) = (index, count + 1);
            // One that stays before its turn puts off the next one, but not for long.
            next = (next + TURN).min(at + 2 * TURN);
            if next <= at {
                next = at - (at - next) % TURN + TURN;
            }
        }
        now += frame.time;
    }
    // With a single one it would stand still, and that is another choice.
    (1 < count && count < frames.len() && is_slow(count)).then_some(turns)
}

/// How long the frames of `turn` are shown in all, in microseconds.
fn time_of(frames: &[Frame], turn: Range<usize>) -> u64 {
    frames[turn].iter().map(|frame| frame.time).sum()
}

fn slowed_webp(bytes: &[u8]) -> Option<Vec<u8>> {
    let (header, rest) = bytes.split_at_checked(12)?;
    let declared = u32::from_le_bytes(header[4..8].try_into().ok()?);
    if &header[..4] != b"RIFF"
        || &header[8..] != b"WEBP"
        || usize::try_from(declared).ok()? != bytes.len() - 8
    {
        return None;
    }
    let mut canvas = None;
    let mut has_loop = false;
    let mut frames = Vec::new();
    // Each chunk as it is, and the frame it is.
    let mut parts = Vec::new();
    for chunk in webp_chunks(rest) {
        let chunk = chunk.ok()?;
        // Only the last one can lack its padding.
        if chunk.whole.len() % 2 == 1 {
            return None;
        }
        let frame = match (chunk.kind, canvas) {
            (b"VP8X", None) => {
                let data = chunk.data.get(..10)?;
                canvas = Some(Area {
                    left: 0,
                    top: 0,
                    width: le24(&data[4..7]) + 1,
                    height: le24(&data[7..10]) + 1,
                });
                None
            }
            // The first is the `VP8X`, and there are not two.
            (_, None) | (b"VP8X", _) => return None,
            // An animation has its pixels in its frames.
            (b"VP8 " | b"VP8L" | b"ALPH", _) => return None,
            (b"ANIM", _) if !has_loop && frames.is_empty() => {
                has_loop = true;
                None
            }
            (b"ANIM", _) => return None,
            (b"ANMF", Some(canvas)) if has_loop => {
                frames.push(webp_frame(chunk.data).filter(|frame| canvas.holds(frame.area))?);
                Some(frames.len() - 1)
            }
            (b"ANMF", _) => return None,
            _ => None,
        };
        parts.push((frame, chunk.whole));
    }

    let turns = turns(&frames)?;
    let mut slow = Vec::with_capacity(bytes.len());
    slow.extend_from_slice(header);
    for (frame, whole) in parts {
        let Some(frame) = frame else {
            slow.extend_from_slice(whole);
            continue;
        };
        let Some(turn) = turns[frame].clone() else {
            continue;
        };
        let at = slow.len();
        slow.extend_from_slice(whole);
        if turn.len() > 1 {
            let time = u32::try_from(time_of(&frames, turn) / 1000).ok()?;
            let [low, middle, high, 0] = time.to_le_bytes() else {
                return None;
            };
            // After the name, the length, the place and the size.
            slow[at + 20..at + 23].copy_from_slice(&[low, middle, high]);
        }
    }
    let length = u32::try_from(slow.len() - 8).ok()?;
    slow[4..8].copy_from_slice(&length.to_le_bytes());
    Some(slow)
}

/// The frame of an `ANMF` with `data`: its place and its size, its time and its
/// flags, then its own chunks.
fn webp_frame(data: &[u8]) -> Option<Frame> {
    let (header, rest) = data.split_at_checked(16)?;
    let area = Area {
        left: le24(&header[0..3]) * 2,
        top: le24(&header[3..6]) * 2,
        width: le24(&header[6..9]) + 1,
        height: le24(&header[9..12]) + 1,
    };
    // Whether it has transparency, and whether its pixels were already read.
    let (mut has_alpha, mut is_painted, mut is_lossy) = (false, false, false);
    for chunk in webp_chunks(rest) {
        let chunk = chunk.ok()?;
        match chunk.kind {
            b"ALPH" if !has_alpha && !is_painted => has_alpha = true,
            b"VP8 " | b"VP8L" if !is_painted => {
                if webp_image_size(&chunk).ok()? != (area.width, area.height) {
                    return None;
                }
                (is_painted, is_lossy) = (true, chunk.kind == b"VP8 ");
            }
            b"ALPH" | b"VP8 " | b"VP8L" => return None,
            _ => {}
        }
    }
    let replaces = header[15] & 0x02 != 0;
    is_painted.then(|| Frame {
        area,
        time: shown_for(u64::from(le24(&header[12..15])) * 1000),
        covers: replaces || (is_lossy && !has_alpha),
        undone: false,
    })
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn be16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

/// The remainders of the CRC of a PNG for each byte.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut rest = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            rest = if rest & 1 == 1 {
                0xEDB8_8320 ^ (rest >> 1)
            } else {
                rest >> 1
            };
            bit += 1;
        }
        table[byte] = rest;
        byte += 1;
    }
    table
};

/// The CRC of a chunk of a PNG, over its type and its data.
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, &byte| {
        CRC_TABLE[usize::from(crc as u8 ^ byte)] ^ (crc >> 8)
    })
}

/// Puts in `file` the CRC of its last chunk, which begins at `at` and has
/// changed.
fn check_again(file: &mut [u8], at: usize) {
    let end = file.len() - 4;
    let check = crc(&file[at + 4..end]);
    file[end..].copy_from_slice(&check.to_be_bytes());
}

fn slowed_apng(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut canvas = None;
    let mut count = None;
    let mut frames: Vec<Frame> = Vec::new();
    // The time of each frame, as it is written.
    let mut delays = Vec::new();
    let mut sequence = 0;
    let mut has_pixels = false;
    let mut is_over = false;
    let mut parts = Vec::new();
    for chunk in png_chunks(bytes.strip_prefix(PNG_SIGNATURE)?) {
        let chunk = chunk.ok()?;
        let end = chunk.whole.len() - 4;
        if is_over || crc(&chunk.whole[4..end]) != be32(&chunk.whole[end..]) {
            return None;
        }
        // Those of the animation are numbered one after another.
        if matches!(chunk.kind, b"fcTL" | b"fdAT") {
            if be32(chunk.data.get(..4)?) != sequence {
                return None;
            }
            sequence += 1;
        }
        let frame = match (chunk.kind, canvas) {
            (b"IHDR", None) if chunk.data.len() == 13 => {
                canvas = Some(Area {
                    left: 0,
                    top: 0,
                    width: be32(&chunk.data[..4]),
                    height: be32(&chunk.data[4..8]),
                });
                None
            }
            (_, None) | (b"IHDR", _) => return None,
            (b"acTL", _) if count.is_none() && chunk.data.len() == 8 => {
                count = Some(be32(&chunk.data[..4]));
                None
            }
            (b"acTL", _) => return None,
            (b"fcTL", Some(canvas)) => {
                // The frame before it has to have been painted.
                if chunk.data.len() != 26 || !(frames.is_empty() || has_pixels) {
                    return None;
                }
                frames.push(apng_frame(chunk.data).filter(|frame| canvas.holds(frame.area))?);
                delays.push((be16(&chunk.data[20..]), be16(&chunk.data[22..])));
                has_pixels = false;
                Some(frames.len() - 1)
            }
            // Before any frame, it is the picture for who cannot animate it.
            (b"IDAT", _) if frames.is_empty() => None,
            (b"IDAT", _) if frames.len() == 1 => {
                has_pixels = true;
                Some(0)
            }
            (b"fdAT", _) if !frames.is_empty() => {
                has_pixels = true;
                Some(frames.len() - 1)
            }
            (b"IDAT" | b"fdAT", _) => return None,
            (b"IEND", _) => {
                is_over = true;
                None
            }
            _ => None,
        };
        parts.push((frame, chunk));
    }
    if !is_over || !has_pixels || usize::try_from(count?).ok()? != frames.len() {
        return None;
    }

    let turns = turns(&frames)?;
    let mut slow = Vec::with_capacity(bytes.len());
    slow.extend_from_slice(PNG_SIGNATURE);
    let mut sequence: u32 = 0;
    for (frame, chunk) in parts {
        let turn = match frame.map(|frame| turns[frame].clone()) {
            Some(None) => continue,
            Some(turn) => turn,
            None => None,
        };
        let at = slow.len();
        slow.extend_from_slice(chunk.whole);
        // After the length and the name.
        let data = &mut slow[at + 8..];
        match chunk.kind {
            b"acTL" => {
                let left = turns.iter().flatten().count();
                data[..4].copy_from_slice(&u32::try_from(left).ok()?.to_be_bytes());
            }
            b"fcTL" | b"fdAT" => {
                data[..4].copy_from_slice(&sequence.to_be_bytes());
                sequence += 1;
            }
            _ => continue,
        }
        if let (b"fcTL", Some(turn)) = (chunk.kind, turn) {
            if turn.len() > 1 {
                let (over, under) = delay_of(&frames, &delays, turn)?;
                data[20..22].copy_from_slice(&over.to_be_bytes());
                data[22..24].copy_from_slice(&under.to_be_bytes());
            }
        }
        check_again(&mut slow, at);
    }
    Some(slow)
}

/// The frame of an `fcTL` with `data`, 26 bytes: its number, its size and its
/// place, its time as a fraction of a second, and what is done with what was
/// there once it is over and before it.
fn apng_frame(data: &[u8]) -> Option<Frame> {
    let (after, blend) = (data[24], data[25]);
    if after > 2 || blend > 1 {
        return None;
    }
    let (over, under) = (be16(&data[20..]), be16(&data[22..]));
    // A PNG counts hundredths when it does not say what.
    let under = if under == 0 { 100 } else { u64::from(under) };
    Some(Frame {
        area: Area {
            left: be32(&data[12..]),
            top: be32(&data[16..]),
            width: be32(&data[4..]),
            height: be32(&data[8..]),
        },
        time: shown_for((u64::from(over) * 1_000_000 + under / 2) / under),
        covers: blend == 0,
        undone: after == 2,
    })
}

/// The time of the frames of `turn` as a fraction of a second: in the one they
/// are written in if it is the same, or else in thousandths.
fn delay_of(frames: &[Frame], delays: &[(u16, u16)], turn: Range<usize>) -> Option<(u16, u16)> {
    let under = delays[turn.start].1;
    let is_exact = turn
        .clone()
        .all(|frame| delays[frame].1 == under && frames[frame].time != NO_TIME_SHOWN);
    let sum: u32 = delays[turn.clone()]
        .iter()
        .map(|delay| u32::from(delay.0))
        .sum();
    match u16::try_from(sum) {
        Ok(over) if is_exact => Some((over, under)),
        _ => {
            let time = (time_of(frames, turn) + 500) / 1000;
            Some((u16::try_from(time).ok()?, 1000))
        }
    }
}

fn slowed_gif(bytes: &[u8]) -> Option<Vec<u8>> {
    let after = GIF_SIGNATURES
        .iter()
        .find_map(|signature| bytes.strip_prefix(*signature))?;
    // The width, the height, the flags, the background colour and the aspect.
    let (screen, rest) = after.split_at_checked(7)?;
    let canvas = Area {
        left: 0,
        top: 0,
        width: le16(&screen[..2]),
        height: le16(&screen[2..4]),
    };
    let mut rest = skip_colour_table(rest, screen[4]).ok()?;
    let mut frames = Vec::new();
    let mut parts = vec![(None, &bytes[..bytes.len() - rest.len()])];
    // The block that says how the next image is shown, and where it is in `parts`.
    let mut control: Option<(usize, &[u8])> = None;
    loop {
        let block = rest;
        let (&introducer, after) = rest.split_first()?;
        let mut frame = None;
        match introducer {
            0x3B if after.is_empty() && control.is_none() => {
                parts.push((None, block));
                break;
            }
            0x21 => {
                let (&label, after) = after.split_first()?;
                rest = skip_sub_blocks(after).ok()?;
                match label {
                    // Four bytes, and there are not two for the same image.
                    0xF9 => {
                        let data = after.get(..6).filter(|data| data[0] == 4 && data[5] == 0)?;
                        if control.is_some() {
                            return None;
                        }
                        control = Some((parts.len(), &data[1..5]));
                    }
                    // A comment, or what an application says, as how many times it repeats.
                    0xFE | 0xFF => {}
                    // A text is painted too, and by nobody.
                    _ => return None,
                }
            }
            0x2C => {
                let (descriptor, after) = after.split_at_checked(9)?;
                let after = skip_colour_table(after, descriptor[8]).ok()?;
                rest = skip_sub_blocks(after.get(1..)?).ok()?;
                let area = Area {
                    left: le16(&descriptor[..2]),
                    top: le16(&descriptor[2..4]),
                    width: le16(&descriptor[4..6]),
                    height: le16(&descriptor[6..8]),
                };
                frames.push(gif_frame(area, control).filter(|frame| canvas.holds(frame.area))?);
                frame = Some(frames.len() - 1);
                if let Some((at, _)) = control.take() {
                    parts[at].0 = frame;
                }
            }
            _ => return None,
        }
        parts.push((frame, &block[..block.len() - rest.len()]));
    }

    let turns = turns(&frames)?;
    let mut slow = Vec::with_capacity(bytes.len());
    for (frame, whole) in parts {
        let turn = match frame.map(|frame| turns[frame].clone()) {
            Some(None) => continue,
            Some(turn) => turn,
            None => None,
        };
        let Some(turn) = turn.filter(|turn| turn.len() > 1) else {
            slow.extend_from_slice(whole);
            continue;
        };
        let time = u16::try_from(time_of(&frames, turn) / 10_000).ok()?;
        let at = slow.len();
        slow.extend_from_slice(whole);
        if whole[0] == 0x21 {
            // After the introducer, the label, the length and the flags.
            slow[at + 4..at + 6].copy_from_slice(&time.to_le_bytes());
        }
    }
    Some(slow)
}

/// The image of a GIF in `area`, with the four bytes of the block that says how
/// it is shown: its flags, its time in hundredths and its transparent colour.
fn gif_frame(area: Area, control: Option<(usize, &[u8])>) -> Option<Frame> {
    let [flags, low, high, _] = *control?.1 else {
        return None;
    };
    let after = (flags >> 2) & 7;
    (after <= 3).then(|| Frame {
        area,
        time: shown_for(u64::from(u16::from_le_bytes([low, high])) * 10_000),
        covers: flags & 1 == 0,
        undone: after == 3,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::codecs::gif::GifDecoder;
    use image::codecs::png::PngDecoder;
    use image::codecs::webp::WebPDecoder;
    use image::{AnimationDecoder, ExtendedColorType, ImageEncoder, ImageFormat, Rgba, RgbaImage};

    use super::*;
    use crate::image_check::describe;
    use crate::image_check::test_images::{self, chunk, ihdr, png_from, vp8x, webp};

    /// The formats with animations that can be slowed.
    const KINDS: [ImageKind; 3] = [ImageKind::Webp, ImageKind::Gif, ImageKind::Png];
    /// The side of the films.
    const SIDE: u32 = 24;

    /// What is done with a frame when its time is over.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum After {
        Stays,
        /// Its box is cleared.
        Clears,
        /// What was under it comes back. A WebP has no such thing.
        Restores,
    }

    /// A frame of a film: a box of one colour, or half of it with `holes`.
    #[derive(Debug, Clone, Copy)]
    struct Frame {
        /// Its left, its top, its width and its height. The left and the top
        /// are even, as a WebP has them.
        at: (u32, u32, u32, u32),
        ms: u32,
        /// Every other column is transparent.
        holes: bool,
        /// What is under it is seen through its transparent pixels, or would
        /// be if it had any.
        over: bool,
        after: After,
    }

    const WHOLE: Frame = Frame {
        at: (0, 0, SIDE, SIDE),
        ms: 67,
        holes: false,
        over: false,
        after: After::Stays,
    };

    /// The frame `index` as a picture. No two have the same colour.
    fn picture(index: usize, frame: Frame) -> RgbaImage {
        let index = u8::try_from(index).unwrap();
        let colour = Rgba([index * 2, 255 - index, index.wrapping_mul(53), 255]);
        let (_, _, width, height) = frame.at;
        RgbaImage::from_fn(width, height, |x, _| {
            if frame.holes && x % 2 == 1 {
                Rgba([0, 0, 0, 0])
            } else {
                colour
            }
        })
    }

    /// The picture as a file of its own.
    fn encoded(picture: &RgbaImage, format: ImageFormat) -> Vec<u8> {
        let mut file = Cursor::new(Vec::new());
        picture.write_to(&mut file, format).unwrap();
        file.into_inner()
    }

    /// `frames` as an animation of `kind` that plays for ever.
    fn film(kind: ImageKind, frames: &[Frame]) -> Vec<u8> {
        match kind {
            ImageKind::Webp => webp_film(frames),
            ImageKind::Gif => gif_film(frames),
            ImageKind::Png => {
                let delays: Vec<_> = frames.iter().map(|frame| (frame.ms, 1000)).collect();
                apng_film(frames, &delays)
            }
            other => panic!("{other:?} has no films"),
        }
    }

    /// The data of an `ANMF` for `frame`, with `image` as its chunks.
    fn anmf(frame: Frame, image: &[u8]) -> Vec<u8> {
        let (x, y, width, height) = frame.at;
        let mut data = Vec::new();
        for value in [x / 2, y / 2, width - 1, height - 1, frame.ms] {
            data.extend_from_slice(&value.to_le_bytes()[..3]);
        }
        assert!(frame.after != After::Restores, "a WebP does not restore");
        data.push(u8::from(!frame.over) << 1 | u8::from(frame.after == After::Clears));
        data.extend_from_slice(image);
        data
    }

    fn webp_film(frames: &[Frame]) -> Vec<u8> {
        let mut chunks = vec![
            (b"VP8X", vp8x(0x12, SIDE, SIDE)),
            (b"ANIM", vec![0, 0, 0, 0, 0, 0]),
        ];
        for (index, &frame) in frames.iter().enumerate() {
            // Its `VP8L`, without the header of the file.
            let still = encoded(&picture(index, frame), ImageFormat::WebP);
            chunks.push((b"ANMF", anmf(frame, &still[12..])));
        }
        chunks.push((b"XMP ", b"<x/>".to_vec()));
        webp(&chunks)
    }

    /// The loop of a GIF, for ever.
    const NETSCAPE: &[u8] = b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00";

    fn gif_film(frames: &[Frame]) -> Vec<u8> {
        let side = u16::try_from(SIDE).unwrap().to_le_bytes();
        let mut file = [b"GIF89a".as_slice(), &side, &side, &[0, 0, 0], NETSCAPE].concat();
        for (index, &frame) in frames.iter().enumerate() {
            let still = encoded(&picture(index, frame), ImageFormat::Gif);
            // After the header and the size there may be a table of colours, and
            // then the control of the image, 8 bytes, and the image.
            let table = match still[10] {
                packed if packed & 0x80 != 0 => 3 << ((packed & 7) + 1),
                _ => 0,
            };
            let control = &still[13 + table..][..8];
            assert_eq!(control[..3], [0x21, 0xF9, 4]);
            let image = &still[13 + table + 8..still.len() - 1];
            assert_eq!((image[0], image[9] & 0x80), (0x2C, 0x80), "its own colours");
            assert_eq!(control[3] & 1 == 1, frame.holes, "it says what is clear");
            assert_eq!(frame.ms % 10, 0, "a GIF counts hundredths");

            let after = match frame.after {
                After::Stays => 1,
                After::Clears => 2,
                After::Restores => 3,
            };
            file.extend_from_slice(&[0x21, 0xF9, 4, after << 2 | control[3] & 1]);
            file.extend_from_slice(&u16::try_from(frame.ms / 10).unwrap().to_le_bytes());
            file.extend_from_slice(&[control[6], 0, 0x2C]);
            for place in [frame.at.0, frame.at.1] {
                file.extend_from_slice(&u16::try_from(place).unwrap().to_le_bytes());
            }
            file.extend_from_slice(&image[5..]);
        }
        file.push(0x3B);
        file
    }

    /// An APNG of `frames`, each shown for its fraction of a second of `delays`.
    fn apng_film(frames: &[Frame], delays: &[(u32, u32)]) -> Vec<u8> {
        let count = u32::try_from(frames.len()).unwrap();
        let mut chunks = vec![
            ihdr(SIDE, SIDE),
            chunk(b"acTL", &[count.to_be_bytes(), [0; 4]].concat()),
            chunk(b"tEXt", b"Title\0film"),
        ];
        let mut sequence = 0u32;
        let mut next = || {
            sequence += 1;
            (sequence - 1).to_be_bytes()
        };
        for (index, (&frame, delay)) in frames.iter().zip(delays).enumerate() {
            let (x, y, width, height) = frame.at;
            let mut control = next().to_vec();
            for value in [width, height, x, y] {
                control.extend_from_slice(&value.to_be_bytes());
            }
            for value in [delay.0, delay.1] {
                control.extend_from_slice(&u16::try_from(value).unwrap().to_be_bytes());
            }
            control.push(match frame.after {
                After::Stays => 0,
                After::Clears => 1,
                After::Restores => 2,
            });
            control.push(u8::from(frame.over));
            chunks.push(chunk(b"fcTL", &control));

            let mut still = Vec::new();
            image::codecs::png::PngEncoder::new(&mut still)
                .write_image(
                    &picture(index, frame),
                    width,
                    height,
                    ExtendedColorType::Rgba8,
                )
                .unwrap();
            for (name, data) in png_chunks(&still) {
                if &name == b"IDAT" {
                    chunks.push(if index == 0 {
                        chunk(b"IDAT", &data)
                    } else {
                        chunk(b"fdAT", &[&next()[..], &data].concat())
                    });
                }
            }
        }
        chunks.push(chunk(b"IEND", &[]));
        png_from(&chunks)
    }

    /// The chunks of a PNG, each with its name and its data.
    fn png_chunks(file: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
        let mut rest = &file[8..];
        let mut chunks = Vec::new();
        while !rest.is_empty() {
            let length = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
            chunks.push((rest[4..8].try_into().unwrap(), rest[8..8 + length].to_vec()));
            rest = &rest[length + 12..];
        }
        chunks
    }

    /// What is seen of an animation: when each frame begins, in milliseconds,
    /// with all that is on screen then, and how long it is in all.
    fn seen(kind: ImageKind, file: &[u8]) -> (Vec<(f64, RgbaImage)>, f64) {
        let file = Cursor::new(file);
        let frames = match kind {
            ImageKind::Webp => WebPDecoder::new(file).unwrap().into_frames(),
            ImageKind::Gif => GifDecoder::new(file).unwrap().into_frames(),
            ImageKind::Png => PngDecoder::new(file).unwrap().apng().unwrap().into_frames(),
            other => panic!("{other:?} has no frames"),
        };
        let mut at = 0.0;
        let mut seen = Vec::new();
        for frame in frames {
            let frame = frame.expect("every frame is whole");
            let (over, under) = frame.delay().numer_denom_ms();
            seen.push((at, frame.into_buffer()));
            at += f64::from(over) / f64::from(under);
        }
        (seen, at)
    }

    /// When each frame of an animation begins, in whole milliseconds.
    fn beginnings(kind: ImageKind, file: &[u8]) -> Vec<u32> {
        let (frames, _) = seen(kind, file);
        frames.iter().map(|(at, _)| at.round() as u32).collect()
    }

    /// Fails unless `slow` is `file` with fewer frames, at 12 a second at most,
    /// that shows the same as `file` whenever one begins, in the same time.
    fn assert_the_same(kind: ImageKind, file: &[u8], slow: &[u8], what: &str) {
        let facts = describe(slow).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!((facts.kind, facts.animated), (kind, true), "{what}");
        assert_eq!((facts.width, facts.height), (SIDE, SIDE), "{what}");
        let ((before, long), (after, still_long)) = (seen(kind, file), seen(kind, slow));
        assert!(
            (long - still_long).abs() < 0.5,
            "{what}: {long} ms, then {still_long}"
        );
        assert!(after.len() < before.len(), "{what}: {} frames", after.len());
        let rate = after.len() as f64 * 1000.0 / long;
        assert!(rate <= 12.0, "{what}: {rate} frames a second");
        for (at, picture) in &after {
            let (_, original) = before
                .iter()
                .find(|(then, _)| (then - at).abs() < 0.5)
                .unwrap_or_else(|| panic!("{what}: no frame began at {at} ms"));
            assert!(
                original == picture,
                "{what}: at {at} ms it is another picture"
            );
        }
    }

    /// `count` whole frames of about 15 a second, in 200 ms every three.
    fn fifteen_a_second(count: usize) -> Vec<Frame> {
        let ms = [70, 70, 60];
        (0..count)
            .map(|index| Frame {
                ms: ms[index % 3],
                ..WHOLE
            })
            .collect()
    }

    #[test]
    fn ten_a_second_from_fifteen() {
        for kind in KINDS {
            let file = film(kind, &fifteen_a_second(30));
            let slow = slowed(&file, kind).unwrap_or_else(|| panic!("{kind:?} is not slowed"));

            assert_the_same(kind, &file, &slow, &format!("{kind:?}"));
            // Two of every three, and the time of the third goes to the one before it.
            let expected: Vec<u32> = (0..10)
                .flat_map(|turn| [turn * 200, turn * 200 + 140])
                .collect();
            assert_eq!(beginnings(kind, &slow), expected, "{kind:?}");
            assert!(slow.len() < file.len(), "{kind:?}");
        }
    }

    #[test]
    fn what_is_left_shows_the_same_pixels() {
        // Any mix of frames: most of them whole, as a film that can be slowed has.
        let mut state = 7u32;
        let mut any = |below: u32| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 16) % below
        };
        let mut slower = [0; 3];
        for turn in 0..60 {
            for (kind, slower) in KINDS.into_iter().zip(&mut slower) {
                let mut frames: Vec<Frame> = (0..30)
                    .map(|index| {
                        let part = index > 0 && any(4) == 0;
                        let (x, y) = if part {
                            (any(8) * 2, any(8) * 2)
                        } else {
                            (0, 0)
                        };
                        let size = |any: &mut dyn FnMut(u32) -> u32, from| match part {
                            true => 1 + any(SIDE - from),
                            false => SIDE,
                        };
                        let (width, height) = (size(&mut any, x), size(&mut any, y));
                        let holes = index > 0 && width > 1 && any(5) == 0;
                        Frame {
                            at: (x, y, width, height),
                            ms: [30, 50, 70, 70, 70][any(5) as usize],
                            holes,
                            // A GIF always lets what is under be seen.
                            over: kind == ImageKind::Gif || any(5) == 0,
                            after: match any(12) {
                                0 => After::Clears,
                                1 if kind != ImageKind::Webp && index > 0 => After::Restores,
                                _ => After::Stays,
                            },
                        }
                    })
                    .collect();
                // `image` brings back what was there before the frame that clears its box,
                // and not after, so the two are not together.
                for index in 1..frames.len() {
                    if frames[index - 1].after == After::Clears
                        && frames[index].after == After::Restores
                    {
                        frames[index].after = After::Stays;
                    }
                }
                let file = film(kind, &frames);
                if let Some(slow) = slowed(&file, kind) {
                    *slower += 1;
                    assert_the_same(kind, &file, &slow, &format!("{kind:?} {turn}: {frames:?}"));
                }
            }
        }
        assert!(
            slower.iter().all(|&count| count >= 10),
            "slowed: {slower:?}"
        );
    }

    #[test]
    fn a_frame_others_need_stays() {
        // Each one paints a part of its own: every one after it needs it.
        let parts: Vec<Frame> = (0..30)
            .map(|index| match index {
                0 => WHOLE,
                _ => Frame {
                    at: (index % 6 * 4, index / 6 * 4, 4, 4),
                    ..WHOLE
                },
            })
            .map(|frame| Frame { ms: 70, ..frame })
            .collect();
        for kind in KINDS {
            assert_eq!(slowed(&film(kind, &parts), kind), None, "{kind:?}");
        }
    }

    #[test]
    fn one_that_stays_puts_off_the_next_turn() {
        // Each is inside the one before it, so none covers it, up to the frame `last`.
        let nested = |last: u32| -> Vec<Frame> {
            (0..45u32)
                .map(|index| match index {
                    2.. if index <= last => Frame {
                        at: (0, 0, SIDE - index, SIDE - index),
                        ..WHOLE
                    },
                    _ => WHOLE,
                })
                .collect()
        };
        for kind in [ImageKind::Webp, ImageKind::Png] {
            let begin = |last| {
                let slow = slowed(&film(kind, &nested(last)), kind).expect("it can be slowed");
                beginnings(kind, &slow)[..5].to_vec()
            };
            // The one at 67 stays before its turn, at 100: the next turn is at 200, and
            // the one at 134 goes.
            assert_eq!(begin(2), [0, 67, 201, 335, 402], "{kind:?}");
            // Those at 67, 134, 201 and 268 stay. The turn after them would be at 500, and is
            // 200 after the last one: at 468.
            assert_eq!(begin(5), [0, 67, 134, 201, 268], "{kind:?}");
            let slow = slowed(&film(kind, &nested(5)), kind).unwrap();
            assert_eq!(beginnings(kind, &slow)[5], 469, "{kind:?}");
        }
    }

    #[test]
    fn a_covered_corner_can_go() {
        // The same corner again and again, after a whole one.
        let corners = |side: &dyn Fn(u32) -> u32| -> Vec<Frame> {
            (0..30u32)
                .map(|index| match index {
                    0 => Frame { ms: 70, ..WHOLE },
                    _ => Frame {
                        at: (4, 6, side(index), side(index)),
                        ms: 70,
                        ..WHOLE
                    },
                })
                .collect()
        };
        for kind in KINDS {
            let file = film(kind, &corners(&|_| 12));
            let slow = slowed(&file, kind).unwrap_or_else(|| panic!("{kind:?} is not slowed"));
            assert_the_same(kind, &file, &slow, &format!("{kind:?}"));
        }
    }

    #[test]
    fn a_corner_covered_but_for_a_pixel_stays() {
        // From the second on, each leaves a line of the one before it to be seen, on a side.
        let short = |side: usize| -> Vec<Frame> {
            (0..12u32)
                .map(|index| {
                    let at = match (index, side) {
                        (0, _) => WHOLE.at,
                        // A WebP only begins on even pixels.
                        (_, 0) => (index * 2 - 2, 0, SIDE - index * 2 + 2, SIDE),
                        (_, 1) => (0, index * 2 - 2, SIDE, SIDE - index * 2 + 2),
                        (_, 2) => (0, 0, SIDE + 1 - index, SIDE),
                        _ => (0, 0, SIDE, SIDE + 1 - index),
                    };
                    Frame {
                        at,
                        ms: 70,
                        ..WHOLE
                    }
                })
                .collect()
        };
        for kind in KINDS {
            for side in 0..4 {
                let file = film(kind, &short(side));
                assert_eq!(slowed(&file, kind), None, "{kind:?}, side {side}");
            }
        }
    }

    #[test]
    fn a_transparent_frame_covers_nothing() {
        let clear = Frame {
            holes: true,
            over: true,
            ms: 70,
            ..WHOLE
        };
        let mut frames = vec![clear; 30];
        frames[0] = Frame { ms: 70, ..WHOLE };
        for kind in KINDS {
            assert_eq!(slowed(&film(kind, &frames), kind), None, "{kind:?}");
        }
        // Transparent, but in the place of what was there: a WebP and an APNG can say so.
        let instead = Frame {
            over: false,
            ..clear
        };
        for kind in [ImageKind::Webp, ImageKind::Png] {
            let file = film(kind, &[instead; 30]);
            let slow = slowed(&file, kind).unwrap_or_else(|| panic!("{kind:?} is not slowed"));
            assert_the_same(kind, &file, &slow, &format!("{kind:?}"));
        }
    }

    /// A lossy image: only its header, since nothing has to decode it.
    fn lossy() -> Vec<u8> {
        let side = u16::try_from(SIDE).unwrap().to_le_bytes();
        let data = [[0x10, 0, 0, 0x9D, 0x01, 0x2A].as_slice(), &side, &side].concat();
        let length = u32::try_from(data.len()).unwrap().to_le_bytes();
        [b"VP8 ".as_slice(), &length, &data].concat()
    }

    #[test]
    fn a_lossy_webp_without_transparency_covers_what_is_under_it() {
        let over = Frame {
            over: true,
            ..WHOLE
        };
        // Two bytes: no compression, and nothing else.
        let alpha = b"ALPH\x02\0\0\0\0\xFF".to_vec();
        let film = |image: &[u8]| {
            let mut chunks = vec![
                (b"VP8X", vp8x(0x12, SIDE, SIDE)),
                (b"ANIM", vec![0, 0, 0, 0, 0, 0]),
            ];
            chunks.extend((0..30).map(|_| (b"ANMF", anmf(over, image))));
            webp(&chunks)
        };
        let frames = |file: &[u8]| file.windows(4).filter(|name| name == b"ANMF").count();

        let slow = slowed(&film(&lossy()), ImageKind::Webp).expect("nothing is seen through it");
        assert_eq!(frames(&slow), 20);
        let file = film(&[alpha, lossy()].concat());
        assert_eq!(slowed(&file, ImageKind::Webp), None);
    }

    #[test]
    fn a_frame_that_undoes_itself_can_go_and_covers_nothing() {
        // One of every three is undone, on a film that needs all the others.
        let part = |index: u32| Frame {
            at: (index % 6 * 4, index / 6 * 4, 4, 4),
            ms: 70,
            ..WHOLE
        };
        let undone = Frame {
            ms: 60,
            after: After::Restores,
            ..WHOLE
        };
        let frames: Vec<Frame> = (0..30u32)
            .map(|index| match index {
                0 => Frame { ms: 70, ..WHOLE },
                _ if index % 3 == 1 => undone,
                _ => part(index),
            })
            .collect();
        for kind in [ImageKind::Gif, ImageKind::Png] {
            let file = film(kind, &frames);
            let slow = slowed(&file, kind).unwrap_or_else(|| panic!("{kind:?} is not slowed"));
            assert_the_same(kind, &file, &slow, &format!("{kind:?}"));
            assert_eq!(beginnings(kind, &slow).len(), 20, "{kind:?}");

            // Over one that stays: once it is undone, that one is seen again.
            let pairs: Vec<Frame> = (0..30u32)
                .map(|index| match index {
                    0 => Frame { ms: 40, ..WHOLE },
                    _ if index % 2 == 0 => Frame { ms: 40, ..undone },
                    _ => Frame {
                        ms: 40,
                        ..part(index)
                    },
                })
                .collect();
            let file = film(kind, &pairs);
            if let Some(slow) = slowed(&file, kind) {
                assert_the_same(kind, &file, &slow, &format!("{kind:?}, in pairs"));
            }
        }
    }

    #[test]
    fn the_last_one_can_go() {
        // Nothing comes after it but the first, which begins with nothing on screen.
        let mut frames = fifteen_a_second(32);
        frames[31].at = (4, 4, 4, 4);
        for kind in KINDS {
            let file = film(kind, &frames);
            let slow = slowed(&file, kind).unwrap_or_else(|| panic!("{kind:?} is not slowed"));
            assert_the_same(kind, &file, &slow, &format!("{kind:?}"));
            assert_eq!(beginnings(kind, &slow).last(), Some(&2000), "{kind:?}");
        }
    }

    #[test]
    fn a_short_one_goes_on_moving() {
        // Of two of 70 ms the second could go, and the first would be all there is.
        for kind in KINDS {
            let two = [Frame { ms: 70, ..WHOLE }; 2];
            assert_eq!(slowed(&film(kind, &two), kind), None, "{kind:?}");
            let four = [Frame { ms: 50, ..WHOLE }; 4];
            let slow = slowed(&film(kind, &four), kind).expect("it can be slowed");
            assert_eq!(beginnings(kind, &slow), [0, 100], "{kind:?}");
        }
    }

    #[test]
    fn a_slow_one_is_left() {
        for kind in KINDS {
            // 11.1 and 10 a second.
            for ms in [90, 100] {
                let file = film(kind, &[Frame { ms, ..WHOLE }; 30]);
                assert_eq!(slowed(&file, kind), None, "{kind:?}, {ms} ms");
            }
        }
    }

    #[test]
    fn one_that_stays_fast_is_left() {
        // Half of a film of 25 a second can go, and what is left is more than 12.
        let frames: Vec<Frame> = (0..30u32)
            .map(|index| Frame {
                at: match index {
                    0 => WHOLE.at,
                    _ if index % 4 < 2 => (0, 0, 12, 12),
                    _ => (12, 12, 12, 12),
                },
                ms: 40,
                ..WHOLE
            })
            .collect();
        for kind in KINDS {
            assert_eq!(slowed(&film(kind, &frames), kind), None, "{kind:?}");
        }
    }

    #[test]
    fn an_apng_keeps_the_fractions_of_its_times() {
        let frames = [WHOLE; 30];
        let delays = |slow: &[u8]| -> Vec<(u16, u16)> {
            png_chunks(slow)
                .iter()
                .filter(|(name, _)| name == b"fcTL")
                .map(|(_, data)| {
                    let number = |at: usize| u16::from_be_bytes([data[at], data[at + 1]]);
                    (number(20), number(22))
                })
                .collect()
        };
        let slow = slowed(&apng_film(&frames, &[(1, 15); 30]), ImageKind::Png).unwrap();
        // Two thirds of a tenth of a second have no whole milliseconds.
        let kept = delays(&slow);
        assert_eq!(kept.len(), 20);
        assert!(kept.iter().all(|(_, under)| *under == 15), "{kept:?}");
        assert_eq!(
            kept.iter().map(|(over, _)| u32::from(*over)).sum::<u32>(),
            30
        );

        // Three thirtieths are a tenth of a second, though each is less than 34 ms.
        let slow = slowed(&apng_film(&frames, &[(1, 30); 30]), ImageKind::Png).unwrap();
        assert_eq!(delays(&slow), [(3, 30); 10]);

        // With several, the sum is in another one, and is the same time.
        let mixed: Vec<(u32, u32)> = (0..30)
            .map(|i| [(7, 100), (70, 1000), (3, 50)][i % 3])
            .collect();
        let file = apng_film(&frames, &mixed);
        let slow = slowed(&file, ImageKind::Png).unwrap();
        assert_the_same(ImageKind::Png, &file, &slow, "mixed fractions");
    }

    #[test]
    fn the_rest_of_the_file_is_kept() {
        let frames = fifteen_a_second(30);
        let slow = slowed(&film(ImageKind::Gif, &frames), ImageKind::Gif).unwrap();
        let has = |file: &[u8], part: &[u8]| file.windows(part.len()).any(|at| at == part);
        assert!(has(&slow, NETSCAPE), "it plays for ever");
        assert_eq!(slow.last(), Some(&0x3B));

        let slow = slowed(&film(ImageKind::Webp, &frames), ImageKind::Webp).unwrap();
        assert!(has(&slow, b"ANIM\x06\0\0\0\0\0\0\0\0\0"));
        assert!(has(&slow, b"XMP \x04\0\0\0<x/>"));

        let slow = slowed(&film(ImageKind::Png, &frames), ImageKind::Png).unwrap();
        let chunks = png_chunks(&slow);
        let data = |sought: &[u8; 4]| {
            let found = chunks.iter().find(|(name, _)| name == sought);
            found.unwrap_or_else(|| panic!("no {sought:?}")).1.clone()
        };
        // The frames there are now, for ever.
        assert_eq!(data(b"acTL"), [0, 0, 0, 20, 0, 0, 0, 0]);
        assert_eq!(data(b"tEXt"), b"Title\0film");
        // Every chunk of a frame has the number that follows.
        let numbers: Vec<u32> = chunks
            .iter()
            .filter(|(name, _)| name == b"fcTL" || name == b"fdAT")
            .map(|(_, data)| u32::from_be_bytes(data[..4].try_into().unwrap()))
            .collect();
        assert_eq!(numbers, (0..39).collect::<Vec<u32>>());
        // And its own check.
        let again: Vec<Vec<u8>> = chunks
            .iter()
            .map(|(name, data)| chunk(name, data))
            .collect();
        assert!(slow == png_from(&again), "a chunk has the check of another");
    }

    /// Where each block of `file` begins, and where the last one ends.
    fn blocks(kind: ImageKind, file: &[u8]) -> Vec<usize> {
        let mut at = match kind {
            ImageKind::Webp => 12,
            ImageKind::Gif => 13,
            _ => 8,
        };
        let mut found = vec![at];
        while at < file.len() {
            at += match kind {
                ImageKind::Webp => {
                    let length = u32::from_le_bytes(file[at + 4..at + 8].try_into().unwrap());
                    8 + (length + length % 2) as usize
                }
                ImageKind::Png => {
                    12 + u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize
                }
                _ if file[at] == 0x3B => 1,
                _ => {
                    let mut end = match file[at] {
                        0x21 => at + 2,
                        // The place, the colours of the image and the size of its codes.
                        _ => at + 11 + (3 << ((file[at + 9] & 7) + 1)),
                    };
                    while file[end] != 0 {
                        end += usize::from(file[end]) + 1;
                    }
                    end + 1 - at
                }
            };
            found.push(at);
        }
        found
    }

    #[test]
    fn broken_bytes_give_none() {
        for kind in KINDS {
            let file = film(kind, &fifteen_a_second(30));
            let blocks = blocks(kind, &file);
            assert_eq!(blocks.last(), Some(&file.len()), "{kind:?}");
            assert!(blocks.len() > 30, "{kind:?}");
            assert!(slowed(&file, kind).is_some(), "{kind:?} is whole");

            // Between two blocks, and a little into each.
            for &at in &blocks[..blocks.len() - 1] {
                for cut in [at, at + 1, at + 5, at + 9] {
                    let cut = cut.min(file.len() - 1);
                    assert_eq!(slowed(&file[..cut], kind), None, "{kind:?}, {cut} bytes");
                }
            }
            for bytes in [&[][..], &file[..4], b"not an image, at all"] {
                assert_eq!(slowed(bytes, kind), None, "{kind:?}, {bytes:?}");
            }
        }
        // The length of a frame that goes past the end, or past what there can be.
        let file = film(ImageKind::Webp, &fifteen_a_second(30));
        let frame = blocks(ImageKind::Webp, &file)[4];
        for length in [15, u32::MAX, u32::MAX - 8] {
            let mut wrong = file.clone();
            wrong[frame + 4..frame + 8].copy_from_slice(&length.to_le_bytes());
            assert_eq!(
                slowed(&wrong, ImageKind::Webp),
                None,
                "a length of {length}"
            );
        }
    }

    /// Numbers that look like chance and are the same every time.
    struct Chance(u64);

    impl Chance {
        fn below(&mut self, end: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % end
        }
    }

    /// `file` with the CRC of each of its chunks as it has to be, as whoever
    /// changes one on purpose would leave it.
    fn checked_again(file: &[u8]) -> Vec<u8> {
        let mut file = file.to_vec();
        let mut at = 8;
        while let Some(head) = file.get(at..at + 8) {
            let length = u32::from_be_bytes(head[..4].try_into().unwrap()) as usize;
            let end = at + 8 + length;
            if file.len() < end + 4 {
                break;
            }
            check_again(&mut file[..end + 4], at);
            at = end + 4;
        }
        file
    }

    /// A template is of anybody: whatever its files hold, there is no panic, and
    /// nothing longer than the file comes out of it.
    #[test]
    fn no_broken_file_panics_or_grows() {
        let mut chance = Chance(20_261_230);
        for kind in KINDS {
            // One that can be slowed, and one with every sort of frame.
            let mut mixed = fifteen_a_second(9);
            mixed[2].at = (4, 4, 8, 8);
            mixed[4].after = After::Clears;
            if kind != ImageKind::Webp {
                mixed[5].after = After::Restores;
            }
            (mixed[7].holes, mixed[7].over) = (true, true);
            let mut slowed_ones = 0;
            for file in [film(kind, &fifteen_a_second(9)), film(kind, &mixed)] {
                for cut in 0..file.len() {
                    assert_eq!(slowed(&file[..cut], kind), None, "{kind:?}, {cut} bytes");
                }
                for turn in 0..20_000 {
                    let mut wrong = file.clone();
                    for _ in 0..=chance.below(3) {
                        let at = chance.below(wrong.len());
                        let byte = [0, 1, 0x7F, 0x80, 0xFF, chance.below(256) as u8];
                        let length = (1 + chance.below(4)).min(wrong.len() - at);
                        wrong[at..at + length].fill(byte[chance.below(6)]);
                    }
                    if turn % 4 == 0 {
                        // A piece of it twice, or missing.
                        let (one, other) = (chance.below(wrong.len()), chance.below(wrong.len()));
                        wrong = [&wrong[..one], &wrong[other..]].concat();
                    }
                    if kind == ImageKind::Png {
                        wrong = checked_again(&wrong);
                    }
                    if kind == ImageKind::Webp && wrong.len() >= 12 {
                        let length = u32::try_from(wrong.len() - 8).unwrap();
                        wrong[4..8].copy_from_slice(&length.to_le_bytes());
                    }
                    if let Some(slow) = slowed(&wrong, kind) {
                        slowed_ones += 1;
                        assert!(slow.len() < wrong.len(), "{kind:?}, {turn}");
                        // Nor is anything left to take out of what comes out.
                        assert_eq!(slowed(&slow, kind), None, "{kind:?}, {turn}");
                        let facts = describe(&slow).expect("it is still an image");
                        assert_eq!((facts.kind, facts.animated), (kind, true), "{turn}");
                    }
                }
            }
            // Many are only changed in their pixels: it is not that all are refused.
            assert!(slowed_ones > 1_000, "{kind:?}: {slowed_ones}");
        }
    }

    /// The webview gives a tenth of a second to a frame that asks for less than
    /// eleven milliseconds: so it is counted, and so it is written.
    #[test]
    fn a_frame_without_a_time_takes_a_tenth_of_a_second() {
        for kind in KINDS {
            let none = Frame { ms: 0, ..WHOLE };
            assert_eq!(slowed(&film(kind, &[none; 30]), kind), None, "{kind:?}");

            // The third, which asks for nothing, goes into the one before it.
            let mut frames = [Frame { ms: 50, ..WHOLE }; 30];
            frames[0].ms = 10;
            frames[2].ms = 0;
            let slow = slowed(&film(kind, &frames), kind).expect("it can be slowed");
            let begin = beginnings(kind, &slow);
            assert_eq!(begin[1], 10, "{kind:?}: the first one is left as it says");
            // Its own 50, and the tenth of a second of the one that asks for nothing.
            assert_eq!(begin[2] - begin[1], 150, "{kind:?}: {begin:?}");
        }
    }

    /// To slow it would give a right check to a chunk that has a wrong one, and
    /// the webview would paint what it did not.
    #[test]
    fn an_apng_with_a_wrong_check_or_number_is_left() {
        let file = film(ImageKind::Png, &fifteen_a_second(30));
        let last = blocks(ImageKind::Png, &file).into_iter().rev().nth(2);
        let last = last.expect("the last `fdAT`");
        assert_eq!(&file[last + 4..last + 8], b"fdAT");
        // In its pixels, after its number.
        let mut wrong = file.clone();
        wrong[last + 14] ^= 1;
        assert_eq!(slowed(&wrong, ImageKind::Png), None);
        assert!(slowed(&checked_again(&wrong), ImageKind::Png).is_some());
        // In its number, though the check is right.
        let mut wrong = file.clone();
        wrong[last + 11] ^= 1;
        assert_eq!(slowed(&checked_again(&wrong), ImageKind::Png), None);
    }

    /// A frame that says it is of a size and brings another is not understood.
    #[test]
    fn a_webp_frame_of_another_size_is_left() {
        let film = |image: &[u8]| {
            let mut chunks = vec![
                (b"VP8X", vp8x(0x12, SIDE, SIDE)),
                (b"ANIM", vec![0, 0, 0, 0, 0, 0]),
            ];
            chunks.extend((0..30).map(|_| (b"ANMF", anmf(WHOLE, image))));
            slowed(&webp(&chunks), ImageKind::Webp)
        };
        assert!(film(&lossy()).is_some());
        let mut smaller = lossy();
        smaller[14] -= 1;
        assert_eq!(film(&smaller), None);
    }

    /// A frame that goes out of the picture is not understood either.
    #[test]
    fn a_frame_out_of_the_picture_is_left() {
        for kind in KINDS {
            let mut frames = fifteen_a_second(30);
            frames[7].at = (2, 0, SIDE, SIDE);
            assert_eq!(slowed(&film(kind, &frames), kind), None, "{kind:?}");
        }
    }

    #[test]
    fn an_svg_is_left() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"><animate attributeName="x" from="0" to="4" dur="1s"/></rect></svg>"#;
        assert_eq!(slowed(svg, ImageKind::Svg), None);
        let jpeg = test_images::jpeg(0xC0, 8, 4, 4);
        assert_eq!(slowed(&jpeg, ImageKind::Jpeg), None);
    }

    #[test]
    fn a_still_one_is_left() {
        for (kind, format) in [
            (ImageKind::Webp, ImageFormat::WebP),
            (ImageKind::Gif, ImageFormat::Gif),
            (ImageKind::Png, ImageFormat::Png),
        ] {
            let still = encoded(&picture(1, WHOLE), format);
            assert_eq!(slowed(&still, kind), None, "{kind:?}");
            // Nor one of a single frame that says it is an animation.
            let alone = film(kind, &[Frame { ms: 10, ..WHOLE }]);
            assert_eq!(slowed(&alone, kind), None, "{kind:?}, alone");
        }
    }
}
