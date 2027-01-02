//! The moving pictures of the templates, animated WebPs that loop without a
//! jump and weigh little: `bokeh.webp`, the background of the reference
//! template `theme-cristal-motion`, which is also never brighter than the still
//! picture it comes from, so the text over it reads the same; the five of the
//! built-in `desktop/`, Night Shift; the six of `contraband/`; and the four of
//! the reference template `contraband-dev`. What a file
//! declares (size, frames, durations, repeats) is read from its RIFF chunks; its
//! pixels are decoded once for every test, frame by frame, as each is in the
//! file: what a frame has where it is transparent is lost once it is on the
//! others.

use std::borrow::Cow;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use image::codecs::webp::WebPDecoder;
use image::{DynamicImage, RgbaImage};
use plinth_domain::ImageKind;
use plinth_infra::image_rate::slowed;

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
/// The brightest channel of a pixel that is taken for black.
const BLACK: u8 = 8;
/// The brightest channel of a pixel that black beside it would darken.
const LIT: u8 = 32;
/// What is put behind a picture that can be seen through, to look at how it
/// changes: a colour no drawing has, so that what comes and goes is seen.
const BEHIND: [u8; 3] = [255, 0, 255];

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

/// Whether none of the pixels of a frame is transparent, from the data of its
/// `ANMF`.
fn is_opaque(frame: &[u8]) -> bool {
    chunks(&frame[16..]).iter().all(|(name, data)| match *name {
        b"ALPH" => false,
        // After the signature and the size, whether it has transparency.
        b"VP8L" => data[4] & 0x10 == 0,
        _ => true,
    })
}

/// What each frame of an animated WebP paints, read from its `ANMF`: its place
/// is there halved and its size less one, and its image comes after them.
fn painted(file: &[u8]) -> Vec<Painted> {
    webp_chunks(file)
        .into_iter()
        .filter(|(name, _)| *name == b"ANMF")
        .map(|(_, data)| {
            let (left, top) = (u24(data) * 2, u24(&data[3..]) * 2);
            Painted {
                left,
                top,
                right: left + u24(&data[6..]) + 1,
                bottom: top + u24(&data[9..]) + 1,
                opaque: is_opaque(data),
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

/// A RIFF chunk of `name` with `data`.
fn chunk(name: &[u8], data: &[u8]) -> Vec<u8> {
    let mut chunk = name.to_vec();
    chunk.extend((data.len() as u32).to_le_bytes());
    chunk.extend(data);
    if data.len() % 2 == 1 {
        chunk.push(0);
    }
    chunk
}

/// The picture of a frame alone, with the colours of what is transparent, from
/// the data of its `ANMF`.
fn part_of(frame: &[u8]) -> RgbaImage {
    // The size of a frame is written as that of a file.
    let header = [&[u8::from(!is_opaque(frame)) << 4, 0, 0, 0], &frame[6..12]].concat();
    let body = [b"WEBP", &chunk(b"VP8X", &header)[..], &frame[16..]].concat();
    let decoder = WebPDecoder::new(Cursor::new(chunk(b"RIFF", &body))).unwrap();
    DynamicImage::from_decoder(decoder).unwrap().into_rgba8()
}

/// Decodes `file`, and gives `look` each frame alone and all that is on screen
/// once it is painted.
fn each_frame(file: &[u8], mut look: impl FnMut(&RgbaImage, &[u8])) {
    let Declared { width, height, .. } = declared(file);
    let mut screen = vec![0; (width * height * 4) as usize];
    let frames = webp_chunks(file)
        .into_iter()
        .filter(|(name, _)| *name == b"ANMF");
    for (_, frame) in frames {
        let part = part_of(frame);
        let (left, top) = (u24(frame) as usize * 2, u24(&frame[3..]) as usize * 2);
        let blends = frame[15] & 2 == 0;
        assert!(
            frame[15] & 1 == 0,
            "a frame that clears its box is not read"
        );
        for (y, row) in part.chunks_exact(part.width() as usize * 4).enumerate() {
            let at = ((top + y) * width as usize + left) * 4;
            let under = &mut screen[at..at + row.len()];
            if !blends || row.iter().skip(3).step_by(4).all(|alpha| *alpha == 255) {
                under.copy_from_slice(row);
                continue;
            }
            let pixels = row.as_chunks::<4>().0.iter();
            for (under, pixel) in under.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
                match pixel[3] {
                    0 => {}
                    255 => *under = *pixel,
                    alpha => panic!("a pixel of alpha {alpha} is not read"),
                }
            }
        }
        look(&part, &screen);
    }
}

/// The pixels painted beside a transparent one that is black, though they are
/// not: a lossy WebP mixes it into them, and they are seen darker.
fn darkened(part: &RgbaImage) -> usize {
    let width = part.width() as usize;
    let pixels = part.as_raw().as_chunks::<4>().0;
    let is_dark = |one: &[u8; 4], other: &[u8; 4]| {
        // Most have the same on both sides.
        if (one[3] == 0) == (other[3] == 0) {
            return false;
        }
        let (clear, painted) = if one[3] == 0 {
            (one, other)
        } else {
            (other, one)
        };
        let brightest = |pixel: &[u8; 4]| pixel[0].max(pixel[1]).max(pixel[2]);
        brightest(clear) <= BLACK && brightest(painted) >= LIT
    };
    let beside = pixels
        .chunks_exact(width)
        .flat_map(|row| row.iter().zip(&row[1..]));
    let under = pixels.iter().zip(&pixels[width.min(pixels.len())..]);
    beside
        .chain(under)
        .filter(|(one, other)| is_dark(one, other))
        .count()
}

/// `pixels` over `BEHIND`: the colour of what is transparent is not seen, and
/// its opacity is. As they are if none of them is.
fn over_behind(pixels: &[u8]) -> Cow<'_, [u8]> {
    if pixels.iter().skip(3).step_by(4).all(|alpha| *alpha == 255) {
        return Cow::Borrowed(pixels);
    }
    let mut over = pixels.to_vec();
    for pixel in over.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for (channel, behind) in pixel.iter_mut().zip(BEHIND) {
            let mixed = u32::from(*channel) * alpha + u32::from(behind) * (255 - alpha);
            *channel = ((mixed + 127) / 255) as u8;
        }
        pixel[3] = 255;
    }
    Cow::Owned(over)
}

/// Decodes `file` and gives how it changes, leaving out the differences up to
/// `ignored`. Each frame, alone and on the others, is also given to `look`.
fn steps(file: &[u8], ignored: u8, mut look: impl FnMut(&RgbaImage, &[u8])) -> Steps {
    let width = declared(file).width as usize;
    let mut ordinary = Vec::new();
    let mut most: Vec<u64> = Vec::new();
    let mut first: Option<Vec<u8>> = None;
    let mut last: Option<Vec<u8>> = None;
    let mean =
        |tiles: &[u64], bytes: usize| tiles.iter().sum::<u64>() as f64 / (bytes / 4 * 3) as f64;
    // One frame at a time: all of them together would take over 100 MB.
    each_frame(file, |part, pixels| {
        look(part, pixels);
        let pixels = over_behind(pixels);
        if let Some(last) = &last {
            let tiles = differences(last, &pixels, width, ignored);
            ordinary.push(mean(&tiles, pixels.len()));
            most.resize(tiles.len(), 0);
            for (most, now) in most.iter_mut().zip(tiles) {
                *most = (*most).max(now);
            }
        }
        first.get_or_insert_with(|| pixels.to_vec());
        last = Some(pixels.into_owned());
    });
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
    let steps = steps(file, 0, |_, pixels| {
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

/// The folder of a template, `folder` from the crate that has them.
fn folder_of(folder: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../plinth-tauri")
        .join(folder)
}

/// A template with pictures that move.
struct Animated {
    /// Its folder, from the crate `plinth-tauri`.
    folder: &'static str,
    pictures: &'static [Moving],
    /// What the pixels of each of `pictures` say, in their order, decoded once
    /// for every test.
    looked: OnceLock<Vec<Result<Looked, String>>>,
}

/// A picture that moves, as it has to be.
struct Moving {
    name: &'static str,
    size: (u32, u32),
    /// How many frames it has, and how long each one shows, in milliseconds.
    frames: (usize, u32),
    /// Its bytes, fewer than these.
    under: usize,
    /// What is behind it is seen around what it draws.
    clear: bool,
}

/// What the pixels of a picture say.
struct Looked {
    steps: Steps,
    /// The frames with pixels that a black one darkens, counted from 0, and how
    /// many there are in each.
    darkened: Vec<(usize, usize)>,
    /// How opaque the four corners are in each frame, from 0 to 255.
    corners: Vec<[u8; 4]>,
}

/// What a button takes: 1 MiB.
const BUTTON_LIMIT: usize = 1024 * 1024;
/// What is behind a panel takes: 4 MiB.
const PANEL_LIMIT: usize = 4 * 1024 * 1024;

/// The built-in `desktop/`. The cabin and the globe go once round in twelve
/// seconds, and the tape in four. The sight of Games and the cursor of Windows
/// change once a second.
static NIGHT_SHIFT: Animated = Animated {
    folder: "bundled-templates/desktop",
    pictures: &[
        Moving {
            name: "cabin",
            size: (1920, 480),
            frames: (180, 67),
            under: 2_000_000,
            clear: false,
        },
        Moving {
            name: "scope",
            size: (432, 456),
            frames: (180, 67),
            under: BUTTON_LIMIT,
            clear: false,
        },
        Moving {
            name: "media",
            size: (420, 444),
            frames: (60, 67),
            under: BUTTON_LIMIT,
            clear: false,
        },
        Moving {
            name: "games",
            size: (420, 444),
            frames: (2, 1005),
            under: BUTTON_LIMIT,
            clear: false,
        },
        Moving {
            name: "windows",
            size: (420, 444),
            frames: (2, 1005),
            under: BUTTON_LIMIT,
            clear: false,
        },
    ],
    looked: OnceLock::new(),
};

/// The built-in `contraband/`. The city and the planet go once round in eight
/// seconds, the case in six and the stereo in four. The tall ones are those of
/// the folders. All but the city are pieces with the roof seen around them.
static CONTRABAND: Animated = Animated {
    folder: "bundled-templates/contraband",
    pictures: &[
        Moving {
            name: "city",
            size: (1920, 480),
            frames: (120, 67),
            under: PANEL_LIMIT,
            clear: false,
        },
        Moving {
            name: "planet",
            size: (310, 410),
            frames: (120, 67),
            under: BUTTON_LIMIT,
            clear: true,
        },
        Moving {
            name: "case",
            size: (344, 339),
            frames: (90, 67),
            under: BUTTON_LIMIT,
            clear: true,
        },
        Moving {
            name: "case-tall",
            size: (344, 660),
            frames: (90, 67),
            under: BUTTON_LIMIT,
            clear: true,
        },
        Moving {
            name: "stereo",
            size: (344, 339),
            frames: (60, 67),
            under: BUTTON_LIMIT,
            clear: true,
        },
        Moving {
            name: "stereo-tall",
            size: (344, 660),
            frames: (60, 67),
            under: BUTTON_LIMIT,
            clear: true,
        },
    ],
    looked: OnceLock::new(),
};

/// The reference template `contraband-dev`. The roof and the helmet of the agents
/// go once round in eight seconds and the cartridge of the tabs in four. The
/// cursor of the screen of the panes changes once a second. All but the roof are
/// pieces with it seen around them.
static CONTRABAND_DEV: Animated = Animated {
    folder: "tests/reference/contraband-dev",
    pictures: &[
        Moving {
            name: "roof",
            size: (1920, 480),
            frames: (120, 67),
            under: PANEL_LIMIT,
            clear: false,
        },
        Moving {
            name: "agents",
            size: (353, 231),
            frames: (120, 67),
            under: BUTTON_LIMIT,
            clear: true,
        },
        Moving {
            name: "tabs",
            size: (353, 231),
            frames: (60, 67),
            under: BUTTON_LIMIT,
            clear: true,
        },
        Moving {
            name: "panes",
            size: (353, 231),
            frames: (2, 1005),
            under: BUTTON_LIMIT,
            clear: true,
        },
    ],
    looked: OnceLock::new(),
};

impl Animated {
    /// The file of its picture `name`, which has to be animated.
    fn picture(&self, name: &str) -> Result<Vec<u8>, String> {
        let path = folder_of(self.folder).join(format!("images/{name}.webp"));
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

    /// What `wrong` says of each of its pictures and its file, and those that
    /// have none.
    fn each(&self, wrong: impl Fn(&Moving, &[u8]) -> Vec<String>) -> Vec<String> {
        let pictures = self.pictures.iter();
        pictures
            .flat_map(|moving| match self.picture(moving.name) {
                Ok(file) => wrong(moving, &file),
                Err(why) => vec![why],
            })
            .collect()
    }

    /// Each of its pictures with what its pixels say.
    fn looked(&self) -> impl Iterator<Item = (&Moving, &Result<Looked, String>)> {
        let looked = self.looked.get_or_init(|| {
            // Each on a thread of its own: the cabin alone is 180 whole backgrounds.
            std::thread::scope(|scope| {
                let looks: Vec<_> = self
                    .pictures
                    .iter()
                    .map(|moving| scope.spawn(|| Ok(look_at(&self.picture(moving.name)?))))
                    .collect();
                looks.into_iter().map(|look| look.join().unwrap()).collect()
            })
        });
        self.pictures.iter().zip(looked)
    }
}

fn look_at(file: &[u8]) -> Looked {
    let width = declared(file).width as usize * 4;
    let mut dark = Vec::new();
    let mut corners = Vec::new();
    let steps = steps(file, ENCODED_AGAIN, |part, screen| {
        match darkened(part) {
            0 => {}
            count => dark.push((corners.len(), count)),
        }
        let end = screen.len();
        corners.push([3, width - 1, end - width + 3, end - 1].map(|at| screen[at]));
    });
    Looked {
        steps,
        darkened: dark,
        corners,
    }
}

/// What the files of `template` are that they should not: another size, other
/// times, or too heavy.
fn not_light_loops(template: &Animated) -> Vec<String> {
    template.each(|moving, file| {
        let name = moving.name;
        let mut wrong = Vec::new();
        let (frames, duration) = moving.frames;
        let expected = Declared {
            width: moving.size.0,
            height: moving.size.1,
            repeats: 0,
            durations: vec![duration; frames],
        };
        let declared = declared(file);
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
        wrong
    })
}

#[test]
fn the_night_shift_is_a_light_loop() {
    let wrong = not_light_loops(&NIGHT_SHIFT);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn contraband_is_a_light_loop() {
    let wrong = not_light_loops(&CONTRABAND);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn contraband_dev_is_a_light_loop() {
    let wrong = not_light_loops(&CONTRABAND_DEV);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The pictures of `template` that do not move, or that jump from their last
/// frame to the first. Of those that have two frames it only says that they
/// move, since the step back to the first is the one there is.
fn jumps_in(template: &Animated) -> Vec<String> {
    let look = |name: &str, steps: &Steps| -> Result<(), String> {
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
    template
        .looked()
        .filter_map(|(moving, looked)| match looked {
            Ok(looked) => look(moving.name, &looked.steps).err(),
            Err(why) => Some(why.clone()),
        })
        .collect()
}

#[test]
fn the_night_shift_loops_without_a_jump() {
    let wrong = jumps_in(&NIGHT_SHIFT);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn contraband_loops_without_a_jump() {
    let wrong = jumps_in(&CONTRABAND);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn contraband_dev_loops_without_a_jump() {
    let wrong = jumps_in(&CONTRABAND_DEV);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What keeps a picture of fifteen frames a second from looking the same
/// without every third frame: the one after it has to paint again, opaque, all
/// that one painted. A `clear` one cannot be opaque: each of its frames takes
/// the place of what was there, and the first one all of it, so that nothing is
/// left of the others.
fn thirds_missed(file: &[u8], clear: bool) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut frames = painted(file);
    if clear {
        let replaces = replaces(file);
        let mixed: Vec<usize> = (0..frames.len()).filter(|&at| !replaces[at]).collect();
        if !mixed.is_empty() {
            wrong.push(format!("{mixed:?} are mixed with what was there"));
        }
        let Declared { width, height, .. } = declared(file);
        let whole = Painted {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
            opaque: false,
        };
        if (Painted {
            opaque: false,
            ..frames[0]
        }) != whole
        {
            wrong.push(format!("the first is not whole, but {:?}", frames[0]));
        }
        frames = covering(file);
    }
    let seen = thirds_still_seen(&frames);
    if !seen.is_empty() {
        wrong.push(format!("the next frame does not repaint {seen:?}"));
    }
    wrong
}

/// The pictures of `template` of fifteen frames a second that would look
/// different without every third frame.
fn not_repainted(template: &Animated) -> Vec<String> {
    template.each(|moving, file| {
        if moving.frames.1 != 67 {
            return Vec::new();
        }
        let wrong = thirds_missed(file, moving.clear).into_iter();
        wrong.map(|why| format!("{}: {why}", moving.name)).collect()
    })
}

/// In the pictures of fifteen frames a second, the frame after every third one
/// paints again, opaque, all that one painted: without it the rest look the
/// same, so ten a second can be shown.
#[test]
fn the_night_shift_repaints_every_third_frame() {
    let wrong = not_repainted(&NIGHT_SHIFT);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The city as those of Night Shift; the pieces, which are seen through, with
/// frames that take the place of what was there.
#[test]
fn contraband_repaints_every_third_frame() {
    let wrong = not_repainted(&CONTRABAND);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn contraband_dev_repaints_every_third_frame() {
    let wrong = not_repainted(&CONTRABAND_DEV);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The pictures of `template` with frames that black darkens. Not the clear
/// ones, whose frames all have the same around what they draw.
fn darkened_in(template: &Animated) -> Vec<String> {
    template
        .looked()
        .filter(|(moving, _)| !moving.clear)
        .filter_map(|(moving, looked)| match looked {
            Ok(looked) if looked.darkened.is_empty() => None,
            Ok(looked) => Some(format!(
                "{}: {} frames, the first of them (frame, pixels) {:?}",
                moving.name,
                looked.darkened.len(),
                &looked.darkened[..looked.darkened.len().min(3)]
            )),
            Err(why) => Some(why.clone()),
        })
        .collect()
}

/// A lossy WebP mixes the colour of a transparent pixel into the ones painted
/// beside it. Were it black, two of every three frames would have dark frames
/// around all that moves, and the third would not: a flicker.
#[test]
fn nothing_transparent_darkens_what_the_night_shift_paints() {
    let wrong = darkened_in(&NIGHT_SHIFT);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn nothing_transparent_darkens_the_city_of_contraband() {
    let wrong = darkened_in(&CONTRABAND);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn nothing_transparent_darkens_the_roof_of_contraband_dev() {
    let wrong = darkened_in(&CONTRABAND_DEV);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What is behind `template` is seen at the corners of its clear pictures in
/// every frame, and nothing at those of the one that is behind everything.
fn corners_that_change_in(template: &Animated) -> Vec<String> {
    let mut wrong = Vec::new();
    for (moving, looked) in template.looked() {
        let expected = if moving.clear { [0; 4] } else { [255; 4] };
        match looked {
            Ok(looked) => {
                let corners = looked.corners.iter().enumerate();
                let others: Vec<_> = corners.filter(|(_, are)| **are != expected).collect();
                if let Some(first) = others.first() {
                    wrong.push(format!(
                        "{}: in {} frames they are not {expected:?}, the first of them {first:?}",
                        moving.name,
                        others.len()
                    ));
                }
            }
            Err(why) => wrong.push(why.clone()),
        }
    }
    wrong
}

/// The roof is seen at the corners of the pieces while they move.
#[test]
fn the_corners_of_contraband_are_the_same_in_every_frame() {
    let wrong = corners_that_change_in(&CONTRABAND);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_corners_of_contraband_dev_are_the_same_in_every_frame() {
    let wrong = corners_that_change_in(&CONTRABAND_DEV);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Whether each frame of `file` takes the place of what was under it, also with
/// what it has transparent.
fn replaces(file: &[u8]) -> Vec<bool> {
    webp_chunks(file)
        .into_iter()
        .filter(|(name, _)| *name == b"ANMF")
        .map(|(_, data)| data[15] & 2 != 0)
        .collect()
}

/// What each frame of `file` leaves nothing of: one that is not mixed with what
/// was there leaves none of it, as an opaque one.
fn covering(file: &[u8]) -> Vec<Painted> {
    painted(file)
        .into_iter()
        .zip(replaces(file))
        .map(|(painted, replaces)| Painted {
            opaque: painted.opaque || replaces,
            ..painted
        })
        .collect()
}

/// The frames of `file` that are not in `slow`, counted from 0. `slow` has to
/// have the rest as they are but for their times. Of two in a row that are the
/// same it is the first one that is not there: the other paints it again.
fn left_out(file: &[u8], slow: &[u8]) -> Result<Vec<usize>, String> {
    /// A frame without its time.
    fn frames(file: &[u8]) -> Vec<(&[u8], &[u8])> {
        webp_chunks(file)
            .into_iter()
            .filter(|(name, _)| *name == b"ANMF")
            .map(|(_, data)| (&data[..12], &data[15..]))
            .collect()
    }
    // From the last one, for that.
    let mut kept = frames(slow).into_iter().rev().peekable();
    let mut left_out: Vec<usize> = frames(file)
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, frame)| kept.next_if_eq(frame).is_none())
        .map(|(index, _)| index)
        .collect();
    left_out.reverse();
    match kept.count() {
        0 => Ok(left_out),
        more => Err(format!("{more} frames are not those of the original")),
    }
}

/// What is wrong in the picture `name` once it is slowed: it has to have
/// `frames`, last `long` milliseconds, as before, and look the same.
fn slowed_wrong(name: &str, file: &[u8], frames: usize, long: u32) -> Vec<String> {
    let Some(slow) = slowed(file, ImageKind::Webp) else {
        return vec![format!("{name} is not slowed")];
    };
    let mut wrong = Vec::new();
    let (before, after) = (declared(file), declared(&slow));
    let size = |declared: &Declared| (declared.width, declared.height, declared.repeats);
    if size(&before) != size(&after) {
        wrong.push(format!(
            "{name} is {:?}, not {:?}",
            size(&after),
            size(&before)
        ));
    }
    let now = (after.durations.len(), after.durations.iter().sum::<u32>());
    if now != (frames, long) {
        wrong.push(format!(
            "{name} has (frames, ms) {now:?}, not {:?}",
            (frames, long)
        ));
    }
    if before.durations.iter().sum::<u32>() != long {
        wrong.push(format!("{name} is not {long} ms long"));
    }
    let covering = covering(file);
    match left_out(file, &slow) {
        Ok(left_out) => {
            let seen: Vec<usize> = left_out
                .into_iter()
                .filter(|&frame| !covering[(frame + 1) % covering.len()].repaints(&covering[frame]))
                .collect();
            if !seen.is_empty() {
                wrong.push(format!("{name}: {seen:?} were left out, and are missed"));
            }
        }
        Err(why) => wrong.push(format!("{name}: {why}")),
    }
    wrong
}

/// With Balanced, the pictures of fifteen frames a second go at ten: a third of
/// their frames are left out, each painted again by the one after it, so what
/// is seen is the same, in the same time.
#[test]
fn the_night_shift_can_be_slowed() {
    let reference = |path: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../plinth-tauri/tests/reference")
            .join(path);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{} cannot be read: {e}", path.display()))
    };
    let of_night_shift = |name: &str| NIGHT_SHIFT.picture(name).unwrap();
    let wrong: Vec<String> = [
        ("cabin", of_night_shift("cabin"), 120, 12_060),
        ("scope", of_night_shift("scope"), 120, 12_060),
        ("media", of_night_shift("media"), 40, 4_020),
        ("mist", reference("niebla/images/mist.webp"), 120, 12_000),
        (
            "bonfire",
            reference("niebla/images/bonfire.webp"),
            32,
            3_200,
        ),
        ("bokeh", bokeh(), 80, 8_040),
    ]
    .into_iter()
    .flat_map(|(name, file, frames, long)| slowed_wrong(name, &file, frames, long))
    .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What is wrong in each of `pictures` of `template`, its name, its frames once
/// it is slowed and how long it lasts, as [`slowed_wrong`] tells it.
fn slowed_wrong_in(template: &Animated, pictures: &[(&str, usize, u32)]) -> Vec<String> {
    let pictures = pictures.iter();
    pictures
        .flat_map(|&(name, frames, long)| match template.picture(name) {
            Ok(file) => slowed_wrong(name, &file, frames, long),
            Err(why) => vec![why],
        })
        .collect()
}

#[test]
fn contraband_can_be_slowed() {
    let wrong = slowed_wrong_in(
        &CONTRABAND,
        &[
            ("city", 80, 8_040),
            ("planet", 80, 8_040),
            ("case", 60, 6_030),
            ("case-tall", 60, 6_030),
            ("stereo", 40, 4_020),
            ("stereo-tall", 40, 4_020),
        ],
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn contraband_dev_can_be_slowed() {
    let wrong = slowed_wrong_in(
        &CONTRABAND_DEV,
        &[
            ("roof", 80, 8_040),
            ("agents", 80, 8_040),
            ("tabs", 40, 4_020),
        ],
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The two that change once a second are slow enough.
#[test]
fn the_slow_ones_of_the_night_shift_are_left() {
    for name in ["games", "windows"] {
        let file = NIGHT_SHIFT.picture(name).unwrap();
        assert!(slowed(&file, ImageKind::Webp).is_none(), "{name}");
    }
}

/// And so is the cursor of the panes.
#[test]
fn the_slow_one_of_contraband_dev_is_left() {
    let file = CONTRABAND_DEV.picture("panes").unwrap();
    assert!(slowed(&file, ImageKind::Webp).is_none());
}

/// The pictures of the sidebar: a push button, a key and a lever, each of the two as it is off and
/// on, and a lid. They are drawn at three times the key of a panel of 1920 × 480.
#[test]
fn the_controls_of_the_bar_are_light_and_still() {
    let names = [
        "bar-back",
        "bar-lock-off",
        "bar-lock-on",
        "bar-mouse-off",
        "bar-mouse-on",
        "bar-quit",
    ];
    let mut wrong = Vec::new();
    for name in names {
        let path = folder_of(NIGHT_SHIFT.folder).join(format!("images/{name}.webp"));
        let Ok(file) = std::fs::read(&path) else {
            wrong.push(format!("{name} is not there"));
            continue;
        };
        match plinth_infra::image_check::describe(&file) {
            Ok(facts) => {
                let is = (facts.kind, facts.width, facts.height, facts.animated);
                if is != (ImageKind::Webp, 246, 297, false) {
                    wrong.push(format!("{name} is {is:?}"));
                }
            }
            Err(why) => wrong.push(format!("{name}: {why}")),
        }
        if file.len() >= 6_000 {
            wrong.push(format!("{name}: {} bytes, not under 6,000", file.len()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An animated WebP of 8×8 frames, each of one colour, to check the reading
/// above against known values.
fn animation_of(colours: &[[u8; 4]], duration: u32, repeats: u16) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    // The animation flag, three reserved bytes, and the size minus one.
    body.extend(chunk(b"VP8X", &[2, 0, 0, 0, 7, 0, 0, 7, 0, 0]));
    let [low, high] = repeats.to_le_bytes();
    body.extend(chunk(b"ANIM", &[0, 0, 0, 0, low, high]));
    for colour in colours {
        let mut still = Cursor::new(Vec::new());
        let picture = DynamicImage::from(RgbaImage::from_pixel(8, 8, image::Rgba(*colour)));
        // One that is opaque says so only without a fourth channel.
        let picture = match colour[3] {
            255 => DynamicImage::from(picture.into_rgb8()),
            _ => picture,
        };
        picture
            .write_to(&mut still, image::ImageFormat::WebP)
            .unwrap();
        let mut frame = vec![0, 0, 0, 0, 0, 0, 7, 0, 0, 7, 0, 0];
        frame.extend(&duration.to_le_bytes()[..3]);
        // Drawn over the canvas without blending.
        frame.push(2);
        // The image chunk of the still file, without its RIFF header.
        frame.extend(image_chunk(&still.into_inner()));
        body.extend(chunk(b"ANMF", &frame));
    }
    chunk(b"RIFF", &body)
}

/// The chunk with the pixels of the still WebP `file`, whole.
fn image_chunk(file: &[u8]) -> Vec<u8> {
    let (name, data) = webp_chunks(file)
        .into_iter()
        .find(|(name, _)| *name == b"VP8L")
        .expect("no VP8L chunk");
    chunk(name, data)
}

/// The same, each frame of one grey.
fn animation(greys: &[u8], duration: u32, repeats: u16) -> Vec<u8> {
    let colours: Vec<[u8; 4]> = greys
        .iter()
        .map(|grey| [*grey, *grey, *grey, 255])
        .collect();
    animation_of(&colours, duration, repeats)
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
fn a_black_pixel_beside_a_painted_one_is_found() {
    use image::Rgba;
    let painted = Rgba([200, 90, 20, 255]);
    let count = |clear: [u8; 4], painted: Rgba<u8>| {
        let mut part = RgbaImage::from_pixel(8, 8, Rgba(clear));
        for (x, y) in [(3, 3), (4, 3), (3, 4), (4, 4)] {
            part.put_pixel(x, y, painted);
        }
        darkened(&part)
    };
    // Two pixels on each of the four sides.
    assert_eq!(count([0, 0, 0, 0], painted), 8);
    assert_eq!(count([BLACK, 0, 0, 0], painted), 8);
    // With a colour of its own, or beside something as dark, nothing is seen.
    assert_eq!(count([190, 80, 20, 0], painted), 0);
    assert_eq!(count([0, 0, 0, 0], Rgba([0, 0, LIT - 1, 255])), 0);
    // A black that is painted is part of the picture.
    assert_eq!(count([0, 0, 0, 255], painted), 0);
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

    let jumps = |greys: &[u8]| steps(&animation(greys, 67, 0), 0, |_, _| ()).jumps;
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

#[test]
fn of_two_frames_that_are_the_same_the_first_is_the_one_left_out() {
    let left_out_of = |greys: &[u8]| {
        let file = animation(greys, 67, 0);
        let slow = slowed(&file, ImageKind::Webp).expect("it is slowed");
        left_out(&file, &slow)
    };
    let without = left_out_of(&[10, 20, 30, 40, 50, 60]);
    assert_eq!(without.as_ref().map(Vec::len), Ok(2), "{without:?}");
    let third = without.as_ref().unwrap()[0];
    // The one left out, and the same again in the one after it.
    let mut greys = [10, 20, 30, 40, 50, 60];
    greys[third + 1] = greys[third];
    assert_eq!(left_out_of(&greys), without);
}

#[test]
fn what_is_behind_a_clear_picture_is_part_of_how_it_changes() {
    let clear = |grey: u8| [grey, grey, grey, 0];
    let steps = |colours: &[[u8; 4]]| steps(&animation_of(colours, 67, 0), 0, |_, _| ()).ordinary;
    // The colour of what is not seen.
    assert_eq!(steps(&[clear(0), clear(200), clear(90)]), [0.0, 0.0]);
    // Black and white that come over nothing: of red, green and blue, black is
    // not two of those of `BEHIND`, and white one.
    assert_eq!(steps(&[clear(0), [0, 0, 0, 255]]), [170.0]);
    assert_eq!(steps(&[clear(255), [255; 4]]), [85.0]);

    let corners = look_at(&animation_of(
        &[clear(0), [0, 0, 0, 128], [0, 0, 0, 255]],
        67,
        0,
    ))
    .corners;
    assert_eq!(corners, [[0; 4], [128; 4], [255; 4]]);
}

#[test]
fn a_clear_frame_that_leaves_something_of_another_is_found() {
    let file = animation_of(&[[200, 90, 20, 0]; 6], 67, 0);
    assert_eq!(thirds_missed(&file, true), [""; 0]);
    // Nothing of it is opaque, as the city has to be.
    assert_eq!(
        thirds_missed(&file, false),
        ["the next frame does not repaint [2, 5]"]
    );

    /// `file` with the byte `at` of the data of its frame `of` changed.
    fn with(file: &[u8], of: usize, at: usize, byte: u8) -> Vec<u8> {
        let mut file = file.to_vec();
        let starts: Vec<usize> = (0..file.len() - 4)
            .filter(|&start| &file[start..start + 4] == b"ANMF")
            .collect();
        file[starts[of] + 8 + at] = byte;
        file
    }
    // Mixed with what was there.
    assert_eq!(
        thirds_missed(&with(&file, 1, 15, 0), true),
        ["[1] are mixed with what was there"]
    );
    assert_eq!(
        thirds_missed(&with(&file, 3, 15, 0), true),
        [
            "[3] are mixed with what was there",
            "the next frame does not repaint [2]"
        ]
    );
    // Less wide than the one before it, and than the whole picture.
    assert_eq!(
        thirds_missed(&with(&file, 3, 6, 5), true),
        ["the next frame does not repaint [2]"]
    );
    let short = thirds_missed(&with(&file, 0, 6, 5), true);
    assert_eq!(short.len(), 2, "{short:?}");
    assert!(short[0].starts_with("the first is not whole"), "{short:?}");
}
