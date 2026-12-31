//! A template's images as `data:` URIs, the only image source the window's
//! UI accepts. The base64 is written here (RFC 4648, standard alphabet with
//! padding) rather than pulled in as a dependency.

use plinth_domain::{ImageAsset, ImageKind};
use plinth_infra::image_rate::slowed;
use plinth_infra::image_still::{first_frame_png, first_instant_svg};

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `bytes` in base64 with `=` padding.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let b = [
            group[0],
            group.get(1).copied().unwrap_or(0),
            group.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let sextet = |shift: u32| char::from(ALPHABET[((n >> shift) & 0x3F) as usize]);
        out.push(sextet(18));
        out.push(sextet(12));
        out.push(if group.len() > 1 { sextet(6) } else { '=' });
        out.push(if group.len() > 2 { sextet(0) } else { '=' });
    }
    out
}

/// The image as `data:image/<png|webp|jpeg|gif|svg+xml>;base64,…`.
pub fn of(asset: &ImageAsset) -> String {
    of_bytes(asset.kind, &asset.bytes)
}

/// The same for `bytes` that are of no template yet.
pub fn of_bytes(kind: ImageKind, bytes: &[u8]) -> String {
    let mime = match kind {
        ImageKind::Png => "image/png",
        ImageKind::Webp => "image/webp",
        ImageKind::Jpeg => "image/jpeg",
        ImageKind::Gif => "image/gif",
        ImageKind::Svg => "image/svg+xml",
    };
    format!("data:{mime};base64,{}", base64(bytes))
}

/// The animated image `bytes` standing still, for when the user wants no motion:
/// the first frame of a GIF, an APNG or a WebP, as a PNG, or an SVG held at its
/// first instant. `None` if its frames cannot be read.
pub fn still_of(kind: ImageKind, bytes: &[u8]) -> Option<String> {
    if kind == ImageKind::Svg {
        first_instant_svg(bytes).map(|svg| of_bytes(ImageKind::Svg, &svg))
    } else {
        first_frame_png(bytes, kind).map(|png| of_bytes(ImageKind::Png, &png))
    }
}

/// The animated image `bytes` at about ten frames a second, or `None` if it
/// cannot be slowed.
pub fn slowed_of(kind: ImageKind, bytes: &[u8]) -> Option<String> {
    slowed(bytes, kind).map(|bytes| of_bytes(kind, &bytes))
}

/// An SVG of Plinth as `data:image/svg+xml;base64,…`.
pub fn svg(bytes: &[u8]) -> String {
    format!("data:image/svg+xml;base64,{}", base64(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(path: &str, kind: ImageKind, bytes: &[u8]) -> ImageAsset {
        ImageAsset {
            origin: plinth_domain::ImageOrigin::File(
                plinth_domain::ImagePath::parse(path).unwrap(),
            ),
            kind,
            width: 1,
            height: 1,
            animated: false,
            bytes: bytes.into(),
        }
    }

    #[test]
    fn each_format_has_its_own_mime_type() {
        for (path, kind, bytes, expected) in [
            (
                "x.png",
                ImageKind::Png,
                &b"\x89PNG"[..],
                "data:image/png;base64,iVBORw==",
            ),
            (
                "x.webp",
                ImageKind::Webp,
                b"RIFF",
                "data:image/webp;base64,UklGRg==",
            ),
            (
                "x.jpg",
                ImageKind::Jpeg,
                b"\xFF\xD8\xFF",
                "data:image/jpeg;base64,/9j/",
            ),
            (
                "x.gif",
                ImageKind::Gif,
                b"GIF89a",
                "data:image/gif;base64,R0lGODlh",
            ),
            (
                "x.svg",
                ImageKind::Svg,
                b"<svg",
                "data:image/svg+xml;base64,PHN2Zw==",
            ),
        ] {
            assert_eq!(of(&asset(path, kind, bytes)), expected, "{path}");
        }
    }

    #[test]
    fn an_icon_is_an_svg() {
        assert_eq!(svg(b"<svg"), "data:image/svg+xml;base64,PHN2Zw==");
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        // RFC 4648, section 10.
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), expected, "`{input}`");
        }
        // Every sextet value, so no letter of the alphabet is wrong.
        let all: Vec<u8> = (0u8..=255).collect();
        let encoded = base64(&all);
        assert!(encoded.starts_with("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8g"));
        assert!(encoded.ends_with("8/T19vf4+fr7/P3+/w=="));
    }
}
