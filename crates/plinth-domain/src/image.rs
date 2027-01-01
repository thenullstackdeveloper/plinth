//! Images a template brings in its folder: where they are (`ImagePath`), what
//! they are (`ImageKind`), what they are used for (`ImageUse`) and the bytes
//! the loader read (`ImageAsset`). The domain never reads a file: it only
//! decides, from what the loader tells it (`ImageFacts`), which paths and
//! images a template may use (`ImagePolicy`). An `icon` may instead name one
//! of the icons Plinth brings (`NamedIcon`, `lucide:map`), which the loader
//! takes from its library: an `ImageAsset` says where it came from
//! (`ImageOrigin`).

use std::fmt;
use std::sync::Arc;

use crate::error::{InvalidCode, TemplateInvalid};
use crate::widget::WidgetName;

/// The image formats a template may use, still or animated: four raster
/// formats and SVG, which the window only ever paints as an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageKind {
    Png,
    Webp,
    Jpeg,
    Gif,
    Svg,
}

impl ImageKind {
    /// The lower-case name, as in the file extension (`jpeg` for both
    /// `.jpg` and `.jpeg`).
    pub fn name(self) -> &'static str {
        match self {
            ImageKind::Png => "png",
            ImageKind::Webp => "webp",
            ImageKind::Jpeg => "jpeg",
            ImageKind::Gif => "gif",
            ImageKind::Svg => "svg",
        }
    }
}

/// The longest path a template may write: four parts of 64 characters and
/// the three `/` between them.
const MAX_PARTS: usize = 4;
const MAX_PART_LEN: usize = 64;

/// Names Windows reserves for devices, whatever the extension.
const RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Why a text is not a path an image may have: see [`ImagePath`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathProblem {
    /// It has a `..`.
    Parent,
    /// It has more than 4 parts.
    TooManyParts,
    /// One of its parts is not `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`.
    BadPart,
    /// It does not end as the image files Plinth reads do.
    Extension,
    /// One of its parts is a device of Windows.
    Reserved,
}

impl fmt::Display for PathProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Parent => "`..` is not allowed",
            Self::TooManyParts => "it has more than 4 parts",
            Self::BadPart => "each part must start with a letter or a digit and hold only letters, digits, `.`, `_` and `-`, up to 64 characters",
            Self::Extension => "it must end in `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` or `.svg`, in lower case",
            Self::Reserved => "it uses a name Windows reserves for a device",
        })
    }
}

/// A path to an image, relative to the template's folder: 1 to 4 parts
/// separated by `/`, each starting with a letter or a digit and holding only
/// letters, digits, `.`, `_` and `-`, and ending in `.png`, `.webp`, `.jpg`,
/// `.jpeg`, `.gif` or `.svg`. It cannot climb out of the folder, name a drive or a
/// Windows device.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImagePath(String);

impl ImagePath {
    pub fn parse(raw: &str) -> Result<Self, TemplateInvalid> {
        let invalid = |reason: PathProblem| -> TemplateInvalid {
            InvalidCode::InvalidImagePath {
                path: raw.to_string(),
                reason,
            }
            .into()
        };
        if raw.contains("..") {
            return Err(invalid(PathProblem::Parent));
        }
        let parts: Vec<&str> = raw.split('/').collect();
        if parts.len() > MAX_PARTS {
            return Err(invalid(PathProblem::TooManyParts));
        }
        if !parts.iter().all(|part| is_part(part)) {
            return Err(invalid(PathProblem::BadPart));
        }
        if kind_of(parts[parts.len() - 1]).is_none() {
            return Err(invalid(PathProblem::Extension));
        }
        if parts.iter().any(|part| is_reserved(part)) {
            return Err(invalid(PathProblem::Reserved));
        }
        Ok(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// This path, of a picture a template gives to the widget `name`, from the
    /// template's folder: in `widgets/<name>/`, two parts more than it may
    /// write.
    pub fn in_widget(&self, name: &WidgetName) -> Self {
        Self(format!("widgets/{}/{}", name.as_str(), self.0))
    }

    /// The format the extension promises.
    pub fn kind(&self) -> ImageKind {
        kind_of(&self.0).unwrap_or(ImageKind::Png)
    }

    /// The parts between the `/`, in order.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }
}

/// The format a file name's extension promises, in lower case only.
fn kind_of(file: &str) -> Option<ImageKind> {
    let (_, extension) = file.rsplit_once('.')?;
    match extension {
        "png" => Some(ImageKind::Png),
        "webp" => Some(ImageKind::Webp),
        "jpg" | "jpeg" => Some(ImageKind::Jpeg),
        "gif" => Some(ImageKind::Gif),
        "svg" => Some(ImageKind::Svg),
        _ => None,
    }
}

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`.
fn is_part(part: &str) -> bool {
    let mut chars = part.chars();
    let starts_well = chars.next().is_some_and(|c| c.is_ascii_alphanumeric());
    starts_well
        && part.len() <= MAX_PART_LEN
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// A Windows device name, in any case, with or without an extension.
fn is_reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part);
    RESERVED.iter().any(|name| stem.eq_ignore_ascii_case(name))
}

/// What a template uses an image for. Each use has its own limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageUse {
    /// An image that fills the face of a button.
    ButtonImage,
    /// A small image next to a button's label, or alone.
    Icon,
    /// The background of a page.
    Background,
}

/// The largest image a use accepts, by its header and by its size on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageLimits {
    pub max_width: u32,
    pub max_height: u32,
    pub max_bytes: u64,
}

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;

impl ImageUse {
    pub fn limits(self) -> ImageLimits {
        let (side, max_bytes) = match self {
            ImageUse::Icon => (256, 256 * KIB),
            ImageUse::ButtonImage => (1024, MIB),
            ImageUse::Background => (2048, 4 * MIB),
        };
        ImageLimits {
            max_width: side,
            max_height: side,
            max_bytes,
        }
    }
}

impl std::fmt::Display for ImageUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ImageUse::ButtonImage => "a button image",
            ImageUse::Icon => "an icon",
            ImageUse::Background => "a background",
        })
    }
}

/// What the loader learned about an image file: the format and the size its
/// header declares, how many bytes it has, and whether it is animated. Only
/// facts: `ImagePolicy` decides whether a template may use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageFacts {
    pub kind: ImageKind,
    pub width: u32,
    pub height: u32,
    pub byte_len: u64,
    pub animated: bool,
}

/// Why an image file that starts like a format Plinth reads is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedImage {
    /// It ends before it should.
    Truncated,
    /// It has no width or no height.
    ZeroSize,
    /// A PNG that does not start with its header.
    PngFirstChunk,
    /// A WebP that does not start with an image or its header.
    WebpFirstChunk,
    /// A WebP that says another size than the file has.
    RiffSize,
    /// A lossy WebP whose frame needs another.
    NotAKeyFrame,
    /// A lossless WebP without its signature.
    NoVp8lSignature,
    /// A JPEG without the header its size is in.
    NoFrameHeader,
    /// A JPEG of a type a window may not paint.
    UnsupportedJpeg,
    /// A GIF with a block of no known type.
    UnknownBlock,
    /// An SVG that does not say it is one.
    NoSvgNamespace,
    /// Its header is right, and what comes after it is not an image.
    Undecodable,
}

impl fmt::Display for UnsupportedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Truncated => "truncated",
            Self::ZeroSize => "zero size",
            Self::PngFirstChunk => "the first chunk is not IHDR",
            Self::WebpFirstChunk => "the first chunk is not VP8, VP8L or VP8X",
            Self::RiffSize => "the RIFF size does not match the file",
            Self::NotAKeyFrame => "the VP8 frame is not a key frame",
            Self::NoVp8lSignature => "the VP8L signature is missing",
            Self::NoFrameHeader => "no frame header",
            Self::UnsupportedJpeg => "unsupported JPEG",
            Self::UnknownBlock => "unknown block",
            Self::NoSvgNamespace => "no SVG namespace",
            Self::Undecodable => "what is in it is no image, or it is damaged",
        })
    }
}

/// A size of an image: the one it has, or the most its use allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageMeasure {
    /// By its header.
    Pixels { width: u32, height: u32 },
    /// Of its file.
    Bytes(u64),
}

impl fmt::Display for ImageMeasure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pixels { width, height } => write!(f, "{width}x{height}"),
            Self::Bytes(bytes) => write!(f, "{bytes} bytes"),
        }
    }
}

/// Why `ImagePolicy` refuses an image, without the path or the use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageProblem {
    /// The file is not in the format its extension promises.
    FormatMismatch { expected: ImageKind },
    /// The file is larger than its use allows, by its header or by
    /// its size.
    TooLarge {
        measured: ImageMeasure,
        limit: ImageMeasure,
    },
}

impl ImageProblem {
    /// The problem as the code a template's message is written from.
    pub fn into_code(self, path: &ImagePath, use_: ImageUse) -> InvalidCode {
        let path = path.as_str().to_string();
        match self {
            ImageProblem::FormatMismatch { expected } => InvalidCode::ImageFormatMismatch {
                path,
                kind: expected,
            },
            ImageProblem::TooLarge { measured, limit } => InvalidCode::ImageTooLarge {
                path,
                use_,
                measured,
                limit,
            },
        }
    }
}

/// Which images a template may use, decided from their facts alone. An
/// animated image is used like a still one.
pub struct ImagePolicy;

impl ImagePolicy {
    /// Format against the path's extension, then dimensions, then bytes.
    pub fn check(path: &ImagePath, facts: &ImageFacts, use_: ImageUse) -> Result<(), ImageProblem> {
        let expected = path.kind();
        if facts.kind != expected {
            return Err(ImageProblem::FormatMismatch { expected });
        }
        let limits = use_.limits();
        if facts.width > limits.max_width || facts.height > limits.max_height {
            return Err(ImageProblem::TooLarge {
                measured: ImageMeasure::Pixels {
                    width: facts.width,
                    height: facts.height,
                },
                limit: ImageMeasure::Pixels {
                    width: limits.max_width,
                    height: limits.max_height,
                },
            });
        }
        if facts.byte_len > limits.max_bytes {
            return Err(ImageProblem::TooLarge {
                measured: ImageMeasure::Bytes(facts.byte_len),
                limit: ImageMeasure::Bytes(limits.max_bytes),
            });
        }
        Ok(())
    }
}

/// The collections of icons Plinth brings, which a template names in an
/// `icon` instead of a file of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IconSet {
    /// Lucide, written `lucide:<name>`.
    Lucide,
    /// game-icons.net, written `game:<folder>/<name>`.
    Game,
}

impl IconSet {
    /// The prefix a name of this collection starts with, before its `:`.
    pub fn prefix(self) -> &'static str {
        match self {
            IconSet::Lucide => "lucide",
            IconSet::Game => "game",
        }
    }
}

/// An icon of a collection Plinth brings, by its name: `lucide:map` or
/// `game:delapouite/backpack`. The name and the folder hold only lower-case
/// letters, digits and `-`. Whether Plinth has it is the library's to say.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NamedIcon {
    pub set: IconSet,
    /// The folder of a game-icons.net icon, its author; none for Lucide.
    pub folder: Option<String>,
    pub name: String,
}

/// Why a text that starts like an icon name is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconNameError {
    /// An empty part, another character than `a-z`, `0-9` and `-`, or more
    /// parts than its collection takes.
    Malformed,
    /// A game-icons.net icon written without its folder: `game:backpack`.
    NoFolder,
}

impl NamedIcon {
    /// `raw` as an icon name: `None` when it starts with neither `lucide:`
    /// nor `game:`, so it is a path; otherwise the icon or why it is not one.
    pub fn parse(raw: &str) -> Option<Result<NamedIcon, IconNameError>> {
        let (set, rest) = [IconSet::Lucide, IconSet::Game]
            .into_iter()
            .find_map(|set| Some((set, raw.strip_prefix(set.prefix())?.strip_prefix(':')?)))?;
        let parts: Vec<&str> = rest.split('/').collect();
        if !parts.iter().all(|part| is_icon_word(part)) {
            return Some(Err(IconNameError::Malformed));
        }
        Some(match (set, parts.as_slice()) {
            (IconSet::Lucide, [name]) => Ok(NamedIcon {
                set,
                folder: None,
                name: (*name).to_string(),
            }),
            (IconSet::Game, [folder, name]) => Ok(NamedIcon {
                set,
                folder: Some((*folder).to_string()),
                name: (*name).to_string(),
            }),
            (IconSet::Game, [_]) => Err(IconNameError::NoFolder),
            _ => Err(IconNameError::Malformed),
        })
    }
}

/// `^[a-z0-9-]+$`: a name or a folder of an icon.
fn is_icon_word(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl std::fmt::Display for NamedIcon {
    /// The name as a template writes it: `lucide:map`, `game:lorc/swords`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.set.prefix())?;
        f.write_str(":")?;
        if let Some(folder) = &self.folder {
            f.write_str(folder)?;
            f.write_str("/")?;
        }
        f.write_str(&self.name)
    }
}

/// Where an image of a template comes from: a file of its folder, or an icon
/// of the collections Plinth brings.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImageOrigin {
    File(ImagePath),
    Library(NamedIcon),
}

impl std::fmt::Display for ImageOrigin {
    /// The path or the name, as the template writes it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageOrigin::File(path) => f.write_str(path.as_str()),
            ImageOrigin::Library(icon) => icon.fmt(f),
        }
    }
}

/// An image the loader read from the template's folder or took from the
/// icons Plinth brings, and the policy accepted: a well-formed image of
/// `kind`, `width` × `height` pixels. Only data: whoever needs the bytes
/// encodes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAsset {
    pub origin: ImageOrigin,
    pub kind: ImageKind,
    pub width: u32,
    pub height: u32,
    pub animated: bool,
    pub bytes: Arc<[u8]>,
}

impl ImageAsset {
    /// What the policy decides this image by.
    pub fn facts(&self) -> ImageFacts {
        ImageFacts {
            kind: self.kind,
            width: self.width,
            height: self.height,
            byte_len: u64::try_from(self.bytes.len()).unwrap_or(u64::MAX),
            animated: self.animated,
        }
    }
}

/// An image of the template, by its index in `Template::images()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageRef(pub usize);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_path_accepts_a_relative_image_path() {
        for raw in [
            "x.png",
            "img/buttons/fire_ball-2.png",
            "a/b/c/d.webp",
            "1.png",
            "img/photo.jpg",
            "img/photo.jpeg",
            "img/spin.gif",
            "img/icons/glow.svg",
        ] {
            let path = ImagePath::parse(raw).unwrap_or_else(|e| panic!("`{raw}`: {e}"));
            assert_eq!(path.as_str(), raw);
        }
        assert_eq!(ImagePath::parse("x.png").unwrap().kind(), ImageKind::Png);
        assert_eq!(
            ImagePath::parse("a/x.webp").unwrap().kind(),
            ImageKind::Webp
        );
        for (raw, kind) in [
            ("x.jpg", ImageKind::Jpeg),
            ("x.jpeg", ImageKind::Jpeg),
            ("x.gif", ImageKind::Gif),
            ("x.svg", ImageKind::Svg),
        ] {
            assert_eq!(ImagePath::parse(raw).unwrap().kind(), kind, "`{raw}`");
        }
        let nested = ImagePath::parse("a/b/x.png").unwrap();
        let parts: Vec<&str> = nested.parts().collect();
        assert_eq!(parts, vec!["a", "b", "x.png"]);
    }

    #[test]
    fn image_path_rejects() {
        use PathProblem::{BadPart, Extension, Parent, Reserved, TooManyParts};
        let long = format!("{}.png", "a".repeat(61));
        for (raw, reason) in [
            ("../x.png", Parent),
            ("/x.png", BadPart),
            ("C:x.png", BadPart),
            ("a\\x.png", BadPart),
            ("x.PNG", Extension),
            ("x.JPG", Extension),
            ("x.bmp", Extension),
            ("x.SVG", Extension),
            ("x.svgz", Extension),
            ("x.jpe", Extension),
            ("a/b/c/d/e.png", TooManyParts),
            ("nul.png", Reserved),
            ("COM1.png", Reserved),
            ("", BadPart),
            (long.as_str(), BadPart),
        ] {
            assert_eq!(
                ImagePath::parse(raw),
                Err(InvalidCode::InvalidImagePath {
                    path: raw.to_string(),
                    reason,
                }
                .into()),
                "`{raw}`"
            );
        }
        assert_eq!(
            ImagePath::parse("../x.png").unwrap_err().to_string(),
            "`../x.png` is not a valid image path: `..` is not allowed"
        );
    }

    #[test]
    fn what_is_wrong_with_a_path_is_said_in_english() {
        for (reason, said) in [
            (PathProblem::Parent, "`..` is not allowed"),
            (PathProblem::TooManyParts, "it has more than 4 parts"),
            (
                PathProblem::BadPart,
                "each part must start with a letter or a digit and hold only letters, digits, \
                 `.`, `_` and `-`, up to 64 characters",
            ),
            (
                PathProblem::Extension,
                "it must end in `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` or `.svg`, in lower case",
            ),
            (
                PathProblem::Reserved,
                "it uses a name Windows reserves for a device",
            ),
        ] {
            assert_eq!(reason.to_string(), said);
        }
    }

    #[test]
    fn why_a_file_is_not_supported_is_said_in_english() {
        for (reason, said) in [
            (UnsupportedImage::Truncated, "truncated"),
            (UnsupportedImage::ZeroSize, "zero size"),
            (
                UnsupportedImage::PngFirstChunk,
                "the first chunk is not IHDR",
            ),
            (
                UnsupportedImage::WebpFirstChunk,
                "the first chunk is not VP8, VP8L or VP8X",
            ),
            (
                UnsupportedImage::RiffSize,
                "the RIFF size does not match the file",
            ),
            (
                UnsupportedImage::NotAKeyFrame,
                "the VP8 frame is not a key frame",
            ),
            (
                UnsupportedImage::NoVp8lSignature,
                "the VP8L signature is missing",
            ),
            (UnsupportedImage::NoFrameHeader, "no frame header"),
            (UnsupportedImage::UnsupportedJpeg, "unsupported JPEG"),
            (UnsupportedImage::UnknownBlock, "unknown block"),
            (UnsupportedImage::NoSvgNamespace, "no SVG namespace"),
            (
                UnsupportedImage::Undecodable,
                "what is in it is no image, or it is damaged",
            ),
        ] {
            assert_eq!(reason.to_string(), said);
        }
    }

    #[test]
    fn a_measure_is_said_with_its_unit() {
        assert_eq!(pixels(1025, 1024).to_string(), "1025x1024");
        assert_eq!(ImageMeasure::Bytes(262_145).to_string(), "262145 bytes");
    }

    fn pixels(width: u32, height: u32) -> ImageMeasure {
        ImageMeasure::Pixels { width, height }
    }

    fn path() -> ImagePath {
        ImagePath::parse("img/big.png").unwrap()
    }

    /// A still PNG of `width` × `height` pixels and `byte_len` bytes.
    fn facts(width: u32, height: u32, byte_len: u64) -> ImageFacts {
        ImageFacts {
            kind: ImageKind::Png,
            width,
            height,
            byte_len,
            animated: false,
        }
    }

    fn check(facts: ImageFacts) -> Result<(), ImageProblem> {
        ImagePolicy::check(&path(), &facts, ImageUse::ButtonImage)
    }

    #[test]
    fn the_policy_accepts_an_animated_image() {
        let mib = 1024 * 1024;
        let animated = |kind: ImageKind| ImageFacts {
            kind,
            animated: true,
            ..facts(1024, 1024, mib)
        };
        for (raw, kind) in [
            ("img/x.png", ImageKind::Png),
            ("img/x.webp", ImageKind::Webp),
            ("img/x.gif", ImageKind::Gif),
        ] {
            let path = ImagePath::parse(raw).unwrap();
            assert_eq!(
                ImagePolicy::check(&path, &animated(kind), ImageUse::ButtonImage),
                Ok(()),
                "`{raw}`"
            );
            // An animation is still held to the format and the limits.
            assert_eq!(
                ImagePolicy::check(
                    &path,
                    &ImageFacts {
                        width: 1025,
                        ..animated(kind)
                    },
                    ImageUse::ButtonImage
                ),
                Err(ImageProblem::TooLarge {
                    measured: pixels(1025, 1024),
                    limit: pixels(1024, 1024),
                }),
                "`{raw}` too wide"
            );
        }
        assert_eq!(
            ImagePolicy::check(
                &ImagePath::parse("img/x.png").unwrap(),
                &animated(ImageKind::Gif),
                ImageUse::ButtonImage
            ),
            Err(ImageProblem::FormatMismatch {
                expected: ImageKind::Png
            })
        );
    }

    #[test]
    fn a_gif_path_with_png_bytes_is_not_a_gif_file() {
        let gif = ImagePath::parse("x.gif").unwrap();
        let problem = ImagePolicy::check(&gif, &facts(1, 1, 10), ImageUse::Icon).unwrap_err();
        assert_eq!(
            problem,
            ImageProblem::FormatMismatch {
                expected: ImageKind::Gif
            }
        );
        assert_eq!(
            problem.into_code(&gif, ImageUse::Icon).to_string(),
            "`x.gif` is not a gif file"
        );
        let jpg = ImagePath::parse("x.jpg").unwrap();
        assert_eq!(
            ImagePolicy::check(&jpg, &facts(1, 1, 10), ImageUse::Icon)
                .unwrap_err()
                .into_code(&jpg, ImageUse::Icon)
                .to_string(),
            "`x.jpg` is not a jpeg file"
        );
    }

    #[test]
    fn an_svg_path_with_png_bytes_is_not_a_svg_file() {
        let svg = ImagePath::parse("x.svg").unwrap();
        let problem = ImagePolicy::check(&svg, &facts(1, 1, 10), ImageUse::Icon).unwrap_err();
        assert_eq!(
            problem,
            ImageProblem::FormatMismatch {
                expected: ImageKind::Svg
            }
        );
        assert_eq!(
            problem.into_code(&svg, ImageUse::Icon).to_string(),
            "`x.svg` is not a svg file"
        );
        // And an SVG named `.png` is not a PNG.
        let png = ImagePath::parse("x.png").unwrap();
        let svg_facts = ImageFacts {
            kind: ImageKind::Svg,
            ..facts(1, 1, 10)
        };
        assert_eq!(
            ImagePolicy::check(&png, &svg_facts, ImageUse::Icon),
            Err(ImageProblem::FormatMismatch {
                expected: ImageKind::Png
            })
        );
    }

    #[test]
    fn the_limits_of_each_use_hold_for_jpeg_gif_and_svg() {
        for (raw, kind) in [
            ("img/x.jpg", ImageKind::Jpeg),
            ("img/x.gif", ImageKind::Gif),
            ("img/x.svg", ImageKind::Svg),
        ] {
            let path = ImagePath::parse(raw).unwrap();
            for use_ in [ImageUse::Icon, ImageUse::ButtonImage, ImageUse::Background] {
                let limits = use_.limits();
                let at_limit = ImageFacts {
                    kind,
                    ..facts(limits.max_width, limits.max_height, limits.max_bytes)
                };
                assert_eq!(
                    ImagePolicy::check(&path, &at_limit, use_),
                    Ok(()),
                    "`{raw}` as {use_}"
                );
                for (case, over, measured) in [
                    (
                        "too wide",
                        ImageFacts {
                            width: limits.max_width + 1,
                            ..at_limit
                        },
                        pixels(limits.max_width + 1, limits.max_height),
                    ),
                    (
                        "too tall",
                        ImageFacts {
                            height: limits.max_height + 1,
                            ..at_limit
                        },
                        pixels(limits.max_width, limits.max_height + 1),
                    ),
                ] {
                    assert_eq!(
                        ImagePolicy::check(&path, &over, use_),
                        Err(ImageProblem::TooLarge {
                            measured,
                            limit: pixels(limits.max_width, limits.max_height),
                        }),
                        "`{raw}` as {use_}, {case}"
                    );
                }
                let heavy = ImageFacts {
                    byte_len: limits.max_bytes + 1,
                    ..at_limit
                };
                assert_eq!(
                    ImagePolicy::check(&path, &heavy, use_),
                    Err(ImageProblem::TooLarge {
                        measured: ImageMeasure::Bytes(limits.max_bytes + 1),
                        limit: ImageMeasure::Bytes(limits.max_bytes),
                    }),
                    "`{raw}` as {use_}, too heavy"
                );
            }
        }
    }

    #[test]
    fn the_policy_checks_the_format_before_the_size() {
        let mib = 1024 * 1024;
        let webp = ImageFacts {
            kind: ImageKind::Webp,
            ..facts(1, 1, 10)
        };
        let expected = Err(ImageProblem::FormatMismatch {
            expected: ImageKind::Png,
        });
        for (case, facts) in [
            ("alone", webp),
            (
                "and too wide",
                ImageFacts {
                    width: 1025,
                    ..webp
                },
            ),
            (
                "and too heavy",
                ImageFacts {
                    byte_len: mib + 1,
                    ..webp
                },
            ),
        ] {
            assert_eq!(check(facts), expected, "another format {case}");
        }
        // The format the path promises is the one expected.
        let as_webp = ImagePath::parse("img/big.webp").unwrap();
        assert_eq!(
            ImagePolicy::check(&as_webp, &facts(1, 1, 10), ImageUse::ButtonImage),
            Err(ImageProblem::FormatMismatch {
                expected: ImageKind::Webp
            })
        );
    }

    #[test]
    fn the_policy_checks_dimensions_before_bytes() {
        let mib = 1024 * 1024;
        assert_eq!(
            check(facts(1025, 2, mib + 1)),
            Err(ImageProblem::TooLarge {
                measured: pixels(1025, 2),
                limit: pixels(1024, 1024),
            })
        );
    }

    #[test]
    fn a_button_image_over_its_limits_is_rejected() {
        let mib = 1024 * 1024;
        let message = |facts: ImageFacts| {
            check(facts)
                .unwrap_err()
                .into_code(&path(), ImageUse::ButtonImage)
                .to_string()
        };
        assert_eq!(check(facts(1024, 1024, mib)), Ok(()));
        assert_eq!(
            message(facts(1025, 1, 10)),
            "`img/big.png` is too large for a button image: 1025x1 > 1024x1024"
        );
        assert_eq!(
            message(facts(1, 1025, 10)),
            "`img/big.png` is too large for a button image: 1x1025 > 1024x1024"
        );
        assert_eq!(
            message(facts(1, 1, mib + 1)),
            "`img/big.png` is too large for a button image: 1048577 bytes > 1048576 bytes"
        );
    }

    #[test]
    fn each_problem_keeps_its_message() {
        let webp = ImagePath::parse("img/big.webp").unwrap();
        assert_eq!(
            ImageProblem::FormatMismatch {
                expected: ImageKind::Webp
            }
            .into_code(&webp, ImageUse::Icon)
            .to_string(),
            "`img/big.webp` is not a webp file"
        );
    }

    #[test]
    fn a_lucide_name_is_an_icon_of_lucide() {
        let icon = NamedIcon::parse("lucide:map");
        assert_eq!(
            icon,
            Some(Ok(NamedIcon {
                set: IconSet::Lucide,
                folder: None,
                name: "map".into(),
            }))
        );
        assert_eq!(icon.unwrap().unwrap().to_string(), "lucide:map");
        let dashed = NamedIcon::parse("lucide:gamepad-2").unwrap().unwrap();
        assert_eq!(dashed.name, "gamepad-2");
        assert_eq!(dashed.to_string(), "lucide:gamepad-2");
    }

    #[test]
    fn a_game_name_is_an_icon_of_a_folder() {
        let icon = NamedIcon::parse("game:delapouite/backpack");
        assert_eq!(
            icon,
            Some(Ok(NamedIcon {
                set: IconSet::Game,
                folder: Some("delapouite".into()),
                name: "backpack".into(),
            }))
        );
        assert_eq!(
            icon.unwrap().unwrap().to_string(),
            "game:delapouite/backpack"
        );
    }

    #[test]
    fn anything_else_is_a_path_and_not_a_name() {
        for raw in [
            "images/x.png",
            "C:x.png",
            "xyz:map",
            "x.png",
            "",
            "Lucide:map",
        ] {
            assert_eq!(NamedIcon::parse(raw), None, "`{raw}`");
        }
    }

    #[test]
    fn a_game_name_needs_its_folder() {
        assert_eq!(
            NamedIcon::parse("game:backpack"),
            Some(Err(IconNameError::NoFolder))
        );
    }

    #[test]
    fn a_badly_written_name_is_malformed() {
        for raw in [
            "lucide:",
            "lucide:Map",
            "lucide:a/b",
            "game:a/b/c",
            "game:",
            "game:/backpack",
            "game:delapouite/",
            "lucide:map.svg",
            "lucide:my map",
            "lucide:map_2",
        ] {
            assert_eq!(
                NamedIcon::parse(raw),
                Some(Err(IconNameError::Malformed)),
                "`{raw}`"
            );
        }
    }

    #[test]
    fn an_origin_reads_as_the_template_writes_it() {
        assert_eq!(
            ImageOrigin::File(ImagePath::parse("img/x.png").unwrap()).to_string(),
            "img/x.png"
        );
        let icon = NamedIcon::parse("game:lorc/swords").unwrap().unwrap();
        assert_eq!(ImageOrigin::Library(icon).to_string(), "game:lorc/swords");
    }

    #[test]
    fn an_asset_gives_its_facts() {
        let asset = ImageAsset {
            origin: ImageOrigin::File(path()),
            kind: ImageKind::Webp,
            width: 3,
            height: 2,
            animated: true,
            bytes: vec![0u8; 7].into(),
        };
        assert_eq!(
            asset.facts(),
            ImageFacts {
                kind: ImageKind::Webp,
                width: 3,
                height: 2,
                byte_len: 7,
                animated: true,
            }
        );
    }
}
