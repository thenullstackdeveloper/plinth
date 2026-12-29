//! Languages: what a button does and says in each language a template
//! declares.
//!
//! A [`LanguageTag`] is written `es`, `es-ES`, `es-419` or `zh-Hans`: two or
//! three lower-case letters, then, if it says them, its script and its
//! region. [`choose`] picks one among those somebody declares for a person
//! who prefers some. A
//! [`LanguageEntry`] is what one language changes on a button: the action of
//! its tap, its label, or both. What it does not say is the button's own.

use std::collections::BTreeSet;
use std::fmt;

use crate::action::Action;
use crate::error::InvalidCode;

/// A language a template declares or the system prefers: `es`, `es-ES`,
/// `pt-BR`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LanguageTag(String);

impl LanguageTag {
    /// `raw` as a language, if it is written like `es` or `es-ES`; else
    /// `InvalidCode::BadLanguage`.
    pub fn parse(raw: &str) -> Result<LanguageTag, InvalidCode> {
        if is_tag(raw) {
            Ok(Self(raw.to_string()))
        } else {
            Err(InvalidCode::BadLanguage {
                language: raw.to_string(),
            })
        }
    }

    /// A language name as the system gives it, without the parts at its end
    /// a tag does not write: `ca-ES` of `ca-ES-valencia`. `None` for a name
    /// that does not start with a language.
    pub fn from_system(raw: &str) -> Option<LanguageTag> {
        let mut rest = raw;
        loop {
            if let Ok(tag) = Self::parse(rest) {
                return Some(tag);
            }
            rest = rest.rsplit_once('-')?.0;
        }
    }

    /// The tag as it is written: `es-ES`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The language alone: `es` of `es-ES`, `zh` of `zh-Hans`, and `es` of
    /// `es`.
    pub fn base(&self) -> LanguageTag {
        Self(self.parts().language.to_string())
    }

    fn parts(&self) -> Parts<'_> {
        let mut parts = self.0.split('-');
        let language = parts.next().unwrap_or_default();
        let (script, region) = match (parts.next(), parts.next()) {
            (Some(part), None) if is_script(part) => (Some(part), None),
            (Some(part), None) => (None, Some(part)),
            (script, region) => (script, region),
        };
        Parts {
            language,
            script,
            region,
        }
    }
}

/// What a tag says: `zh`, `Hant` and `HK` of `zh-Hant-HK`.
struct Parts<'a> {
    language: &'a str,
    script: Option<&'a str>,
    region: Option<&'a str>,
}

impl<'a> Parts<'a> {
    /// The script it is read in, if it is known: the one it says, or for
    /// Chinese the one of its region, since who reads one of its two may
    /// not read the other.
    fn read_in(&self) -> Option<&'a str> {
        match (self.script, self.language, self.region) {
            (Some(script), _, _) => Some(script),
            (None, "zh", Some("TW" | "HK" | "MO")) => Some("Hant"),
            (None, "zh", _) => Some("Hans"),
            _ => None,
        }
    }
}

/// Whether who prefers `wanted` can be given `other`: the same language, and
/// not in another script.
fn is_kin(wanted: &LanguageTag, other: &LanguageTag) -> bool {
    let (wanted, other) = (wanted.parts(), other.parts());
    wanted.language == other.language
        && match (wanted.read_in(), other.read_in()) {
            (Some(wanted), Some(other)) => wanted == other,
            _ => true,
        }
}

/// The one of `declared` for who prefers `preferred`, in that order. For each
/// one, the exact one; the same without its region, and then without its
/// script; or another of the same language, the first in alphabetical order:
/// `pt-BR` for `pt-PT`. Never one in another script: `zh-Hans` is not for
/// `zh-TW`. `None` when there is none, and whoever asks has its own.
pub fn choose(preferred: &[LanguageTag], declared: &BTreeSet<LanguageTag>) -> Option<LanguageTag> {
    preferred.iter().find_map(|wanted| {
        let parts = wanted.parts();
        let without_region = parts
            .script
            .map(|script| LanguageTag(format!("{}-{script}", parts.language)));
        [Some(wanted.clone()), without_region, Some(wanted.base())]
            .into_iter()
            .flatten()
            .find(|tag| declared.contains(tag) && is_kin(wanted, tag))
            .or_else(|| declared.iter().find(|tag| is_kin(wanted, tag)).cloned())
    })
}

impl fmt::Display for LanguageTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Two or three lower-case letters.
fn is_language(part: &str) -> bool {
    (2..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_lowercase())
}

/// One upper-case letter and three lower-case ones: `Hans`.
fn is_script(part: &str) -> bool {
    part.len() == 4
        && part.bytes().enumerate().all(|(at, b)| match at {
            0 => b.is_ascii_uppercase(),
            _ => b.is_ascii_lowercase(),
        })
}

/// Two upper-case letters, or three digits: `ES`, `419`.
fn is_region(part: &str) -> bool {
    match part.len() {
        2 => part.bytes().all(|b| b.is_ascii_uppercase()),
        3 => part.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}

/// `^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$`.
fn is_tag(raw: &str) -> bool {
    let parts: Vec<&str> = raw.split('-').collect();
    match parts[..] {
        [language] => is_language(language),
        [language, part] => is_language(language) && (is_script(part) || is_region(part)),
        [language, script, region] => {
            is_language(language) && is_script(script) && is_region(region)
        }
        _ => false,
    }
}

/// What one language changes on a button: the action of its tap, its
/// label, its sublabel, or any of them. `None` keeps the button's own.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LanguageEntry {
    pub action: Option<Action>,
    pub label: Option<String>,
    pub sublabel: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(raw: &str) -> LanguageTag {
        LanguageTag::parse(raw).unwrap()
    }

    #[test]
    fn a_language_tag_is_checked() {
        for raw in [
            "es",
            "es-ES",
            "pt-BR",
            "fil",
            "es-419",
            "zh-Hans",
            "sr-Latn-RS",
            "es-Latn-419",
        ] {
            assert_eq!(LanguageTag::parse(raw).map(|t| t.0), Ok(raw.to_string()));
        }
        for raw in [
            "Es",
            "es_ES",
            "español",
            "e",
            "",
            "es-",
            "es-es",
            "es-ESP",
            "abcd",
            "es-ES-x",
            "es-41",
            "es-4190",
            "zh-hans",
            "zh-HANS",
            "zh-Hans-",
            "zh-CN-Hans",
            "sr-Latn-rs",
        ] {
            assert_eq!(
                LanguageTag::parse(raw),
                Err(InvalidCode::BadLanguage {
                    language: raw.to_string()
                }),
                "{raw}"
            );
        }
        assert_eq!(tag("es-ES").as_str(), "es-ES");
        assert_eq!(tag("es-ES").to_string(), "es-ES");
        assert_eq!(tag("es-ES").base(), tag("es"));
        assert_eq!(tag("es").base(), tag("es"));
        assert_eq!(tag("sr-Latn-RS").base(), tag("sr"));
    }

    #[test]
    fn a_system_language_is_cut_from_the_right_until_it_reads() {
        for (raw, expected) in [
            ("es-419", Some("es-419")),
            ("sr-Latn-RS", Some("sr-Latn-RS")),
            ("es-ES", Some("es-ES")),
            ("en", Some("en")),
            ("ca-ES-valencia", Some("ca-ES")),
            ("zh-Hant-HK-x-own", Some("zh-Hant-HK")),
            ("de-DE_phoneb", Some("de")),
            ("123", None),
            ("", None),
            ("Es-ES", None),
        ] {
            assert_eq!(LanguageTag::from_system(raw), expected.map(tag), "{raw}");
        }
    }

    /// What is chosen of `declared` by somebody who prefers `preferred`.
    fn chosen(preferred: &[&str], declared: &[&str]) -> Option<String> {
        let preferred: Vec<LanguageTag> = preferred.iter().map(|raw| tag(raw)).collect();
        let declared: BTreeSet<LanguageTag> = declared.iter().map(|raw| tag(raw)).collect();
        choose(&preferred, &declared).map(|tag| tag.to_string())
    }

    #[test]
    fn the_first_preferred_language_that_is_declared_is_chosen() {
        for (preferred, declared, expected) in [
            // The same language, whatever its region.
            (&["es-ES"][..], &["en", "es"][..], Some("es")),
            (&["es-MX"], &["en", "es"], Some("es")),
            (&["es-419"], &["en", "es"], Some("es")),
            (&["en-GB"], &["en", "es"], Some("en")),
            // In the order they are preferred, not in the one they are declared.
            (&["en-US", "es-ES"], &["en", "es"], Some("en")),
            (&["es-ES", "en-US"], &["en", "es"], Some("es")),
            (&["ca-ES", "es-ES"], &["en", "es"], Some("es")),
            // None of them.
            (&["fr-FR"], &["en", "es"], None),
            (&[], &["en", "es"], None),
            (&["es-ES"], &[], None),
            // Another variant of the same language, the first by its name.
            (&["en-US"], &["en-GB", "es-MX"], Some("en-GB")),
            (&["es-ES"], &["en-GB", "es-MX"], Some("es-MX")),
            (&["pt-PT"], &["en", "pt-BR"], Some("pt-BR")),
            (&["es-ES"], &["es-MX", "es-AR"], Some("es-AR")),
            // The exact one first, and then the one without a region.
            (&["es-MX"], &["es", "es-AR", "es-MX"], Some("es-MX")),
            (&["es-MX"], &["es", "es-AR"], Some("es")),
            (&["sr-Latn-RS"], &["sr", "sr-Latn"], Some("sr-Latn")),
            // A variant of the first counts before the second as it is.
            (&["pt-PT", "es-ES"], &["es-ES", "pt-BR"], Some("pt-BR")),
        ] {
            assert_eq!(
                chosen(preferred, declared).as_deref(),
                expected,
                "{preferred:?} of {declared:?}"
            );
        }
    }

    #[test]
    fn another_script_is_not_the_same_language() {
        for (preferred, declared, expected) in [
            (&["zh-CN"][..], &["zh-Hans"][..], Some("zh-Hans")),
            (&["zh-SG"], &["zh-Hans"], Some("zh-Hans")),
            (&["zh-Hans-SG"], &["zh-Hans"], Some("zh-Hans")),
            (&["zh"], &["zh-Hans", "zh-Hant"], Some("zh-Hans")),
            (&["zh-TW"], &["zh-Hans"], None),
            (&["zh-MO"], &["zh-Hans"], None),
            (&["zh-Hant-HK"], &["zh-Hans"], None),
            (&["zh-TW"], &["zh-Hans", "zh-Hant"], Some("zh-Hant")),
            (&["zh-HK"], &["zh-CN", "zh-TW"], Some("zh-TW")),
            (&["sr-Latn-RS"], &["sr-Cyrl"], None),
            // And the next one counts.
            (&["zh-TW", "es-ES"], &["es", "zh-Hans"], Some("es")),
        ] {
            assert_eq!(
                chosen(preferred, declared).as_deref(),
                expected,
                "{preferred:?} of {declared:?}"
            );
        }
    }
}
