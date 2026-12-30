//! The moving pictures of the templates, animated WebPs that loop without a
//! jump and weigh little: `bokeh.webp`, the background of the reference
//! template `theme-cristal-motion`, which is also never brighter than the still
//! picture it comes from, so the text over it reads the same; and the five of
//! the built-in `desktop/`, Night Shift. What a file declares (size, frames,
//! durations, repeats) is read from its RIFF chunks; its pixels are decoded
//! once for every test.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use image::codecs::webp::WebPDecoder;
use image::AnimationDecoder;

/// The brightest a pixel may be, as WCAG relative luminance: the brightest of
/// the still example, plus a difference nobody can see.
const MAX_LUMINANCE: f64 = 0.27;
/// How much bigger than an ordinary step the one from the last frame back to
/// the first may be.
const MAX_LOOP_STEP: f64 = 1.5;
/// The most a red, green or blue value of the same drawing changes when it is
/// encoded again, which is what most of a picture does when its first frame, a
/// whole one, comes after the last. Over it, something has moved.
const ENCODED_AGAIN: u8 = 24;
/// The side of the squares a picture is looked at by, in pixels: something
/// small that jumps is lost in the mean of a whole background.
const TILE: usize = 48;
/// How much bigger than the biggest step of a square the one from the last
/// frame back to the first may be there.
const MAX_TILE_LOOP_STEP: f64 = 2.0;
/// The change of a square, as the mean of a channel, that is not looked at.
const TILE_NOISE: f64 = 1.0;

fn bokeh() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../plinth-tauri/tests/reference/theme-cristal-motion/bokeh.webp");
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("the moving background {} is missing: {e}", path.display()))
}

/// What an animated WebP declares about itself.
#[derive(Debug, PartialEq)]
struct Declared {
    width: u32,
    height: u32,
    /// 0 repeats forever.
    repeats: u16,
    /// How long each frame shows, in milliseconds.
    durations: Vec<u32>,
}

fn u24(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

/// The RIFF chunks in `rest`, in order: the name of each and its data.
fn chunks(mut rest: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut chunks = Vec::new();
    while rest.len() >= 8 {
        let length = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
        let name = &rest[..4];
        let data = rest
            .get(8..8 + length)
            .unwrap_or_else(|| panic!("the chunk {} is cut short", name.escape_ascii()));
        chunks.push((name, data));
        // A chunk of odd length is followed by one byte of padding.
        rest = rest.get(8 + length + length % 2..).unwrap_or_default();
    }
    chunks
}

/// The chunks of a WebP file.
fn webp_chunks(file: &[u8]) -> Vec<(&[u8], &[u8])> {
    assert!(
        file.len() > 12 && &file[..4] == b"RIFF" && &file[8..12] == b"WEBP",
        "not a WebP file"
    );
    chunks(&file[12..])
}

/// Walks the RIFF chunks of an animated WebP: `VP8X` holds the size, `ANIM`
/// the repeats, and each `ANMF` is a frame with its duration.
fn declared(file: &[u8]) -> Declared {
    let mut size = None;
    let mut repeats = None;
    let mut durations = Vec::new();
    for (name, data) in webp_chunks(file) {
        match name {
            b"VP8X" => {
                assert!(
                    data[0] & 0x02 != 0,
                    "the header does not say it is animated"
                );
                size = Some((u24(&data[4..]) + 1, u24(&data[7..]) + 1));
            }
            b"ANIM" => repeats = Some(u16::from_le_bytes([data[4], data[5]])),
            b"ANMF" => durations.push(u24(&data[12..])),
            _ => {}
        }
    }
    let (width, height) = size.expect("no VP8X chunk, so it is not animated");
    Declared {
        width,
        height,
        repeats: repeats.expect("no ANIM chunk, so it is not animated"),
        durations,
    }
}

/// The part of the picture a frame paints, and whether it leaves nothing of
/// what was there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Painted {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
    /// None of its pixels is transparent.
    opaque: bool,
}

impl Painted {
    /// Whether nothing that `other` painted is seen after this one.
    fn repaints(&self, other: &Painted) -> bool {
        self.opaque
            && self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }
}

/// What each frame of an animated WebP paints, read from its `ANMF`: its place
/// is there halved and its size less one, and its image comes after them.
fn painted(file: &[u8]) -> Vec<Painted> {
    webp_chunks(file)
        .into_iter()
        .filter(|(name, _)| *name == b"ANMF")
        .map(|(_, data)| {
            let (left, top) = (u24(data) * 2, u24(&data[3..]) * 2);
            let opaque = chunks(&data[16..]).iter().all(|(name, data)| match *name {
                b"ALPH" => false,
                // After the signature and the size, whether it has transparency.
                b"VP8L" => data[4] & 0x10 == 0,
                _ => true,
            });
            Painted {
                left,
                top,
                right: left + u24(&data[6..]) + 1,
                bottom: top + u24(&data[9..]) + 1,
                opaque,
            }
        })
        .collect()
}

/// The frames, counted from 0, that come third of every three and are still
/// seen, in whole or in part, once the next one is painted. After the last one
/// comes the first.
fn thirds_still_seen(frames: &[Painted]) -> Vec<usize> {
    (2..frames.len())
        .step_by(3)
        .filter(|&third| !frames[(third + 1) % frames.len()].repaints(&frames[third]))
        .collect()
}

/// What the pixels of an animation measure.
#[derive(Debug)]
struct Measured {
    /// The WCAG relative luminance of the brightest pixel of each frame.
    brightest: Vec<f64>,
    steps: Steps,
}

/// How a picture changes from a frame to the next.
#[derive(Debug)]
struct Steps {
    /// The mean difference of a channel between each frame and the next.
    ordinary: Vec<f64>,
    /// The same from the last frame back to the first.
    back: f64,
    /// The squares of `TILE` pixels, by their column and row, that jump from
    /// the last frame to the first: by how much they change then, and the most
    /// they do from a frame to the next.
    jumps: Vec<((usize, usize), f64, f64)>,
}

impl Steps {
    fn mean(&self) -> f64 {
        self.ordinary.iter().sum::<f64>() / self.ordinary.len() as f64
    }
}

/// What two RGBA frames differ by: the sum of the differences of their red,
/// green and blue values that are over `ignored`, in each square of `TILE`
/// pixels, row by row.
fn differences(one: &[u8], other: &[u8], width: usize, ignored: u8) -> Vec<u64> {
    let across = width.div_ceil(TILE);
    let mut tiles = vec![0; across * (one.len() / 4 / width).div_ceil(TILE)];
    let rows = one.chunks(width * 4).zip(other.chunks(width * 4));
    for (y, (one, other)) in rows.enumerate() {
        let runs = one.chunks(TILE * 4).zip(other.chunks(TILE * 4));
        for (x, (one, other)) in runs.enumerate() {
            // Most of a picture does not change from a frame to the next.
            if one == other {
                continue;
            }
            let pixels = one.as_chunks::<4>().0.iter().zip(other.as_chunks::<4>().0);
            for (a, b) in pixels {
                for channel in 0..3 {
                    let difference = a[channel].abs_diff(b[channel]);
                    if difference > ignored {
                        tiles[y / TILE * across + x] += u64::from(difference);
                    }
                }
            }
        }
    }
    tiles
}

/// Decodes `file` and gives how it changes, leaving out the differences up to
/// `ignored`. Each frame is also given to `look`.
fn steps(file: &[u8], ignored: u8, mut look: impl FnMut(&[u8])) -> Steps {
    let width = declared(file).width as usize;
    let mut ordinary = Vec::new();
    let mut most: Vec<u64> = Vec::new();
    let mut first: Option<Vec<u8>> = None;
    let mut last: Option<Vec<u8>> = None;
    // One frame at a time: all of them together would take over 100 MB.
    let frames = WebPDecoder::new(Cursor::new(file)).unwrap().into_frames();
    let mean =
        |tiles: &[u64], bytes: usize| tiles.iter().sum::<u64>() as f64 / (bytes / 4 * 3) as f64;
    for frame in frames {
        let pixels = frame.unwrap().into_buffer().into_raw();
        look(&pixels);
        if let Some(last) = &last {
            let tiles = differences(last, &pixels, width, ignored);
            ordinary.push(mean(&tiles, pixels.len()));
            most.resize(tiles.len(), 0);
            for (most, now) in most.iter_mut().zip(tiles) {
                *most = (*most).max(now);
            }
        }
        first.get_or_insert_with(|| pixels.clone());
        last = Some(pixels);
    }
    assert!(!ordinary.is_empty(), "fewer than two frames");
    let (last, first) = (last.unwrap(), first.unwrap());
    let back = differences(&last, &first, width, ignored);
    let across = width.div_ceil(TILE);
    let in_a_tile = |sum: u64| sum as f64 / (TILE * TILE * 3) as f64;
    let jumps = back
        .iter()
        .zip(most)
        .enumerate()
        .map(|(tile, (back, most))| {
            let place = (tile % across, tile / across);
            (place, in_a_tile(*back), in_a_tile(most))
        })
        .filter(|(_, back, most)| *back > (MAX_TILE_LOOP_STEP * most).max(TILE_NOISE))
        .collect();
    Steps {
        ordinary,
        back: mean(&back, last.len()),
        jumps,
    }
}

fn measure(file: &[u8]) -> Measured {
    // The light of each of the 256 values of a channel, worked out once.
    let linear: Vec<f64> = (0..=255u8)
        .map(|value| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        })
        .collect();
    let mut brightest = Vec::new();
    let steps = steps(file, 0, |pixels| {
        let mut top = 0.0;
        for pixel in pixels.as_chunks::<4>().0 {
            let light = 0.2126 * linear[usize::from(pixel[0])]
                + 0.7152 * linear[usize::from(pixel[1])]
                + 0.0722 * linear[usize::from(pixel[2])];
            if light > top {
                top = light;
            }
        }
        brightest.push(top);
    });
    Measured { brightest, steps }
}

/// The measures of the versioned file, decoded once for every test.
fn measured() -> &'static Measured {
    static MEASURED: OnceLock<Measured> = OnceLock::new();
    MEASURED.get_or_init(|| measure(&bokeh()))
}

#[test]
fn it_is_a_light_loop() {
    let file = bokeh();
    assert_eq!(
        declared(&file),
        Declared {
            width: 1024,
            height: 256,
            repeats: 0,
            durations: vec![67; 120],
        }
    );
    assert!(
        file.len() < 1_000_000,
        "{} bytes, not under 1,000,000",
        file.len()
    );
}

#[test]
fn it_never_outshines_the_still_example() {
    let measured = measured();
    assert_eq!(measured.brightest.len(), 120, "not every frame was read");
    let too_bright: Vec<(usize, f64)> = measured
        .brightest
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, light)| *light > MAX_LUMINANCE)
        .collect();
    assert!(
        too_bright.is_empty(),
        "frames with a pixel over a luminance of {MAX_LUMINANCE}: {too_bright:?}"
    );
}

#[test]
fn it_loops_without_a_jump() {
    let steps = &measured().steps;
    let mean = steps.mean();
    assert!(mean > 0.0, "every frame is the same: it does not move");
    assert!(
        steps.back <= MAX_LOOP_STEP * mean,
        "from the last frame to the first the picture changes by {:.3}, over {MAX_LOOP_STEP} \
         times the {mean:.3} of an ordinary step",
        steps.back
    );
}

/// The built-in `desktop/`, Night Shift.
fn night_shift() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../plinth-tauri/bundled-templates/desktop")
}

/// A picture of Night Shift that moves, as it has to be.
struct Moving {
    name: &'static str,
    size: (u32, u32),
    /// How many frames it has, and how long each one shows, in milliseconds.
    frames: (usize, u32),
    /// Its bytes, fewer than these.
    under: usize,
}

/// What a button takes: 1 MiB.
const BUTTON_LIMIT: usize = 1024 * 1024;

/// The cabin and the globe go once round in twelve seconds, and the tape in
/// four. The sight of Games and the cursor of Windows change once a second.
const NIGHT_SHIFT: [Moving; 5] = [
    Moving {
        name: "cabin",
        size: (1920, 480),
        frames: (180, 67),
        under: 2_000_000,
    },
    Moving {
        name: "scope",
        size: (432, 456),
        frames: (180, 67),
        under: BUTTON_LIMIT,
    },
    Moving {
        name: "media",
        size: (420, 444),
        frames: (60, 67),
        under: BUTTON_LIMIT,
    },
    Moving {
        name: "games",
        size: (420, 444),
        frames: (2, 1005),
        under: BUTTON_LIMIT,
    },
    Moving {
        name: "windows",
        size: (420, 444),
        frames: (2, 1005),
        under: BUTTON_LIMIT,
    },
];

/// The file of the picture `name` of Night Shift, which has to be animated.
fn night_shift_picture(name: &str) -> Result<Vec<u8>, String> {
    let path = night_shift().join(format!("images/{name}.webp"));
    let file =
        std::fs::read(&path).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    if webp_chunks(&file)
        .iter()
        .any(|(chunk, _)| *chunk == b"ANIM")
    {
        Ok(file)
    } else {
        Err(format!("{name} is a still picture"))
    }
}

#[test]
fn the_night_shift_is_a_light_loop() {
    let mut wrong = Vec::new();
    for moving in &NIGHT_SHIFT {
        let name = moving.name;
        let file = match night_shift_picture(name) {
            Ok(file) => file,
            Err(why) => {
                wrong.push(why);
                continue;
            }
        };
        let (frames, duration) = moving.frames;
        let expected = Declared {
            width: moving.size.0,
            height: moving.size.1,
            repeats: 0,
            durations: vec![duration; frames],
        };
        let declared = declared(&file);
        if declared != expected {
            wrong.push(format!("{name} is {declared:?}, not {expected:?}"));
        }
        if file.len() >= moving.under {
            wrong.push(format!(
                "{name} weighs {} bytes, not under {}",
                file.len(),
                moving.under
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The only test that decodes them: the others read what the files declare.
/// Of the two that have two frames it only says that they move, since the step
/// back to the first is the one there is.
#[test]
fn the_night_shift_loops_without_a_jump() {
    let look = |name: &str| -> Result<(), String> {
        let steps = steps(&night_shift_picture(name)?, ENCODED_AGAIN, |_| ());
        let mean = steps.mean();
        if mean == 0.0 {
            return Err(format!(
                "every frame of {name} is the same: it does not move"
            ));
        }
        if steps.back > MAX_LOOP_STEP * mean {
            return Err(format!(
                "from its last frame to the first {name} changes by {:.3}, over {MAX_LOOP_STEP} \
                 times the {mean:.3} of an ordinary step",
                steps.back
            ));
        }
        if !steps.jumps.is_empty() {
            return Err(format!(
                "from its last frame to the first {name} jumps in these squares of {TILE} pixels \
                 (column and row, its change, the most of any other step): {:.2?}",
                steps.jumps
            ));
        }
        Ok(())
    };
    // Each on a thread of its own: the cabin alone is 180 whole backgrounds.
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let looks = NIGHT_SHIFT.map(|moving| scope.spawn(move || look(moving.name)));
        looks
            .into_iter()
            .filter_map(|look| look.join().unwrap().err())
            .collect()
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// In the pictures of fifteen frames a second, the frame after every third one
/// paints again, opaque, all that one painted: without it the rest look the
/// same, so ten a second can be shown.
#[test]
fn the_night_shift_repaints_every_third_frame() {
    let mut wrong = Vec::new();
    for moving in NIGHT_SHIFT.iter().filter(|moving| moving.frames.1 == 67) {
        match night_shift_picture(moving.name) {
            Ok(file) => {
                let seen = thirds_still_seen(&painted(&file));
                if !seen.is_empty() {
                    wrong.push(format!(
                        "{}: the next frame does not repaint {seen:?}",
                        moving.name
                    ));
                }
            }
            Err(why) => wrong.push(why),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The bytes of every file below `folder`.
fn weight(folder: &Path) -> u64 {
    std::fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("{} cannot be read: {e}", folder.display()))
        .map(|entry| {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                weight(&entry.path())
            } else {
                entry.metadata().unwrap().len()
            }
        })
        .sum()
}

/// The installer carries the folder, whose pictures it can hardly compress.
#[test]
fn the_desktop_folder_is_light() {
    let weight = weight(&night_shift());
    assert!(weight < 3_000_000, "{weight} bytes, not under 3,000,000");
}

/// An animated WebP of 8×8 frames, each of one grey, to check the reading
/// above against known values.
fn animation(greys: &[u8], duration: u32, repeats: u16) -> Vec<u8> {
    fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut chunk = name.to_vec();
        chunk.extend((data.len() as u32).to_le_bytes());
        chunk.extend(data);
        if data.len() % 2 == 1 {
            chunk.push(0);
        }
        chunk
    }
    let mut body = b"WEBP".to_vec();
    // The animation flag, three reserved bytes, and the size minus one.
    body.extend(chunk(b"VP8X", &[2, 0, 0, 0, 7, 0, 0, 7, 0, 0]));
    let [low, high] = repeats.to_le_bytes();
    body.extend(chunk(b"ANIM", &[0, 0, 0, 0, low, high]));
    for grey in greys {
        let mut still = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 8, image::Rgb([*grey; 3]))
            .write_to(&mut still, image::ImageFormat::WebP)
            .unwrap();
        let mut frame = vec![0, 0, 0, 0, 0, 0, 7, 0, 0, 7, 0, 0];
        frame.extend(&duration.to_le_bytes()[..3]);
        // Drawn over the canvas without blending.
        frame.push(2);
        // The image chunk of the still file, without its RIFF header.
        frame.extend(&still.into_inner()[12..]);
        body.extend(chunk(b"ANMF", &frame));
    }
    chunk(b"RIFF", &body)
}

#[test]
fn the_measures_read_a_known_animation() {
    let file = animation(&[10, 20, 30, 20], 67, 3);
    assert_eq!(
        declared(&file),
        Declared {
            width: 8,
            height: 8,
            repeats: 3,
            durations: vec![67; 4],
        }
    );
    let smooth = measure(&file).steps;
    assert_eq!(smooth.ordinary, [10.0, 10.0, 10.0]);
    assert_eq!(smooth.back, 10.0);

    let jump = measure(&animation(&[10, 20, 30, 40], 67, 0)).steps;
    assert_eq!(jump.back, 30.0);
    assert!(jump.back > MAX_LOOP_STEP * jump.mean());

    assert_eq!(measure(&animation(&[10, 10], 67, 0)).steps.mean(), 0.0);

    // The luminance of these greys is 0.2664 and 0.2747.
    let light = measure(&animation(&[141, 143], 67, 0)).brightest;
    assert!(light[0] < MAX_LUMINANCE, "{light:?}");
    assert!(light[1] > MAX_LUMINANCE, "{light:?}");
}

#[test]
fn a_small_jump_is_seen_in_its_square() {
    let width = TILE * 3;
    let still = vec![100u8; width * TILE * 2 * 4];
    let mut moved = still.clone();
    // The first pixel of the last square of the second row, and one of the
    // first square that only looks encoded again.
    let at = (width * TILE + TILE * 2) * 4;
    moved[at..at + 3].fill(255);
    moved[..3].fill(100 + ENCODED_AGAIN);
    let seen = |ignored| differences(&still, &moved, width, ignored);
    assert_eq!(seen(ENCODED_AGAIN), [0, 0, 0, 0, 0, 155 * 3]);
    assert_eq!(seen(ENCODED_AGAIN - 1), [72, 0, 0, 0, 0, 155 * 3]);

    let jumps = |greys: &[u8]| steps(&animation(greys, 67, 0), 0, |_| ()).jumps;
    assert_eq!(jumps(&[10, 90, 170, 90]), []);
    // Of the square only 8 × 8 pixels are there.
    let of_it = |change: f64| change * 64.0 / (TILE * TILE) as f64;
    assert_eq!(
        jumps(&[10, 90, 170, 250]),
        [((0, 0), of_it(240.0), of_it(80.0))]
    );
}

#[test]
fn a_third_frame_that_is_not_repainted_is_found() {
    let whole = painted(&animation(&[10, 20, 30, 20], 67, 0));
    let all = Painted {
        left: 0,
        top: 0,
        right: 8,
        bottom: 8,
        opaque: true,
    };
    assert_eq!(whole, [all; 4]);
    assert_eq!(thirds_still_seen(&whole), [0usize; 0]);

    let with = |at: usize, frame: Painted| {
        let mut frames = [all; 6];
        frames[at] = frame;
        thirds_still_seen(&frames)
    };
    let clear = Painted {
        opaque: false,
        ..all
    };
    let short = Painted { right: 6, ..all };
    // The one after the third has to cover it; the third may be anything.
    assert_eq!(with(3, clear), [2]);
    assert_eq!(with(3, short), [2]);
    assert_eq!(with(2, clear), [0usize; 0]);
    assert_eq!(with(4, short), [0usize; 0]);
    // After the last comes the first.
    assert_eq!(with(0, short), [5]);
}
