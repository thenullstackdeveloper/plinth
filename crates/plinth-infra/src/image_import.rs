//! A picture the user chooses for a button: read, made smaller if it is too
//! large, and given a name among the images of the template.
//!
//! Its file is only read. What it says of itself is looked at before any pixel
//! is: a header takes nothing, and what it promises could take all the memory
//! there is.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use image::codecs::gif::GifDecoder;
use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngDecoder, PngEncoder};
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageResult, Limits};
use plinth_application::{EditError, EditPart, EditTemplate, Picture, PictureProblem};
use plinth_domain::{
    ImageFacts, ImageKind, ImageLimits, ImageMeasure, ImagePath, ImageUse, UnsupportedImage,
};

use crate::image_check::{describe, png_chunks, ImageError};
use crate::template_dir::{read_capped, CappedError, TemplateAssets, WIDGETS};

/// The most bytes of a file that are read.
pub const MOST_READ: u64 = 32 * 1024 * 1024;

/// The most pixels a picture that is made smaller may have.
pub const MOST_PIXELS: u64 = 50_000_000;

/// The most memory a decoder may ask for: that many pixels, of the largest
/// there are, of eight bytes each.
const MOST_DECODED: u64 = MOST_PIXELS * 8;

/// How well a photo is written, of 100.
const JPEG_QUALITY: u8 = 85;

/// The longest name given to an image, without its extension: with room for its
/// number.
const MOST_NAME: usize = 48;

/// The folder of a template where the pictures of the user go.
const IMAGES: &str = "images";

/// A picture that was chosen and is not saved yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPicture {
    pub name: String,
    pub kind: ImageKind,
    pub width: u32,
    pub height: u32,
    /// Whether it moves.
    pub animated: bool,
    /// The size it had, if it was made smaller.
    pub was: Option<(u32, u32)>,
    /// How many bytes it had, if it was written again to weigh less and is as
    /// large as it was: `was` does not tell it then.
    pub weighed: Option<u64>,
    pub bytes: Arc<[u8]>,
}

/// The picture of the file at `path`, as `use_` allows it. How large the file is
/// is looked at before it is read, and no more than that is.
pub fn picked(path: &Path, use_: ImageUse) -> Result<NewPicture, PictureProblem> {
    let name = path.file_name().unwrap_or(path.as_os_str());
    let file = name.to_string_lossy().into_owned();
    let unreadable = |detail: String| PictureProblem::Unreadable {
        file: file.clone(),
        detail,
    };
    let too_heavy = || PictureProblem::TooHeavy {
        file: file.clone(),
        max: MOST_READ,
    };
    let meta = std::fs::metadata(path).map_err(|e| unreadable(e.to_string()))?;
    // Reading what is no file could have no end.
    if !meta.is_file() {
        return Err(unreadable("it is not a file".into()));
    }
    if meta.len() > MOST_READ {
        return Err(too_heavy());
    }
    let open = std::fs::File::open(path).map_err(|e| unreadable(e.to_string()))?;
    let bytes = read_capped(open, MOST_READ).map_err(|error| match error {
        CappedError::System(e) => unreadable(e.to_string()),
        CappedError::TooLong { .. } => too_heavy(),
    })?;
    fitted(&file, bytes, use_)
}

/// `bytes`, those of the file `file`, as `use_` allows them: as they are if they
/// fit, and made smaller if not. One that moves and an SVG are never changed, nor
/// are their pixels looked at.
pub fn fitted(file: &str, bytes: Vec<u8>, use_: ImageUse) -> Result<NewPicture, PictureProblem> {
    let broken = |reason| PictureProblem::Broken {
        file: file.to_string(),
        reason,
    };
    let facts = describe(&bytes).map_err(|error| match error {
        ImageError::NotAnImage => PictureProblem::NotAPicture {
            file: file.to_string(),
        },
        ImageError::Malformed(reason) => broken(reason),
    })?;
    let limits = use_.limits();
    let too_large = over(&facts, limits);
    let as_it_is = |bytes: Vec<u8>| NewPicture {
        name: file.to_string(),
        kind: facts.kind,
        width: facts.width,
        height: facts.height,
        animated: facts.animated,
        was: None,
        weighed: None,
        bytes: bytes.into(),
    };
    if facts.animated || facts.kind == ImageKind::Svg {
        return match too_large {
            None => Ok(as_it_is(bytes)),
            Some((measured, limit)) => Err(PictureProblem::TooLarge {
                file: file.to_string(),
                use_,
                measured,
                limit,
            }),
        };
    }
    if u64::from(facts.width) * u64::from(facts.height) > MOST_PIXELS {
        return Err(PictureProblem::TooManyPixels {
            file: file.to_string(),
            width: facts.width,
            height: facts.height,
            max: MOST_PIXELS,
        });
    }
    // Its header may be whole and its pixels not: the header says nothing of where it ends.
    let whole = Whole::read(&bytes, &facts).ok().flatten().ok_or_else(|| {
        broken(if ends_early(&bytes, facts.kind) {
            UnsupportedImage::Truncated
        } else {
            UnsupportedImage::Undecodable
        })
    })?;
    // One that fits is read too: without its pixels, the panel would draw nothing.
    if too_large.is_none() {
        return Ok(as_it_is(bytes));
    }
    // What was read is all that is needed from here on.
    let weight = facts.byte_len;
    drop(bytes);
    let small = whole
        .smaller(limits)
        .map_err(|_| broken(UnsupportedImage::Undecodable))?;
    let was = whole.seen();
    let is_as_large = was == (small.width, small.height);
    Ok(NewPicture {
        name: file.to_string(),
        kind: small.kind,
        width: small.width,
        height: small.height,
        animated: false,
        was: (!is_as_large).then_some(was),
        weighed: is_as_large.then_some(weight),
        bytes: small.bytes.into(),
    })
}

/// Whether `bytes`, of a `kind` whose header is whole, end before the image does: a PNG without its last
/// chunk, or a JPEG without its pixels; one cut in them is read all the same. A WebP says its length in its
/// header, a GIF is looked at to its end with it, and an SVG has no pixels.
fn ends_early(bytes: &[u8], kind: ImageKind) -> bool {
    match kind {
        ImageKind::Png => {
            let after_signature = bytes.get(8..).unwrap_or_default();
            !png_chunks(after_signature).any(|chunk| chunk.is_ok_and(|chunk| chunk.kind == b"IEND"))
        }
        ImageKind::Jpeg => jpeg_ends_before_its_scan(bytes),
        ImageKind::Webp | ImageKind::Gif | ImageKind::Svg => false,
    }
}

/// Whether a JPEG ends before its first scan, by its markers: not if there is something in them
/// that is no marker.
fn jpeg_ends_before_its_scan(bytes: &[u8]) -> bool {
    let mut rest = bytes.get(2..).unwrap_or_default();
    loop {
        let Some((&first, after)) = rest.split_first() else {
            return true;
        };
        if first != 0xFF {
            return false;
        }
        let fill = after.iter().take_while(|&&byte| byte == 0xFF).count();
        let Some((&code, after)) = after[fill..].split_first() else {
            return true;
        };
        rest = match code {
            // The scan, or the end of the image without one.
            0xDA | 0xD9 => return false,
            // A marker alone; every other one says how long it is, with its length counted.
            0x01 | 0xD0..=0xD7 => after,
            _ => {
                // One that is cut short leaves nothing after it.
                let length = after
                    .first_chunk()
                    .map_or(usize::MAX, |two| usize::from(u16::from_be_bytes(*two)));
                after.get(length..).unwrap_or_default()
            }
        };
    }
}

/// What an image is over, and how much there can be: its size first, and then
/// its bytes, as the loader looks at it.
fn over(facts: &ImageFacts, limits: ImageLimits) -> Option<(ImageMeasure, ImageMeasure)> {
    let ImageLimits {
        max_width,
        max_height,
        max_bytes,
    } = limits;
    if facts.width > max_width || facts.height > max_height {
        let pixels = |width, height| ImageMeasure::Pixels { width, height };
        return Some((
            pixels(facts.width, facts.height),
            pixels(max_width, max_height),
        ));
    }
    (facts.byte_len > max_bytes).then_some((
        ImageMeasure::Bytes(facts.byte_len),
        ImageMeasure::Bytes(max_bytes),
    ))
}

/// A picture with all its pixels, as its file has them: not turned yet.
struct Whole {
    image: DynamicImage,
    /// Whether something of it is clear; then its colours are already weighed by
    /// how solid they are ([`weigh`]).
    is_clear: bool,
    orientation: Orientation,
    /// What its colours mean.
    profile: Option<Vec<u8>>,
}

/// A picture as it is written.
struct Small {
    kind: ImageKind,
    width: u32,
    height: u32,
    bytes: Vec<u8>,
}

impl Whole {
    /// Reads `bytes`, whose header says `facts`. `None` if the reader sees another
    /// size in it: that one was not looked at.
    fn read(bytes: &[u8], facts: &ImageFacts) -> ImageResult<Option<Self>> {
        let reader = Cursor::new(bytes);
        let mut limits = Limits::default();
        limits.max_alloc = Some(MOST_DECODED);
        let mut decoder: Box<dyn ImageDecoder> = match facts.kind {
            ImageKind::Png => Box::new(PngDecoder::with_limits(reader, limits.clone())?),
            ImageKind::Webp => Box::new(WebPDecoder::new(reader)?),
            ImageKind::Jpeg => Box::new(JpegDecoder::new(reader)?),
            ImageKind::Gif => Box::new(GifDecoder::new(reader)?),
            // It has no pixels.
            ImageKind::Svg => return Ok(None),
        };
        if decoder.dimensions() != (facts.width, facts.height) {
            return Ok(None);
        }
        decoder.set_limits(limits)?;
        // Without them it is seen well enough.
        let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let profile = decoder.icc_profile().unwrap_or_default();
        let mut image = DynamicImage::from_decoder(decoder)?;
        let is_clear = weigh(&mut image);
        Ok(Some(Self {
            image,
            is_clear,
            orientation,
            // It is written with the colours of a screen, not with those of ink.
            profile: profile.filter(|profile| profile.get(16..20) != Some(b"CMYK")),
        }))
    }

    /// Its width and its height as it is seen.
    fn seen(&self) -> (u32, u32) {
        let (width, height) = self.image.dimensions();
        match self.orientation {
            Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH => (height, width),
            Orientation::NoTransforms
            | Orientation::Rotate180
            | Orientation::FlipHorizontal
            | Orientation::FlipVertical => (width, height),
        }
    }

    /// The largest of it that fits in `limits`. Each time it is made from the
    /// whole one, so it is only made smaller once.
    fn smaller(&self, limits: ImageLimits) -> ImageResult<Small> {
        let (width, height) = self.image.dimensions();
        // A side is as long as the other one, so a turn changes nothing here.
        let side = |most: u32, there: u32| f64::from(most) / f64::from(there);
        let most = limits.max_width.min(limits.max_height);
        let mut scale = side(most, width.max(height)).min(1.0);
        loop {
            let of = |there: u32| ((f64::from(there) * scale).round() as u32).clamp(1, there);
            let small = self.written(of(width), of(height), limits.max_bytes)?;
            let size = u64::try_from(small.bytes.len()).unwrap_or(u64::MAX);
            if size <= limits.max_bytes {
                return Ok(small);
            }
            let ratio = limits.max_bytes as f64 / size as f64;
            scale *= ratio.sqrt().min(0.9);
        }
    }

    /// It with `width` and `height`, before it is turned, and then turned.
    fn written(&self, width: u32, height: u32, max_bytes: u64) -> ImageResult<Small> {
        let mut image = resized(&self.image, width, height);
        if self.is_clear {
            unweigh(&mut image);
        }
        image.apply_orientation(self.orientation);
        let image = with_a_byte_each(image, self.is_clear);
        let (width, height) = image.dimensions();
        let mut bytes = Vec::new();
        // One that takes most of the room there is would leave none for the picture.
        let profile = self
            .profile
            .clone()
            .filter(|profile| u64::try_from(profile.len()).is_ok_and(|size| size <= max_bytes / 4));
        let kind = if self.is_clear {
            let (compression, filter) = (CompressionType::Default, PngFilter::Adaptive);
            let encoder = PngEncoder::new_with_quality(&mut bytes, compression, filter);
            write(encoder, &image, profile)?;
            ImageKind::Png
        } else {
            let encoder = JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
            write(encoder, &image, profile)?;
            ImageKind::Jpeg
        };
        Ok(Small {
            kind,
            width,
            height,
            bytes,
        })
    }
}

fn write(
    mut encoder: impl ImageEncoder,
    image: &DynamicImage,
    profile: Option<Vec<u8>>,
) -> ImageResult<()> {
    if let Some(profile) = profile {
        // One that cannot be written with it goes without.
        let _ = encoder.set_icc_profile(profile);
    }
    let (width, height) = image.dimensions();
    encoder.write_image(image.as_bytes(), width, height, image.color().into())
}

/// `image` of `width` by `height`. One much larger is averaged first: the filter
/// alone would take several times the memory it has.
fn resized(image: &DynamicImage, width: u32, height: u32) -> DynamicImage {
    let (from_width, from_height) = image.dimensions();
    if (from_width, from_height) == (width, height) {
        return image.clone();
    }
    let near = |there: u32, wanted: u32| there.min(wanted.saturating_mul(2));
    let (near_width, near_height) = (near(from_width, width), near(from_height, height));
    let filter = FilterType::CatmullRom;
    if (near_width, near_height) == (from_width, from_height) {
        return image.resize_exact(width, height, filter);
    }
    image
        .thumbnail_exact(near_width, near_height)
        .resize_exact(width, height, filter)
}

/// `image` with a byte for each colour, and for how clear it is only with
/// `is_clear`. One of greys stays so: its profile is of greys.
fn with_a_byte_each(image: DynamicImage, is_clear: bool) -> DynamicImage {
    match (image.color().has_color(), is_clear) {
        (true, true) => image.into_rgba8().into(),
        (true, false) => image.into_rgb8().into(),
        (false, true) => image.into_luma_alpha8().into(),
        (false, false) => image.into_luma8().into(),
    }
}

/// Weighs each colour of `image` by how solid it is, so that the colour nobody
/// sees of what is clear does not get into what is beside it when they are put
/// together. Returns whether anything is clear; if not, nothing is changed.
fn weigh(image: &mut DynamicImage) -> bool {
    fn is_clear<T: Copy + Into<u32>>(samples: &[T], each: usize, most: u32) -> bool {
        let mut solid = samples.iter().skip(each - 1).step_by(each);
        solid.any(|solid| (*solid).into() < most)
    }
    let is_clear = match &*image {
        DynamicImage::ImageLumaA8(image) => is_clear(image, 2, u8::MAX.into()),
        DynamicImage::ImageRgba8(image) => is_clear(image, 4, u8::MAX.into()),
        DynamicImage::ImageLumaA16(image) => is_clear(image, 2, u16::MAX.into()),
        DynamicImage::ImageRgba16(image) => is_clear(image, 4, u16::MAX.into()),
        _ => false,
    };
    if is_clear {
        // Both are at most `most`, so it is too.
        each_colour(image, |colour, solid, most| {
            (colour * solid + most / 2) / most
        });
    }
    is_clear
}

/// Undoes [`weigh`].
fn unweigh(image: &mut DynamicImage) {
    each_colour(image, |colour, solid, most| match solid {
        0 => 0,
        solid => ((colour * most + solid / 2) / solid).min(most),
    });
}

/// Changes each colour of `image` by `change`, which gets it, how solid it is and
/// the most each can be, and gives one that is not over that.
fn each_colour(image: &mut DynamicImage, change: impl Fn(u64, u64, u64) -> u64) {
    fn all<T: Copy + Into<u64> + TryFrom<u64>>(
        samples: &mut [T],
        each: usize,
        most: T,
        change: impl Fn(u64, u64, u64) -> u64,
    ) {
        for pixel in samples.chunks_exact_mut(each) {
            let Some((solid, colours)) = pixel.split_last_mut() else {
                continue;
            };
            for colour in colours {
                let changed = change((*colour).into(), (*solid).into(), most.into());
                *colour = T::try_from(changed).unwrap_or(most);
            }
        }
    }
    match image {
        DynamicImage::ImageLumaA8(image) => all(image, 2, u8::MAX, change),
        DynamicImage::ImageRgba8(image) => all(image, 4, u8::MAX, change),
        DynamicImage::ImageLumaA16(image) => all(image, 2, u16::MAX, change),
        DynamicImage::ImageRgba16(image) => all(image, 4, u16::MAX, change),
        _ => {}
    }
}

/// `original` as the name of an image of a template, with the extension of `kind`.
pub fn file_name(original: &str, kind: ImageKind) -> String {
    format!("{}.{}", stem_of(original), extension(kind))
}

fn extension(kind: ImageKind) -> &'static str {
    match kind {
        ImageKind::Jpeg => "jpg",
        kind => kind.name(),
    }
}

/// What is left of the name `original`, without its extension, with what an
/// [`ImagePath`] admits: a space is a `-`, and the rest goes. `image` if that is
/// nothing.
fn stem_of(original: &str) -> String {
    let stem = original.rsplit_once('.').map_or(original, |(stem, _)| stem);
    let mut kept = String::new();
    for c in stem.chars() {
        let c = if c.is_whitespace() { '-' } else { c };
        // Two dots would lead out of the folder, and two dashes are of a gap.
        let again = matches!(c, '.' | '-') && kept.ends_with(['.', '-']);
        let goes = c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        let starts = !kept.is_empty() || c.is_ascii_alphanumeric();
        if goes && starts && !again && kept.len() < MOST_NAME {
            kept.push(c);
        }
    }
    let kept = kept.trim_end_matches(['.', '-', '_']);
    if kept.is_empty() {
        return "image".to_string();
    }
    // One Windows keeps for a device is so with any extension.
    match ImagePath::parse(&format!("{kept}.png")) {
        Ok(_) => kept.to_string(),
        Err(_) => format!("image-{kept}"),
    }
}

/// A draft whose pictures are all files, and those to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub template: EditTemplate,
    pub files: BTreeMap<ImagePath, Arc<[u8]>>,
    pub names: BTreeMap<u64, ImagePath>,
}

/// `draft` with a file of `assets` for each of its new `pictures`: one that is
/// there already with the same bytes, or a new one with a name nothing there has.
/// Nothing is written.
pub fn resolve(
    draft: &EditTemplate,
    assets: &TemplateAssets,
    pictures: &BTreeMap<u64, Arc<NewPicture>>,
) -> Result<Resolved, EditError> {
    let mut template = draft.clone();
    let mut given = Given {
        assets,
        pictures,
        there: BTreeMap::new(),
        files: BTreeMap::new(),
        names: BTreeMap::new(),
    };
    // Those of a widget go first, and in its folder: its file names nothing out of it, and a button can have
    // one that is there.
    for (widget, looks) in &mut template.widget_looks {
        let folder = format!("{WIDGETS}/{}", widget.as_str());
        for part in looks.values_mut().flat_map(BTreeMap::values_mut) {
            if let EditPart::Image(picture) = part {
                given.settle(picture, &folder)?;
            }
        }
    }
    let looks = template.buttons.iter_mut().flat_map(|button| {
        let faces = button.faces.iter_mut().map(|face| &mut face.look);
        std::iter::once(&mut button.look).chain(faces)
    });
    let backgrounds = [&mut template.background, &mut template.panel_background]
        .into_iter()
        .chain(template.pages.iter_mut().map(|page| &mut page.background));
    let places = looks
        .flat_map(|look| [&mut look.icon, &mut look.image])
        .chain(backgrounds)
        .flatten();
    for picture in places {
        match picture {
            Picture::New(id) if given.names.contains_key(id) => {
                *picture = Picture::File(given.names[id].as_str().to_string());
            }
            _ => given.settle(picture, IMAGES)?,
        }
    }
    Ok(Resolved {
        files: given.files,
        names: given.names,
        template,
    })
}

/// The new pictures of a draft as they are given a file.
struct Given<'a> {
    assets: &'a TemplateAssets,
    pictures: &'a BTreeMap<u64, Arc<NewPicture>>,
    /// What there is in each folder that was looked into.
    there: BTreeMap<String, BTreeSet<String>>,
    files: BTreeMap<ImagePath, Arc<[u8]>>,
    /// The file of each one: the first, if it is in more than one folder.
    names: BTreeMap<u64, ImagePath>,
}

impl Given<'_> {
    /// Makes `picture`, if it is new, the file it is in `folder`.
    fn settle(&mut self, picture: &mut Picture, folder: &str) -> Result<(), EditError> {
        let Picture::New(id) = *picture else {
            return Ok(());
        };
        let new = self.pictures.get(&id).ok_or(EditError::OriginalGone)?;
        let assets = self.assets;
        let there = self
            .there
            .entry(folder.to_string())
            .or_insert_with(|| names_in(assets, folder));
        let path = put(new, assets, folder, there, &mut self.files)?;
        *picture = Picture::File(path.as_str().to_string());
        self.names.entry(id).or_insert(path);
        Ok(())
    }
}

/// What there is in `folder`, one of those of `assets`, whatever it is. One that is a
/// link, or is behind one, is not looked into: nothing can be written there.
fn names_in(assets: &TemplateAssets, folder: &str) -> BTreeSet<String> {
    let Some(mut all) = assets.folder().map(Path::to_path_buf) else {
        return BTreeSet::new();
    };
    let is_folder = folder.split('/').all(|part| {
        all.push(part);
        std::fs::symlink_metadata(&all).is_ok_and(|meta| meta.is_dir())
    });
    let folder = all;
    let entries = is_folder.then(|| std::fs::read_dir(&folder).ok()).flatten();
    entries
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// The name of `picture` in `folder`, among those `there` and those of `files`, where it goes
/// if it is new. `Fire.png` and `fire.png` are the same name: on many disks they
/// are the same file.
fn put(
    picture: &NewPicture,
    assets: &TemplateAssets,
    folder: &str,
    there: &BTreeSet<String>,
    files: &mut BTreeMap<ImagePath, Arc<[u8]>>,
) -> Result<ImagePath, EditError> {
    let stem = stem_of(&picture.name);
    let size = u64::try_from(picture.bytes.len()).unwrap_or(u64::MAX);
    let path = |name: &str| ImagePath::parse(&format!("{folder}/{name}"));
    for n in 1u32.. {
        let number = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let name = format!("{stem}{number}.{}", extension(picture.kind));
        let wanted = path(&name).map_err(|error| EditError::Template(error.into()))?;
        let is_it = |other: &str| other.eq_ignore_ascii_case(&name);
        let mut is_taken = false;
        for other in there.iter().filter(|other| is_it(other)) {
            is_taken = true;
            // One that is longer is not read to the end.
            let same = path(other).ok().filter(|path| {
                let bytes = assets.read(path, size);
                bytes.is_ok_and(|bytes| *bytes == *picture.bytes)
            });
            if let Some(same) = same {
                return Ok(same);
            }
        }
        for (other, bytes) in files.iter() {
            if other.as_str().eq_ignore_ascii_case(wanted.as_str()) {
                is_taken = true;
                if *bytes == picture.bytes {
                    return Ok(other.clone());
                }
            }
        }
        if !is_taken {
            files.insert(wanted.clone(), Arc::clone(&picture.bytes));
            return Ok(wanted);
        }
    }
    Err(EditError::NotWhatWasAsked)
}

#[cfg(test)]
mod tests {
    use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
    use image::metadata::Orientation;
    use image::{ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, RgbImage, RgbaImage};
    use plinth_application::{
        Cell, EditAction, EditButton, EditFace, EditPage, EditTheme, Look, OnPanel, Picture, Place,
    };
    use plinth_domain::testing::word;
    use plinth_domain::{ImageMeasure, ImagePolicy, UnsupportedImage, WidgetName};
    use std::io::Cursor;
    use std::path::PathBuf;

    use super::*;
    use crate::image_check::describe;
    use crate::image_check::test_images::{
        chunk, gif, idat, ihdr, jpeg, png, png_from, segment, vp8x, webp, webp_image,
    };

    const MIB: usize = 1024 * 1024;
    const KIB: usize = 1024;

    /// Noise that is always the same: it does not compress.
    fn noise() -> impl FnMut() -> u8 {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[3]
        }
    }

    fn as_png(image: &RgbaImage) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    /// Without a channel for what is clear.
    fn as_opaque_png(image: &RgbImage) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    fn as_jpeg(image: &RgbImage, profile: Option<&[u8]>) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 90);
        if let Some(profile) = profile {
            encoder.set_icc_profile(profile.to_vec()).unwrap();
        }
        let (width, height) = image.dimensions();
        encoder
            .write_image(image.as_raw(), width, height, ExtendedColorType::Rgb8)
            .unwrap();
        bytes
    }

    /// A whole one of `side` by `side`: those of `test_images` have no pixels.
    fn as_still(side: u32, format: ImageFormat) -> Vec<u8> {
        let image = image::DynamicImage::from(scene(side, side)).into_rgba8();
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    /// Red, green, blue and white, from the top left as it is read.
    const QUARTERS: [[u8; 3]; 4] = [[220, 30, 30], [30, 200, 30], [30, 30, 220], [240, 240, 240]];

    fn quarter_at(x: u32, y: u32, width: u32, height: u32) -> [u8; 3] {
        QUARTERS[usize::from(x >= width / 2) + 2 * usize::from(y >= height / 2)]
    }

    fn scene(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            image::Rgb(quarter_at(x, y, width, height))
        })
    }

    /// Whether the middle of each quarter of `bytes` is as in [`scene`].
    fn is_the_scene(bytes: &[u8]) -> bool {
        let image = image::load_from_memory(bytes).unwrap().into_rgb8();
        let (width, height) = image.dimensions();
        [(1, 1), (3, 1), (1, 3), (3, 3)].iter().all(|(x, y)| {
            let (x, y) = (width * x / 4, height * y / 4);
            let wanted = quarter_at(x, y, width, height);
            let there = image.get_pixel(x, y).0;
            there.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) < 25)
        })
    }

    /// Checks that the size and the kind `picture` says are those of its bytes, and
    /// that a template may use it so.
    fn check(picture: &NewPicture, use_: ImageUse) {
        let facts = describe(&picture.bytes).unwrap();
        assert_eq!(facts.kind, picture.kind);
        assert_eq!((facts.width, facts.height), (picture.width, picture.height));
        let path = ImagePath::parse(&format!("images/a.{}", picture.kind.name())).unwrap();
        assert_eq!(ImagePolicy::check(&path, &facts, use_), Ok(()));
    }

    fn fits(file: &str, bytes: &[u8], use_: ImageUse) -> NewPicture {
        let picture = fitted(file, bytes.to_vec(), use_).unwrap();
        check(&picture, use_);
        picture
    }

    /// `picture` is the file there was, and nothing says that it was made smaller.
    fn assert_kept(picture: &NewPicture, bytes: &[u8], what: &str) {
        assert!(*picture.bytes == *bytes, "{what} is another one");
        assert_eq!((picture.was, picture.weighed), (None, None), "{what}");
    }

    /// A PNG of 10 × 10 with `size` bytes, most of them of something no one draws.
    fn png_of(size: usize, animated: bool) -> Vec<u8> {
        let start = |filling: usize| {
            let mut chunks = vec![ihdr(10, 10)];
            if animated {
                chunks.push(chunk(b"acTL", &[0, 0, 0, 1, 0, 0, 0, 0]));
            }
            chunks.push(chunk(b"prVt", &vec![b'a'; filling]));
            chunks.extend([idat(10, 10), chunk(b"IEND", &[])]);
            png_from(&chunks)
        };
        let bytes = start(size - start(0).len());
        assert_eq!(bytes.len(), size);
        bytes
    }

    fn svg(width: u32, height: u32, filling: usize) -> Vec<u8> {
        let filling = "a".repeat(filling);
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><!--{filling}--></svg>"#)
            .into_bytes()
    }

    #[test]
    fn a_large_photo_is_made_smaller_and_told() {
        let photo = scene(3000, 2000);
        for (file, bytes) in [
            ("photo.jpg", as_jpeg(&photo, None)),
            ("photo.png", as_opaque_png(&photo)),
            // It could have something clear, and has nothing.
            (
                "alpha.png",
                as_png(&image::DynamicImage::from(photo.clone()).into_rgba8()),
            ),
        ] {
            let small = fits(file, &bytes, ImageUse::ButtonImage);
            assert_eq!(
                small.kind,
                ImageKind::Jpeg,
                "{file}: nothing of it is clear"
            );
            assert_eq!(small.width, 1024, "{file}: as large as it can be");
            assert!(
                (682..=683).contains(&small.height),
                "{file}: {}",
                small.height
            );
            assert_eq!(small.was, Some((3000, 2000)), "{file}");
            // One thing is told, and not two.
            assert_eq!(small.weighed, None, "{file}");
            assert!(is_the_scene(&small.bytes), "{file}");

            let icon = fits(file, &bytes, ImageUse::Icon);
            assert_eq!(icon.width, 256, "{file}");
            assert!(
                (170..=171).contains(&icon.height),
                "{file}: {}",
                icon.height
            );
            assert_eq!(icon.was, Some((3000, 2000)), "{file}");
        }
        // The other way up, by its height.
        let tall = as_jpeg(&scene(2000, 3000), None);
        let small = fits("tall.jpg", &tall, ImageUse::ButtonImage);
        assert_eq!(small.height, 1024);
        assert!((682..=683).contains(&small.width), "{}", small.width);
        // One line is still one.
        let line = as_jpeg(&scene(4000, 2), None);
        let small = fits("line.jpg", &line, ImageUse::ButtonImage);
        assert_eq!((small.width, small.height), (1024, 1));
    }

    #[test]
    fn a_pixel_over_the_limit_is_what_makes_it_smaller() {
        for (use_, side) in [(ImageUse::ButtonImage, 1024), (ImageUse::Icon, 256)] {
            for (width, height) in [(side, side), (side, 1), (1, side)] {
                let bytes = as_opaque_png(&scene(width, height));
                let what = format!("{width}x{height} as {use_}");
                assert_kept(&fits("a.png", &bytes, use_), &bytes, &what);
            }
            for (width, height) in [(side + 1, side), (side, side + 1)] {
                let bytes = as_opaque_png(&scene(width, height));
                let small = fits("a.png", &bytes, use_);
                assert_eq!(small.was, Some((width, height)), "{use_}");
                assert_eq!(small.width.max(small.height), side, "{use_}");
            }
        }
    }

    #[test]
    fn one_that_fits_is_kept_byte_by_byte() {
        let all: [(&str, Vec<u8>, ImageKind); 7] = [
            ("a.png", png(10, 10), ImageKind::Png),
            ("a.jpg", as_jpeg(&scene(200, 100), None), ImageKind::Jpeg),
            ("a.webp", as_still(256, ImageFormat::WebP), ImageKind::Webp),
            ("a.gif", as_still(256, ImageFormat::Gif), ImageKind::Gif),
            // Animated, too.
            ("b.gif", gif(256, 256, 3), ImageKind::Gif),
            ("b.png", png_of(1000, true), ImageKind::Png),
            ("a.svg", svg(256, 256, 0), ImageKind::Svg),
        ];
        for (file, bytes, kind) in all {
            for use_ in [ImageUse::ButtonImage, ImageUse::Icon] {
                let picture = fits(file, &bytes, use_);
                assert_kept(&picture, &bytes, file);
                assert_eq!(picture.kind, kind, "{file}");
            }
        }
        // To the last byte, and not one more.
        for (use_, most) in [(ImageUse::ButtonImage, MIB), (ImageUse::Icon, 256 * KIB)] {
            let bytes = png_of(most, false);
            assert_kept(&fits("a.png", &bytes, use_), &bytes, "the largest");
            let bytes = png_of(most + 1, false);
            let picture = fits("a.png", &bytes, use_);
            assert!(picture.bytes.len() <= most, "{}", picture.bytes.len());
            // It is as large as it was, and it was written again: what is told is what it weighed.
            assert_eq!((picture.width, picture.height), (10, 10));
            let weighed = u64::try_from(most + 1).unwrap();
            assert_eq!((picture.was, picture.weighed), (None, Some(weighed)));
        }
    }

    #[test]
    fn a_clear_one_that_weighs_too_much_is_made_smaller_until_it_fits() {
        let mut next = noise();
        for (use_, side, least) in [
            (ImageUse::ButtonImage, 1000, 400),
            // It is over both.
            (ImageUse::ButtonImage, 1500, 400),
            // And only by a little.
            (ImageUse::Icon, 256, 200),
        ] {
            let image = RgbaImage::from_fn(side, side, |_, _| {
                image::Rgba([next(), next(), next(), next()])
            });
            let bytes = as_png(&image);
            assert!(u64::try_from(bytes.len()).unwrap() > use_.limits().max_bytes);
            let small = fits("a.png", &bytes, use_);
            assert_eq!(small.kind, ImageKind::Png, "{side}: it is clear");
            assert_eq!((small.was, small.weighed), (Some((side, side)), None));
            assert_eq!(small.width, small.height, "{side}: it keeps its shape");
            assert!(small.width < side, "{side}: {}", small.width);
            assert!(
                small.width >= least,
                "{side}: smaller than it takes, {}",
                small.width
            );
        }
        // One that is not clear, at the quality it is written with.
        let image = RgbImage::from_fn(1024, 1024, |_, _| image::Rgb([next(), next(), next()]));
        let small = fits("a.png", &as_opaque_png(&image), ImageUse::ButtonImage);
        assert_eq!(small.kind, ImageKind::Jpeg);
    }

    #[test]
    fn a_clear_one_stays_clear() {
        let side = 2000;
        let image = RgbaImage::from_fn(side, side, |x, _| {
            image::Rgba([200, 40, 40, [0, 128, 255][(x * 3 / side) as usize]])
        });
        let small = fits("a.png", &as_png(&image), ImageUse::ButtonImage);
        assert_eq!(small.kind, ImageKind::Png);
        assert_eq!((small.width, small.height), (1024, 1024));
        let image = image::load_from_memory(&small.bytes).unwrap().into_rgba8();
        for (x, clear) in [(100, 0), (512, 128), (900, 255)] {
            let there = image.get_pixel(x, 500).0;
            assert!(there[3].abs_diff(clear) <= 2, "{x}: {there:?}");
            // Nor does what is clear darken what is beside it.
            assert!(clear == 0 || there[0].abs_diff(200) <= 3, "{x}: {there:?}");
        }
    }

    /// `upright` as a camera held in the way `orientation` writes it: by the
    /// table of Exif, where the first row and the first column are.
    fn turned(upright: &RgbImage, orientation: u8) -> RgbImage {
        let (w, h) = upright.dimensions();
        let (width, height) = if orientation < 5 { (w, h) } else { (h, w) };
        RgbImage::from_fn(width, height, |x, y| {
            let (x, y) = match orientation {
                1 => (x, y),
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (w - 1 - y, x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (y, h - 1 - x),
            };
            *upright.get_pixel(x, y)
        })
    }

    /// `jpeg` saying that it is turned by `orientation`.
    fn saying(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let mut exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        exif.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0, 0]);
        [&jpeg[..2], &segment(0xE1, &exif), &jpeg[2..]].concat()
    }

    #[test]
    fn a_turned_photo_stays_upright() {
        let upright = scene(1200, 800);
        for orientation in 1..=8 {
            let bytes = saying(&as_jpeg(&turned(&upright, orientation), None), orientation);
            let small = fits("a.jpg", &bytes, ImageUse::ButtonImage);
            assert_eq!(small.width, 1024, "{orientation}");
            assert!((682..=683).contains(&small.height), "{orientation}");
            assert!(is_the_scene(&small.bytes), "{orientation} is turned");
            // The size it had is the one that was seen.
            assert_eq!(small.was, Some((1200, 800)), "{orientation}");
            // It says no turn any more, or it would be turned twice.
            let mut decoder = JpegDecoder::new(Cursor::new(&small.bytes[..])).unwrap();
            let left = decoder.orientation().unwrap();
            assert_eq!(left, Orientation::NoTransforms, "{orientation}");
        }
    }

    /// Only its bytes are too many: it is written again as large as it is seen,
    /// which is not how its header says it, and it is what it weighed that is told.
    #[test]
    fn a_turned_photo_that_only_weighs_too_much_is_told_by_its_weight() {
        for orientation in 1..=8 {
            let photo = as_jpeg(&turned(&scene(300, 200), orientation), None);
            let filling = segment(0xFE, &[b'a'; 65_000]).repeat(17);
            let heavy = [&photo[..2], &filling, &photo[2..]].concat();
            assert!(heavy.len() > MIB);
            let heavy = saying(&heavy, orientation);
            let picture = fits("a.jpg", &heavy, ImageUse::ButtonImage);
            assert_eq!((picture.width, picture.height), (300, 200), "{orientation}");
            assert!(is_the_scene(&picture.bytes), "{orientation} is turned");
            let weighed = u64::try_from(heavy.len()).ok();
            assert_eq!(
                (picture.was, picture.weighed),
                (None, weighed),
                "{orientation}"
            );
        }
    }

    /// What the reader takes for good is put as it is seen, with what it lacks.
    #[test]
    fn a_photo_that_ends_half_way_is_put_or_told() {
        let photo = as_jpeg(&scene(1500, 1000), None);
        let cut = photo[..photo.len() / 2].to_vec();
        match fitted("a.jpg", cut, ImageUse::ButtonImage) {
            Ok(picture) => {
                check(&picture, ImageUse::ButtonImage);
                assert_eq!(picture.was, Some((1500, 1000)));
            }
            Err(why) => assert!(matches!(why, PictureProblem::Broken { .. }), "{why:?}"),
        }
    }

    #[test]
    fn the_colours_of_a_photo_go_with_it() {
        let profile: Vec<u8> = (0..=255).cycle().take(700).collect();
        let bytes = as_jpeg(&scene(1500, 1000), Some(&profile));
        let small = fits("a.jpg", &bytes, ImageUse::ButtonImage);
        let mut decoder = JpegDecoder::new(Cursor::new(&small.bytes[..])).unwrap();
        assert_eq!(decoder.icc_profile().unwrap(), Some(profile));
    }

    /// What is clear has a colour too, which nobody sees: most programs leave it
    /// black, and it would be a dark line around the rest.
    #[test]
    fn the_colour_of_what_is_clear_is_not_seen() {
        let side = 1500;
        // In columns of one pixel, so that each one is put together with its neighbour.
        let of = |x: u32| {
            if x.is_multiple_of(2) {
                [0, 0, 0, 0]
            } else {
                [250, 200, 40, 255]
            }
        };
        let eight = RgbaImage::from_fn(side, side, |x, _| image::Rgba(of(x)));
        let sixteen = image::DynamicImage::from(eight.clone()).into_rgba16();
        let mut deep = Cursor::new(Vec::new());
        sixteen.write_to(&mut deep, ImageFormat::Png).unwrap();
        for bytes in [as_png(&eight), deep.into_inner()] {
            let small = fits("a.png", &bytes, ImageUse::Icon);
            assert_eq!(small.kind, ImageKind::Png);
            let image = image::load_from_memory(&small.bytes).unwrap().into_rgba8();
            for pixel in image.pixels() {
                let [r, g, b, solid] = pixel.0;
                assert!((60..=195).contains(&solid), "{pixel:?}");
                let far = [r.abs_diff(250), g.abs_diff(200), b.abs_diff(40)];
                assert!(far.iter().all(|far| *far <= 4), "{pixel:?}");
            }
        }
    }

    /// Its profile alone would never fit: it goes without, and does not try for ever.
    #[test]
    fn a_profile_that_leaves_no_room_does_not_go() {
        let profile = vec![7; 300 * KIB];
        let bytes = as_jpeg(&scene(600, 400), Some(&profile));
        let small = fits("a.jpg", &bytes, ImageUse::Icon);
        assert_eq!(small.width, 256);
        let mut decoder = JpegDecoder::new(Cursor::new(&small.bytes[..])).unwrap();
        assert_eq!(decoder.icc_profile().unwrap(), None);
    }

    /// Its profile is of greys, and would say nothing of three colours.
    #[test]
    fn a_grey_photo_is_still_grey() {
        let grey = image::GrayImage::from_fn(1500, 1000, |x, _| image::Luma([(x / 6) as u8]));
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, 90)
            .write_image(grey.as_raw(), 1500, 1000, ExtendedColorType::L8)
            .unwrap();
        let small = fits("a.jpg", &bytes, ImageUse::ButtonImage);
        let decoder = JpegDecoder::new(Cursor::new(&small.bytes[..])).unwrap();
        assert_eq!(decoder.color_type(), image::ColorType::L8);
    }

    /// A photo with two headers, the second one of a size that would take the
    /// memory: the reader takes no file that has both.
    #[test]
    fn a_second_header_does_not_hide_a_huge_photo() {
        let photo = as_jpeg(&scene(1500, 1000), None);
        let at = photo.windows(2).position(|pair| pair == [0xFF, 0xC0]);
        let at = at.expect("a baseline header");
        let mut huge = photo[at..].to_vec();
        huge[5..9].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
        let two = [&photo[..at], &photo[at..at + 19], &huge[..]].concat();
        let why = fitted("a.jpg", two, ImageUse::ButtonImage).unwrap_err();
        assert!(matches!(why, PictureProblem::Broken { .. }), "{why:?}");
    }

    /// A photo that is of `width` by `height` for [`describe`], and as large as one
    /// can be for the reader. After `alone`, a marker without a length, the reader
    /// takes the next two bytes for one: `FF C0`, the start of the first header, are
    /// 65472 bytes that it skips, and the second is all it sees.
    fn of_two_sizes(alone: u8, width: u16, height: u16) -> Vec<u8> {
        const SKIPPED: usize = 0xFFC0;
        let photo = as_jpeg(&scene(16, 16), None);
        let at = photo.windows(2).position(|pair| pair == [0xFF, 0xC0]);
        let (tables, header) = photo.split_at(at.expect("a baseline header"));
        let of = |width: u16, height: u16| {
            let mut header = header.to_vec();
            header[5..7].copy_from_slice(&height.to_be_bytes());
            header[7..9].copy_from_slice(&width.to_be_bytes());
            header
        };
        let mut first = of(width, height);
        first.resize(SKIPPED, 0);
        let huge = of(u16::MAX, u16::MAX);
        [tables, &[0xFF, alone], &first[..], &huge[..]].concat()
    }

    /// Both sizes are of good faith for who reads them: only putting one beside the
    /// other tells that 12.9 GB would be asked for. What is said is the same
    /// without that, once they have been: so it is asked of the reading itself.
    #[test]
    fn a_size_that_only_the_reader_sees_is_not_read() {
        for alone in [0xD0, 0x01] {
            for (width, height) in [(1500, 1000), (100, 100)] {
                let bytes = of_two_sizes(alone, width, height);
                let facts = describe(&bytes).unwrap();
                let said = (u32::from(width), u32::from(height));
                assert_eq!((facts.width, facts.height), said);
                let reader = JpegDecoder::new(Cursor::new(&bytes[..])).unwrap();
                assert_eq!(reader.dimensions(), (65_535, 65_535));

                let read = Whole::read(&bytes, &facts).map(|whole| whole.is_some());
                assert!(matches!(read, Ok(false)), "{alone:x}: {read:?}");
            }
            let why = fitted("a.jpg", of_two_sizes(alone, 1500, 1000), ImageUse::Icon);
            let broken = matches!(why, Err(PictureProblem::Broken { .. }));
            assert!(broken, "{alone:x}: it is put");
        }
    }

    /// One that would be kept byte by byte is looked at too: the panel would have
    /// nothing to draw. One that moves is not read, whatever is in it.
    #[test]
    fn one_that_fits_and_cannot_be_seen_is_told() {
        let photo = as_opaque_png(&scene(200, 100));
        for (what, file, bytes) in [
            ("no pixels", "a.jpg", jpeg(0xC0, 8, 100, 100)),
            (
                "no pixels",
                "a.png",
                png_from(&[ihdr(10, 10), chunk(b"IEND", &[])]),
            ),
            ("no pixels", "a.webp", webp_image(10, 10)),
            ("half of them", "a.png", photo[..photo.len() / 2].to_vec()),
            ("two sizes", "a.jpg", of_two_sizes(0xD0, 100, 100)),
        ] {
            for use_ in [ImageUse::ButtonImage, ImageUse::Icon] {
                let why = fitted(file, bytes.clone(), use_).map(|_| "it is put");
                let Err(PictureProblem::Broken { file: said, .. }) = why else {
                    panic!("{file}, {what}: {why:?}");
                };
                assert_eq!(said, file);
            }
        }
        let moving = gif(256, 256, 3);
        assert_kept(&fits("a.gif", &moving, ImageUse::Icon), &moving, "it moves");
    }

    fn pixels(width: u32, height: u32) -> ImageMeasure {
        ImageMeasure::Pixels { width, height }
    }

    fn bytes(size: usize) -> ImageMeasure {
        ImageMeasure::Bytes(size.try_into().unwrap())
    }

    /// What does not go, with the limit it is over.
    fn assert_too_large(
        file: &str,
        all: Vec<u8>,
        use_: ImageUse,
        measured: ImageMeasure,
        limit: ImageMeasure,
    ) {
        let file = file.to_string();
        let why = fitted(&file, all, use_).unwrap_err();
        let wanted = PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        };
        assert_eq!(why, wanted);
    }

    #[test]
    fn an_animated_one_too_large_is_refused_with_its_limit() {
        for (use_, side, most) in [
            (ImageUse::ButtonImage, 1024u16, MIB),
            (ImageUse::Icon, 256, 256 * KIB),
        ] {
            let limit = pixels(side.into(), side.into());
            let whole = gif(side, side, 2);
            let kept = fits("a.gif", &whole, use_);
            assert_kept(&kept, &whole, "one that fits");
            assert!(kept.animated, "it is said that it moves");
            for (width, height) in [(side + 1, 10), (10, side + 1)] {
                let measured = pixels(width.into(), height.into());
                assert_too_large("a.gif", gif(width, height, 2), use_, measured, limit);
            }
            let whole = png_of(most, true);
            assert_kept(&fits("a.png", &whole, use_), &whole, "one that fits");
            let over = png_of(most + 1, true);
            assert_too_large("a.png", over, use_, bytes(most + 1), bytes(most));
        }
        // An animated WebP, by its flag.
        let moving = webp(&[(b"VP8X", vp8x(0b10, 1025, 10))]);
        let limit = pixels(1024, 1024);
        assert_too_large(
            "a.webp",
            moving,
            ImageUse::ButtonImage,
            pixels(1025, 10),
            limit,
        );
    }

    /// Behind the panel there is room for more than on a button: up to 2048 × 2048 and 4 MiB, and not one more.
    #[test]
    fn a_background_that_moves_or_is_an_svg_has_its_own_limit() {
        let use_ = ImageUse::Background;
        let limit = pixels(2048, 2048);
        for (file, whole) in [
            ("a.gif", gif(2048, 2048, 2)),
            ("a.png", png_of(4 * MIB, true)),
            ("a.webp", webp(&[(b"VP8X", vp8x(0b10, 2048, 2048))])),
            ("a.svg", svg(2048, 2048, 0)),
            ("a.svg", svg(10, 10, 4 * MIB - svg(10, 10, 0).len())),
        ] {
            assert_kept(&fits(file, &whole, use_), &whole, file);
        }
        for (width, height) in [(2049u16, 10), (10, 2049)] {
            let measured = || pixels(width.into(), height.into());
            assert_too_large("a.gif", gif(width, height, 2), use_, measured(), limit);
            let moving = webp(&[(b"VP8X", vp8x(0b10, width.into(), height.into()))]);
            assert_too_large("a.webp", moving, use_, measured(), limit);
            let drawn = svg(width.into(), height.into(), 0);
            assert_too_large("a.svg", drawn, use_, measured(), limit);
        }
        let most = bytes(4 * MIB);
        let over = png_of(4 * MIB + 1, true);
        assert_too_large("a.png", over, use_, bytes(4 * MIB + 1), most);
        let over = svg(10, 10, 4 * MIB + 1 - svg(10, 10, 0).len());
        assert_too_large("a.svg", over, use_, bytes(4 * MIB + 1), most);
    }

    #[test]
    fn a_background_is_made_smaller_to_its_own_limit() {
        let use_ = ImageUse::Background;
        // What a button would not take is kept as it is, up to the last pixel.
        for (width, height) in [(2048, 2048), (1500, 1000), (2048, 1)] {
            let whole = as_jpeg(&scene(width, height), None);
            assert_kept(&fits("a.jpg", &whole, use_), &whole, "one that fits");
        }
        for (width, height, is) in [
            (2049, 2049, (2048, 2048)),
            (2049, 1025, (2048, 1024)),
            (4096, 2048, (2048, 1024)),
            (1500, 3000, (1024, 2048)),
        ] {
            let large = as_jpeg(&scene(width, height), None);
            let small = fits("a.jpg", &large, use_);
            assert_eq!((small.width, small.height), is, "{width}x{height}");
            assert_eq!(small.was, Some((width, height)));
            assert!(is_the_scene(&small.bytes), "{width}x{height}");
        }
        // One that only weighs too much too, and one of a byte less is not touched.
        let whole = png_of(4 * MIB, false);
        assert_kept(&fits("a.png", &whole, use_), &whole, "one that fits");
        let small = fits("a.png", &png_of(4 * MIB + 1, false), use_);
        assert!(small.bytes.len() <= 4 * MIB);
        let weighed = u64::try_from(4 * MIB + 1).unwrap();
        assert_eq!((small.was, small.weighed), (None, Some(weighed)));
    }

    #[test]
    fn an_svg_too_large_is_refused_with_its_limit() {
        let use_ = ImageUse::ButtonImage;
        let limit = pixels(1024, 1024);
        for (width, height) in [(1025, 10), (10, 1025)] {
            let measured = pixels(width, height);
            assert_too_large("a.svg", svg(width, height, 0), use_, measured, limit);
        }
        let whole = svg(10, 10, MIB - svg(10, 10, 0).len());
        assert_kept(&fits("a.svg", &whole, use_), &whole, "one that fits");
        let over = svg(10, 10, MIB + 1 - svg(10, 10, 0).len());
        assert_too_large("a.svg", over, use_, bytes(MIB + 1), bytes(MIB));
        let icon = pixels(256, 256);
        assert_too_large(
            "a.svg",
            svg(257, 1, 0),
            ImageUse::Icon,
            pixels(257, 1),
            icon,
        );
    }

    /// These have a header and no pixel: whoever tried to read them would say
    /// something else, or ask for gigabytes first.
    #[test]
    fn a_huge_header_is_refused_before_reading_it() {
        let only_header = |width, height| png_from(&[ihdr(width, height), chunk(b"IEND", &[])]);
        let use_ = ImageUse::ButtonImage;
        for (width, height) in [
            (10_000, 5_001),
            (50_000_001, 1),
            // More than there are in 32 bits.
            (65_536, 65_537),
        ] {
            let wanted = PictureProblem::TooManyPixels {
                file: "a.png".into(),
                width,
                height,
                max: 50_000_000,
            };
            let why = fitted("a.png", only_header(width, height), use_);
            assert_eq!(why, Err(wanted), "{width}x{height}");
        }
        let wanted = PictureProblem::TooManyPixels {
            file: "a.jpg".into(),
            width: 60_000,
            height: 1_000,
            max: MOST_PIXELS,
        };
        let why = fitted("a.jpg", jpeg(0xC0, 8, 60_000, 1_000), use_);
        assert_eq!(why, Err(wanted));
        // With as many as there can be it is read, and there is nothing in it.
        let why = fitted("a.png", only_header(10_000, 5_000), use_).unwrap_err();
        assert!(matches!(why, PictureProblem::Broken { .. }), "{why:?}");
    }

    /// A folder of its own for a test.
    fn temp_root(test: &str) -> PathBuf {
        let name = format!("plinth-image-import-{}-{test}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_file_too_heavy_is_not_read_whole() {
        let root = temp_root("heavy");
        let path = root.join("heavy.png");
        let file = std::fs::File::create(&path).unwrap();
        let too_heavy = Err(PictureProblem::TooHeavy {
            file: "heavy.png".into(),
            max: 32 * 1024 * 1024,
        });
        file.set_len(MOST_READ + 1).unwrap();
        assert_eq!(picked(&path, ImageUse::ButtonImage), too_heavy);
        // A terabyte that takes no room: there would be no end to it.
        #[cfg(unix)]
        {
            file.set_len(1 << 40).unwrap();
            assert_eq!(picked(&path, ImageUse::ButtonImage), too_heavy);
        }
        // As large as it can be it is read, and it is nothing.
        file.set_len(MOST_READ).unwrap();
        let nothing = Err(PictureProblem::NotAPicture {
            file: "heavy.png".into(),
        });
        assert_eq!(picked(&path, ImageUse::ButtonImage), nothing);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_file_of_the_user_is_only_read() {
        let root = temp_root("only-read");
        let path = root.join("My photo.jpg");
        let photo = as_jpeg(&scene(1500, 1000), None);
        std::fs::write(&path, &photo).unwrap();
        let picture = picked(&path, ImageUse::ButtonImage).unwrap();
        assert_eq!(picture.was, Some((1500, 1000)));
        assert!(std::fs::read(&path).unwrap() == photo, "it was changed");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_file(&path).unwrap();
        let why = picked(&path, ImageUse::ButtonImage).unwrap_err();
        let PictureProblem::Unreadable { file, detail } = why else {
            panic!("{why:?}");
        };
        assert_eq!(file, "My photo.jpg");
        assert!(!detail.is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn another_format_is_told_as_such() {
        let heic = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic\0\0\0\0";
        let avif = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf";
        for (file, bytes) in [
            ("photo.heic", &heic[..]),
            // By what it is, and not by what it is called.
            ("photo.jpg", &heic[..]),
            ("photo.avif", &avif[..]),
            ("photo.bmp", b"BM\x46\0\0\0\0\0\0\0\x36\0\0\0"),
            ("notes.txt", b"nothing to see"),
            ("empty.png", b""),
        ] {
            let file = file.to_string();
            let why = fitted(&file, bytes.to_vec(), ImageUse::ButtonImage);
            assert_eq!(why, Err(PictureProblem::NotAPicture { file }));
        }
    }

    #[test]
    fn a_broken_one_is_told_as_such() {
        let broken = |file: &str, bytes: Vec<u8>| {
            let why = fitted(file, bytes, ImageUse::ButtonImage).map(|_| "it is put");
            let Err(PictureProblem::Broken { file: said, reason }) = why else {
                panic!("{file}: {why:?}");
            };
            assert_eq!(said, file);
            reason
        };
        assert_eq!(
            broken("a.png", png(10, 10)[..20].to_vec()),
            UnsupportedImage::Truncated
        );
        assert_eq!(broken("a.gif", gif(0, 5, 1)), UnsupportedImage::ZeroSize);
        // Its header is whole and it is too large, so it has to be read: there is
        // nothing after it, or it ends half way.
        broken("a.jpg", jpeg(0xC0, 8, 1500, 1000));
        let photo = as_opaque_png(&scene(1500, 1000));
        broken("a.png", photo[..photo.len() / 2].to_vec());
    }

    /// Nothing is missing in these: they are read to their end, and what is in them is
    /// no image. That they are incomplete would send the user to look for another copy.
    #[test]
    fn one_that_is_whole_and_cannot_be_read_is_not_said_to_be_incomplete() {
        let nonsense = png_from(&[
            ihdr(10, 10),
            chunk(b"IDAT", b"nothing that can be read"),
            chunk(b"IEND", &[]),
        ]);
        let large = png_from(&[
            ihdr(1500, 1000),
            chunk(b"IDAT", b"nothing that can be read"),
            chunk(b"IEND", &[]),
        ]);
        for (file, bytes) in [
            ("a.png", nonsense),
            ("large.png", large),
            ("two sizes.jpg", of_two_sizes(0xD0, 100, 100)),
        ] {
            let why = fitted(file, bytes, ImageUse::ButtonImage).map(|_| "it is put");
            let Err(PictureProblem::Broken { file: said, reason }) = why else {
                panic!("{file}: {why:?}");
            };
            assert_eq!(said, file);
            assert_ne!(reason, UnsupportedImage::Truncated, "{file}");
        }
    }

    /// The end of the file is what was missed.
    #[test]
    fn one_whose_file_ends_half_way_is_said_to_be_incomplete() {
        for (width, height) in [(200, 100), (1500, 1000)] {
            let photo = as_opaque_png(&scene(width, height));
            let half = photo[..photo.len() / 2].to_vec();
            let why = fitted("a.png", half, ImageUse::ButtonImage).map(|_| "it is put");
            assert_eq!(
                why,
                Err(PictureProblem::Broken {
                    file: "a.png".into(),
                    reason: UnsupportedImage::Truncated,
                })
            );
        }
    }

    /// `png` with its pixels in chunks of `each` bytes, as most programs write a large one.
    fn in_pieces(png: &[u8], each: usize) -> Vec<u8> {
        // The signature and the header, and then one chunk with all the pixels.
        let (head, rest) = png.split_at(33);
        assert_eq!(&rest[4..8], b"IDAT");
        let len = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
        let mut all = head.to_vec();
        for piece in rest[8..8 + len].chunks(each) {
            all.extend(chunk(b"IDAT", piece));
        }
        all.extend(chunk(b"IEND", &[]));
        all
    }

    /// The header is whole in all of these, so only who reads the pixels finds that there are no more.
    #[test]
    fn one_cut_after_its_header_is_said_to_be_incomplete() {
        let mut wrong = Vec::new();
        for (width, height) in [(200, 100), (1500, 1000)] {
            let image = scene(width, height);
            let png = in_pieces(&as_opaque_png(&image), 100);
            assert!(fitted("whole.png", png.clone(), ImageUse::ButtonImage).is_ok());
            let jpeg = as_jpeg(&image, None);
            let pieces = png.windows(4).filter(|four| four == b"IDAT").count();
            assert!(pieces > 3, "{pieces}");
            // What a photo says of its colours goes between its size and its pixels. Cut further on, the
            // reader takes what there is.
            let scan = jpeg.windows(2).position(|two| two == [0xFF, 0xDA]).unwrap();
            // Each piece takes 12 bytes more than its pixels.
            let between = 33 + 2 * 112;
            for (what, file, bytes) in [
                ("in a piece", "a.png", &png[..between + 50]),
                ("between two", "a.png", &png[..between]),
                ("without its end", "a.png", &png[..png.len() - 12]),
                ("before its pixels", "a.jpg", &jpeg[..scan]),
            ] {
                let why = fitted(file, bytes.to_vec(), ImageUse::ButtonImage).map(|_| "it is put");
                let incomplete = PictureProblem::Broken {
                    file: file.into(),
                    reason: UnsupportedImage::Truncated,
                };
                if why != Err(incomplete) {
                    wrong.push(format!("{width} × {height}, {file} {what}: {why:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_webp_called_jpg_is_taken() {
        let bytes = as_still(10, ImageFormat::WebP);
        let picture = fits("photo.jpg", &bytes, ImageUse::ButtonImage);
        assert_eq!(picture.kind, ImageKind::Webp);
        assert_kept(&picture, &bytes, "it");
        assert_eq!(file_name("photo.jpg", ImageKind::Webp), "photo.webp");
        let done = resolve(&draft(image(1)), &TemplateAssets::None, &all([picture])).unwrap();
        assert_eq!(done.names[&1].as_str(), "images/photo.webp");
    }

    /// Checks that `name`, for `kind`, is one an image of a template can have.
    fn is_one(name: &str, kind: ImageKind) {
        let path = ImagePath::parse(&format!("images/{name}"));
        let path = path.unwrap_or_else(|why| panic!("`{name}`: {why}"));
        assert_eq!(path.parts().count(), 2, "`{name}` is in a folder");
        assert_eq!(path.kind(), kind, "`{name}`");
    }

    #[test]
    fn an_odd_name_is_cleaned() {
        assert_eq!(file_name("fire.png", ImageKind::Png), "fire.png");
        assert_eq!(file_name("Fire_2-b.gif", ImageKind::Gif), "Fire_2-b.gif");
        // By what it is now: a photo made smaller is another thing.
        assert_eq!(file_name("fire.png", ImageKind::Svg), "fire.svg");
        for nothing in ["日本.png", "", ".png", "¿¡.png", "...", "Привет.PNG"] {
            assert_eq!(
                file_name(nothing, ImageKind::Png),
                "image.png",
                "`{nothing}`"
            );
        }
        let long = format!("{}.png", "a".repeat(200));
        for odd in [
            "Mi foto (1).PNG",
            "Ñandú.png",
            "a..b.png",
            "..\\..\\evil.png",
            "../../evil.png",
            "C:evil.png",
            ".hidden.png",
            "-dash.png",
            "ends with a dot..png",
            "photo.tar.png",
            "photo",
            "line\nbreak.png",
            long.as_str(),
        ] {
            for kind in [
                ImageKind::Png,
                ImageKind::Webp,
                ImageKind::Jpeg,
                ImageKind::Gif,
                ImageKind::Svg,
            ] {
                is_one(&file_name(odd, kind), kind);
            }
        }
        let kept = file_name("Mi foto (1).PNG", ImageKind::Png);
        for part in ["Mi", "foto", "1"] {
            assert!(kept.contains(part), "`{kept}` loses `{part}`");
        }
    }

    #[test]
    fn a_name_windows_keeps_is_not_used() {
        for reserved in [
            "con", "CON", "prn", "aux.tar", "nul", "com1", "COM9", "lpt1",
        ] {
            for kind in [ImageKind::Png, ImageKind::Jpeg] {
                is_one(&file_name(&format!("{reserved}.png"), kind), kind);
            }
        }
        // One that only starts so is a name like the others.
        assert_eq!(file_name("console.png", ImageKind::Png), "console.png");
    }

    // --- The names of those of a draft ---

    fn image(id: u64) -> Look {
        Look {
            image: Some(Picture::New(id)),
            ..Look::default()
        }
    }

    fn icon(id: u64) -> Look {
        Look {
            icon: Some(Picture::New(id)),
            ..Look::default()
        }
    }

    fn button(id: usize, look: Look) -> EditButton {
        EditButton {
            id: format!("button_{id}"),
            place: Place::Sidebar,
            cell: Cell {
                row: id.try_into().unwrap(),
                col: 0,
                row_span: 1,
                col_span: 1,
            },
            label: "Fire".into(),
            label_language: None,
            tap: Some(EditAction::Keys(vec!["f".into()])),
            long_press: None,
            double_tap: None,
            faces: Vec::new(),
            shows: false,
            reads: None,
            own_pace: false,
            widget: None,
            look,
            copy_of: None,
            keys_language: None,
            changes_every_language: false,
            apart: Vec::new(),
            on_panel: OnPanel::Shown,
        }
    }

    fn with_looks(looks: impl IntoIterator<Item = Look>) -> EditTemplate {
        let buttons = looks.into_iter().enumerate();
        EditTemplate {
            pages: Vec::<EditPage>::new(),
            folders: Vec::new(),
            buttons: buttons.map(|(n, look)| button(n, look)).collect(),
            theme: EditTheme::default(),
            background: None,
            panel_background: None,
            long_press_ms: 400,
            double_tap_ms: 300,
            widget_looks: BTreeMap::new(),
        }
    }

    fn draft(look: Look) -> EditTemplate {
        with_looks([look])
    }

    /// The picture `name`, told apart from others by `what`.
    fn picture(name: &str, what: &str) -> NewPicture {
        NewPicture {
            name: name.into(),
            kind: ImageKind::Svg,
            width: 8,
            height: 8,
            animated: false,
            was: None,
            weighed: None,
            bytes: format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><!--{what}--></svg>"#)
                .into_bytes()
                .into(),
        }
    }

    /// `pictures` by their number, from 1.
    fn all(pictures: impl IntoIterator<Item = NewPicture>) -> BTreeMap<u64, Arc<NewPicture>> {
        (1..).zip(pictures.into_iter().map(Arc::new)).collect()
    }

    /// A template folder with `files` in its `images`.
    fn folder_with(test: &str, files: &[(&str, &[u8])]) -> (PathBuf, TemplateAssets) {
        let root = temp_root(test);
        std::fs::create_dir_all(root.join("images")).unwrap();
        for (name, bytes) in files {
            std::fs::write(root.join("images").join(name), bytes).unwrap();
        }
        (root.clone(), TemplateAssets::Folder(root))
    }

    #[test]
    fn the_same_picture_is_kept_once() {
        let one = picture("fire.svg", "one");
        let looks = [image(1), icon(1), image(1)];
        let done = resolve(
            &with_looks(looks),
            &TemplateAssets::None,
            &all([one.clone()]),
        );
        let done = done.unwrap();
        let path = ImagePath::parse("images/fire.svg").unwrap();
        assert_eq!(
            done.files,
            BTreeMap::from([(path.clone(), one.bytes.clone())])
        );
        assert_eq!(done.names, BTreeMap::from([(1, path.clone())]));
        let file = Some(Picture::File("images/fire.svg".into()));
        let looks: Vec<_> = done.template.buttons.iter().map(|b| &b.look).collect();
        assert_eq!((&looks[0].image, &looks[0].icon), (&file, &None));
        assert_eq!((&looks[1].image, &looks[1].icon), (&None, &file));
        assert_eq!((&looks[2].image, &looks[2].icon), (&file, &None));

        // Two that are the same with the same name, too.
        let twins = all([one.clone(), one.clone()]);
        let done = resolve(
            &with_looks([image(1), image(2)]),
            &TemplateAssets::None,
            &twins,
        );
        let done = done.unwrap();
        assert_eq!(done.files.len(), 1);
        assert_eq!(done.names[&1], done.names[&2]);

        // One the folder has already is not written again, whatever number it has there.
        let other = picture("fire.svg", "other");
        for files in [
            &[("fire.svg", &one.bytes[..])][..],
            &[
                ("fire.svg", &other.bytes[..]),
                ("fire-2.svg", &one.bytes[..]),
            ],
        ] {
            let (root, assets) = folder_with("once", files);
            let done = resolve(&draft(image(1)), &assets, &all([one.clone()])).unwrap();
            assert_eq!(done.files, BTreeMap::new());
            let there = files.last().unwrap().0;
            assert_eq!(done.names[&1].as_str(), format!("images/{there}"));
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn another_file_with_that_name_stays() {
        let (one, two, three) = (
            picture("fire.svg", "one"),
            picture("fire.svg", "two"),
            picture("fire.svg", "three"),
        );
        for (files, name) in [
            (&[("fire.svg", &two.bytes[..])][..], "images/fire-2.svg"),
            (
                &[
                    ("fire.svg", &two.bytes[..]),
                    ("fire-2.svg", &three.bytes[..]),
                ],
                "images/fire-3.svg",
            ),
            // One no template could use, longer than it is read.
            (&[("fire.svg", &[b'a'; 5 * MIB][..])], "images/fire-2.svg"),
        ] {
            let (root, assets) = folder_with("stays", files);
            let done = resolve(&draft(image(1)), &assets, &all([one.clone()])).unwrap();
            assert_eq!(done.names[&1].as_str(), name);
            assert_eq!(done.files.keys().collect::<Vec<_>>(), [&done.names[&1]]);
            for (name, bytes) in files {
                assert!(std::fs::read(root.join("images").join(name)).unwrap() == *bytes);
            }
            let _ = std::fs::remove_dir_all(root);
        }
        // Where it matters, `Fire.svg` and `fire.svg` are the same file.
        let (root, assets) = folder_with("case", &[("Fire.svg", &two.bytes)]);
        let done = resolve(&draft(image(1)), &assets, &all([one.clone()])).unwrap();
        assert_eq!(done.names[&1].as_str(), "images/fire-2.svg");
        let _ = std::fs::remove_dir_all(root);
        // A folder called so is as good as a file.
        let (root, assets) = folder_with("folder", &[]);
        std::fs::create_dir_all(root.join("images/fire.svg")).unwrap();
        let done = resolve(&draft(image(1)), &assets, &all([one.clone()])).unwrap();
        assert_eq!(done.names[&1].as_str(), "images/fire-2.svg");
        let _ = std::fs::remove_dir_all(root);

        // Among those that are new, each has its own.
        let upper = picture("FIRE.svg", "four");
        let looks = with_looks([image(1), image(2), image(3)]);
        let pictures = all([one.clone(), two.clone(), upper.clone()]);
        let done = resolve(&looks, &TemplateAssets::None, &pictures).unwrap();
        let names: std::collections::BTreeSet<String> = done
            .names
            .values()
            .map(|path| path.as_str().to_lowercase())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
        for (id, bytes) in [(1, &one.bytes), (2, &two.bytes), (3, &upper.bytes)] {
            assert_eq!(&done.files[&done.names[&id]], bytes, "{id}");
        }
        // As long as a name can be, there is still room for its number.
        let long = picture(&format!("{}.svg", "a".repeat(60)), "long");
        let other = picture(&long.name, "other");
        let (root, assets) = folder_with("long", &[(&long.name, &other.bytes)]);
        let done = resolve(&draft(image(1)), &assets, &all([long.clone()])).unwrap();
        assert_ne!(done.names[&1].as_str(), format!("images/{}", long.name));
        assert_eq!(done.files[&done.names[&1]], long.bytes);
        let _ = std::fs::remove_dir_all(root);
    }

    /// One for a widget goes in its folder, and a button that has it too takes it from there. One for two
    /// widgets is in both: neither can name what is in the folder of the other.
    #[test]
    fn a_picture_of_a_widget_goes_in_its_folder() {
        let one = picture("fire.svg", "one");
        let mut looks = draft(image(1));
        for name in ["my-clock", "performance-meter"] {
            let parts = [(word("glass"), EditPart::Image(Picture::New(1)))];
            let all = [(word("radar"), parts.into())];
            let name = WidgetName::new(name).unwrap();
            looks.widget_looks.insert(name, all.into());
        }
        let done = resolve(&looks, &TemplateAssets::None, &all([one.clone()])).unwrap();
        let paths: Vec<&str> = done.files.keys().map(ImagePath::as_str).collect();
        let own = [
            "widgets/my-clock/fire.svg",
            "widgets/performance-meter/fire.svg",
        ];
        assert_eq!(paths, own);
        assert_eq!(done.names[&1].as_str(), own[0]);
        for (looks, path) in done.template.widget_looks.values().zip(own) {
            let wanted = EditPart::Image(Picture::File(path.into()));
            assert_eq!(looks[&word("radar")][&word("glass")], wanted);
        }
        let of_button = done.template.buttons[0].look.image.clone();
        assert_eq!(of_button, Some(Picture::File(own[0].into())));
    }

    #[test]
    fn an_own_picture_is_an_icon_too() {
        let large = as_opaque_png(&scene(512, 512));
        let small = fits("fire.png", &large, ImageUse::Icon);
        assert_eq!((small.width, small.height), (256, 256));

        // On the button and in one of its states, and the rest of the look stays.
        let mut from = draft(Look {
            tone: Some("danger".into()),
            image: Some(Picture::File("img/old.png".into())),
            ..icon(1)
        });
        let named = Some(Picture::Named("lucide:map".into()));
        for look in [icon(1), image(2), Look::default()] {
            from.buttons[0].faces.push(EditFace {
                value: "on".into(),
                label: None,
                label_language: None,
                tap: None,
                look,
            });
        }
        from.buttons[0].faces[2].look.icon.clone_from(&named);
        let pictures = all([small, picture("water.svg", "water")]);
        let done = resolve(&from, &TemplateAssets::None, &pictures).unwrap();
        let file = |id: u64| Some(Picture::File(done.names[&id].as_str().into()));
        let mut wanted = from.clone();
        wanted.buttons[0].look.icon = file(1);
        wanted.buttons[0].faces[0].look.icon = file(1);
        wanted.buttons[0].faces[1].look.image = file(2);
        assert_eq!(done.template, wanted);
        assert_eq!(done.files.len(), 2);
    }

    /// A draft with `pictures` behind the whole panel, behind every page, and behind a page of the root and one of a
    /// folder.
    fn backed(pictures: [Option<Picture>; 4]) -> EditTemplate {
        let [panel, every, root, inside] = pictures;
        let page = |folder: Option<&str>, background| EditPage {
            place: Place::Page {
                folder: folder.map(str::to_string),
                page: "main".into(),
            },
            name: None,
            name_language: None,
            rows: 1,
            cols: 1,
            min_rows: 0,
            min_cols: 0,
            background,
        };
        EditTemplate {
            pages: vec![page(None, root), page(Some("tools"), inside)],
            background: every,
            panel_background: panel,
            ..draft(Look::default())
        }
    }

    #[test]
    fn a_background_is_resolved_as_a_button_is() {
        let new = |id| Some(Picture::New(id));
        let file = |path: &str| Some(Picture::File(path.into()));
        let pictures = || all([picture("fire.svg", "one"), picture("fire.svg", "two")]);
        // At each place alone, and nothing of the others changes.
        for at in 0..4 {
            let mut from = [None, None, None, None];
            from[at] = new(1);
            let mut wanted = [None, None, None, None];
            wanted[at] = file("images/fire.svg");
            let done = resolve(&backed(from), &TemplateAssets::None, &pictures()).unwrap();
            assert_eq!(done.template, backed(wanted), "at {at}");
            assert_eq!(done.names.keys().collect::<Vec<_>>(), [&1], "at {at}");
            assert_eq!(done.files.len(), 1, "at {at}");
        }
        // At all of them, with one that is a file already and the same one on a button: each picture is one file.
        let mut from = backed([new(1), new(2), file("img/old.png"), new(1)]);
        from.buttons[0].look.image = new(1);
        let done = resolve(&from, &TemplateAssets::None, &pictures()).unwrap();
        let (one, two) = (file("images/fire.svg"), file("images/fire-2.svg"));
        let names = [&done.names[&1], &done.names[&2]].map(|path| file(path.as_str()));
        assert!(
            names == [one.clone(), two.clone()] || names == [two, one],
            "{names:?}"
        );
        let [one, two] = names;
        let mut wanted = backed([one.clone(), two, file("img/old.png"), one.clone()]);
        wanted.buttons[0].look.image = one;
        assert_eq!(done.template, wanted);
        assert_eq!(done.files.len(), 2);

        // One the folder has already is not written again, and another one with its name stays.
        let (same, other) = (picture("fire.svg", "one"), picture("fire.svg", "other"));
        for (there, name, files) in [
            (&same, "images/fire.svg", 0),
            (&other, "images/fire-2.svg", 1),
        ] {
            let (root, assets) = folder_with("background", &[("fire.svg", &there.bytes)]);
            let done = resolve(&backed([None, new(1), None, None]), &assets, &pictures());
            let done = done.unwrap();
            assert_eq!(done.template, backed([None, file(name), None, None]));
            assert_eq!(done.files.len(), files);
            assert_eq!(
                std::fs::read(root.join("images/fire.svg")).unwrap(),
                *there.bytes
            );
            let _ = std::fs::remove_dir_all(root);
        }
        // One nobody has any more.
        let gone = resolve(
            &backed([None, None, None, new(9)]),
            &TemplateAssets::None,
            &pictures(),
        );
        assert_eq!(gone, Err(EditError::OriginalGone));
    }

    /// The same photo behind the panel and on a button is two files, each as large as its use takes; one that fits both
    /// is one.
    #[test]
    fn each_use_of_a_picture_has_its_own_limit() {
        for (side, files) in [
            (3000, [2048, 1024]),
            (1500, [1500, 1024]),
            (1000, [1000, 1000]),
        ] {
            let photo = as_jpeg(&scene(side, side), None);
            let behind = fits("photo.jpg", &photo, ImageUse::Background);
            let on_it = fits("photo.jpg", &photo, ImageUse::ButtonImage);
            assert_eq!([behind.width, on_it.width], files);
            let is_same = behind.bytes == on_it.bytes;
            assert_eq!(is_same, side == 1000);
            let mut from = backed([Some(Picture::New(1)), None, None, None]);
            from.buttons[0].look.image = Some(Picture::New(2));
            let pictures = all([behind.clone(), on_it.clone()]);
            let done = resolve(&from, &TemplateAssets::None, &pictures).unwrap();
            assert_eq!(done.files.len(), if is_same { 1 } else { 2 }, "{side}");
            for (id, picture) in [(1, &behind), (2, &on_it)] {
                assert!(
                    done.files[&done.names[&id]] == picture.bytes,
                    "{side}: {id}"
                );
            }
        }
    }

    #[test]
    fn only_what_the_draft_has_is_written() {
        let pictures = all([picture("fire.svg", "one"), picture("water.svg", "two")]);
        // One that was chosen and is not on any button any more.
        let done = resolve(&draft(image(2)), &TemplateAssets::None, &pictures).unwrap();
        assert_eq!(done.names.keys().collect::<Vec<_>>(), [&2]);
        assert_eq!(done.files.len(), 1);
        // Without any, the draft is what it was.
        let plain = draft(Look::default());
        let done = resolve(&plain, &TemplateAssets::None, &pictures).unwrap();
        assert_eq!(done.template, plain);
        assert!(done.files.is_empty() && done.names.is_empty());
        // One nobody has any more.
        let gone = resolve(&draft(image(9)), &TemplateAssets::None, &pictures);
        assert_eq!(gone, Err(EditError::OriginalGone));
    }
}
