//! Images a template brings in its folder: where they are (`ImagePath`), what
//! they are (`ImageKind`), what they are used for (`ImageUse`) and the bytes
//! the loader read (`ImageAsset`). The domain never reads a file: it only
//! decides, from what the loader tells it (`ImageFacts`), which paths and
//! images a template may use (`ImagePolicy`).

use std::sync::Arc;

use crate::error::{InvalidCode, TemplateInvalid};

/// The image formats a template may use. Both are static raster formats that
/// cannot carry scripts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageKind {
    Png,
    Webp,
}

impl ImageKind {
    /// The lower-case name, as in the file extension.
    pub fn name(self) -> &'static str {
        match self {
            ImageKind::Png => "png",
            ImageKind::Webp => "webp",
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

/// A path to an image, relative to the template's folder: 1 to 4 parts
/// separated by `/`, each starting with a letter or a digit and holding only
/// letters, digits, `.`, `_` and `-`, and ending in `.png` or `.webp`. It
/// cannot climb out of the folder, name a drive or a Windows device.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImagePath(String);

impl ImagePath {
    pub fn parse(raw: &str) -> Result<Self, TemplateInvalid> {
        let invalid = |reason: &'static str| -> TemplateInvalid {
            InvalidCode::InvalidImagePath {
                path: raw.to_string(),
                reason,
            }
            .into()
        };
        if raw.contains("..") {
            return Err(invalid("`..` is not allowed"));
        }
        let parts: Vec<&str> = raw.split('/').collect();
        if parts.len() > MAX_PARTS {
            return Err(invalid("it has more than 4 parts"));
        }
        if !parts.iter().all(|part| is_part(part)) {
            return Err(invalid(
                "each part must start with a letter or a digit and hold only letters, digits, `.`, `_` and `-`, up to 64 characters",
            ));
        }
        let file = parts[parts.len() - 1];
        if !(file.ends_with(".png") || file.ends_with(".webp")) {
            return Err(invalid("it must end in `.png` or `.webp`, in lower case"));
        }
        if parts.iter().any(|part| is_reserved(part)) {
            return Err(invalid("it uses a name Windows reserves for a device"));
        }
        Ok(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The format the extension promises.
    pub fn kind(&self) -> ImageKind {
        if self.0.ends_with(".webp") {
            ImageKind::Webp
        } else {
            ImageKind::Png
        }
    }

    /// The parts between the `/`, in order.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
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

/// Why `ImagePolicy` refuses an image, without the path or the use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageProblem {
    /// The file holds an animation.
    Animated,
    /// The file is not in the format its extension promises.
    FormatMismatch { expected: ImageKind },
    /// The file is larger than its use allows, by its header (`WxH`) or by
    /// its size (`N bytes`).
    TooLarge { measured: String, limit: String },
}

impl ImageProblem {
    /// The problem as the code a template's message is written from.
    pub fn into_code(self, path: &ImagePath, use_: ImageUse) -> InvalidCode {
        let path = path.as_str().to_string();
        match self {
            ImageProblem::Animated => InvalidCode::ImageNotSupported {
                path,
                reason: "animated",
            },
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

/// Which images a template may use, decided from their facts alone.
pub struct ImagePolicy;

impl ImagePolicy {
    /// Animated, then format against the path's extension, then dimensions,
    /// then bytes.
    pub fn check(path: &ImagePath, facts: &ImageFacts, use_: ImageUse) -> Result<(), ImageProblem> {
        if facts.animated {
            return Err(ImageProblem::Animated);
        }
        let expected = path.kind();
        if facts.kind != expected {
            return Err(ImageProblem::FormatMismatch { expected });
        }
        let limits = use_.limits();
        if facts.width > limits.max_width || facts.height > limits.max_height {
            return Err(ImageProblem::TooLarge {
                measured: format!("{}x{}", facts.width, facts.height),
                limit: format!("{}x{}", limits.max_width, limits.max_height),
            });
        }
        if facts.byte_len > limits.max_bytes {
            return Err(ImageProblem::TooLarge {
                measured: format!("{} bytes", facts.byte_len),
                limit: format!("{} bytes", limits.max_bytes),
            });
        }
        Ok(())
    }
}

/// An image the loader read from the template's folder and the policy
/// accepted: a well-formed image of `kind`, `width` × `height` pixels. Only
/// data: whoever needs the bytes encodes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAsset {
    pub path: ImagePath,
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
    fn image_path_accepts_a_relative_png_path() {
        for raw in [
            "x.png",
            "img/buttons/fire_ball-2.png",
            "a/b/c/d.webp",
            "1.png",
        ] {
            let path = ImagePath::parse(raw).unwrap_or_else(|e| panic!("`{raw}`: {e}"));
            assert_eq!(path.as_str(), raw);
        }
        assert_eq!(ImagePath::parse("x.png").unwrap().kind(), ImageKind::Png);
        assert_eq!(
            ImagePath::parse("a/x.webp").unwrap().kind(),
            ImageKind::Webp
        );
        let nested = ImagePath::parse("a/b/x.png").unwrap();
        let parts: Vec<&str> = nested.parts().collect();
        assert_eq!(parts, vec!["a", "b", "x.png"]);
    }

    #[test]
    fn image_path_rejects() {
        const PART: &str = "each part must start with a letter or a digit and hold only letters, digits, `.`, `_` and `-`, up to 64 characters";
        const EXTENSION: &str = "it must end in `.png` or `.webp`, in lower case";
        const RESERVED_NAME: &str = "it uses a name Windows reserves for a device";
        let long = format!("{}.png", "a".repeat(61));
        for (raw, reason) in [
            ("../x.png", "`..` is not allowed"),
            ("/x.png", PART),
            ("C:x.png", PART),
            ("a\\x.png", PART),
            ("x.PNG", EXTENSION),
            ("x.gif", EXTENSION),
            ("a/b/c/d/e.png", "it has more than 4 parts"),
            ("nul.png", RESERVED_NAME),
            ("COM1.png", RESERVED_NAME),
            ("", PART),
            (long.as_str(), PART),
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
    fn the_policy_checks_animation_first() {
        let mib = 1024 * 1024;
        let animated = ImageFacts {
            animated: true,
            ..facts(1, 1, 10)
        };
        let webp = ImageFacts {
            kind: ImageKind::Webp,
            ..animated
        };
        for (case, facts) in [
            ("alone", animated),
            ("and another format", webp),
            (
                "and too wide",
                ImageFacts {
                    width: 1025,
                    ..animated
                },
            ),
            (
                "and too heavy",
                ImageFacts {
                    byte_len: mib + 1,
                    ..animated
                },
            ),
            (
                "and everything",
                ImageFacts {
                    width: 1025,
                    height: 1025,
                    byte_len: mib + 1,
                    ..webp
                },
            ),
        ] {
            assert_eq!(check(facts), Err(ImageProblem::Animated), "animated {case}");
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
                measured: "1025x2".into(),
                limit: "1024x1024".into(),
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
            ImageProblem::Animated
                .into_code(&path(), ImageUse::Icon)
                .to_string(),
            "`img/big.png` is not supported: animated"
        );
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
    fn an_asset_gives_its_facts() {
        let asset = ImageAsset {
            path: path(),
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
