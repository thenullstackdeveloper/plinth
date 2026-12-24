//! The moving background of the reference template `theme-cristal-motion`,
//! `bokeh.webp`: a light animated WebP that loops without a jump and is never
//! brighter than the still picture it comes from, so the text over it reads
//! the same. What the file declares (size, frames, durations, repeats) is read
//! from its RIFF chunks; its pixels are decoded once for every test.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::OnceLock;

use image::codecs::webp::WebPDecoder;
use image::AnimationDecoder;

/// The brightest a pixel may be, as WCAG relative luminance: the brightest of
/// the still example, plus a difference nobody can see.
const MAX_LUMINANCE: f64 = 0.27;
/// How much bigger than an ordinary step the one from the last frame back to
/// the first may be.
const MAX_LOOP_STEP: f64 = 1.5;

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

/// Walks the RIFF chunks of an animated WebP: `VP8X` holds the size, `ANIM`
/// the repeats, and each `ANMF` is a frame with its duration.
fn declared(file: &[u8]) -> Declared {
    assert!(
        file.len() > 12 && &file[..4] == b"RIFF" && &file[8..12] == b"WEBP",
        "not a WebP file"
    );
    let mut size = None;
    let mut repeats = None;
    let mut durations = Vec::new();
    let mut rest = &file[12..];
    while rest.len() >= 8 {
        let length = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
        let name = &rest[..4];
        let data = rest
            .get(8..8 + length)
            .unwrap_or_else(|| panic!("the chunk {} is cut short", name.escape_ascii()));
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
        // A chunk of odd length is followed by one byte of padding.
        rest = rest.get(8 + length + length % 2..).unwrap_or_default();
    }
    let (width, height) = size.expect("no VP8X chunk, so it is not animated");
    Declared {
        width,
        height,
        repeats: repeats.expect("no ANIM chunk, so it is not animated"),
        durations,
    }
}

/// What the pixels of an animation measure.
#[derive(Debug)]
struct Measured {
    /// The WCAG relative luminance of the brightest pixel of each frame.
    brightest: Vec<f64>,
    /// The mean difference of a channel between each frame and the next.
    steps: Vec<f64>,
    /// The same from the last frame back to the first.
    loop_step: f64,
}

impl Measured {
    fn mean_step(&self) -> f64 {
        self.steps.iter().sum::<f64>() / self.steps.len() as f64
    }
}

/// The mean difference of a red, green or blue value between two RGBA frames.
fn difference(one: &[u8], other: &[u8]) -> f64 {
    let sum: u64 = one
        .as_chunks::<4>()
        .0
        .iter()
        .zip(other.as_chunks::<4>().0)
        .map(|(a, b)| {
            u64::from(a[0].abs_diff(b[0]))
                + u64::from(a[1].abs_diff(b[1]))
                + u64::from(a[2].abs_diff(b[2]))
        })
        .sum();
    sum as f64 / (one.len() / 4 * 3) as f64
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
    let mut steps = Vec::new();
    let mut first: Option<Vec<u8>> = None;
    let mut last: Option<Vec<u8>> = None;
    // One frame at a time: all of them together would take over 100 MB.
    let frames = WebPDecoder::new(Cursor::new(file)).unwrap().into_frames();
    for frame in frames {
        let pixels = frame.unwrap().into_buffer().into_raw();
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
        if let Some(last) = &last {
            steps.push(difference(last, &pixels));
        }
        first.get_or_insert_with(|| pixels.clone());
        last = Some(pixels);
    }
    assert!(!steps.is_empty(), "fewer than two frames");
    Measured {
        brightest,
        steps,
        loop_step: difference(&last.unwrap(), &first.unwrap()),
    }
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
    let measured = measured();
    let mean = measured.mean_step();
    assert!(mean > 0.0, "every frame is the same: it does not move");
    assert!(
        measured.loop_step <= MAX_LOOP_STEP * mean,
        "from the last frame to the first the picture changes by {:.3}, over {MAX_LOOP_STEP} \
         times the {mean:.3} of an ordinary step",
        measured.loop_step
    );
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
    let smooth = measure(&file);
    assert_eq!(smooth.steps, [10.0, 10.0, 10.0]);
    assert_eq!(smooth.loop_step, 10.0);

    let jump = measure(&animation(&[10, 20, 30, 40], 67, 0));
    assert_eq!(jump.loop_step, 30.0);
    assert!(jump.loop_step > MAX_LOOP_STEP * jump.mean_step());

    assert_eq!(measure(&animation(&[10, 10], 67, 0)).mean_step(), 0.0);

    // The luminance of these greys is 0.2664 and 0.2747.
    let light = measure(&animation(&[141, 143], 67, 0)).brightest;
    assert!(light[0] < MAX_LUMINANCE, "{light:?}");
    assert!(light[1] > MAX_LUMINANCE, "{light:?}");
}
