//! Languages: what a button does and says in each language a template
//! declares.
//!
//! A [`LanguageTag`] is written `es`, `es-ES` or `pt-BR`: two or three
//! lower-case letters, and optionally a dash and two upper-case letters. A
//! [`LanguageEntry`] is what one language changes on a button: the action of
//! its tap, its label, or both. What it does not say is the button's own.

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

    /// A language name as the system gives it: as it is when it is written
    /// like `es` or `es-ES`, or else its first part (`es` of `es-419`, `sr`
    /// of `sr-Latn-RS`) when that is two or three lower-case letters. `None`
    /// for a name with neither.
    pub fn from_system(raw: &str) -> Option<LanguageTag> {
        if let Ok(tag) = Self::parse(raw) {
            return Some(tag);
        }
        let first = raw.split('-').next().unwrap_or_default();
        is_language(first).then(|| Self(first.to_string()))
    }

    /// The tag as it is written: `es-ES`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The language without its region: `es` of `es-ES`, and `es` of `es`.
    pub fn base(&self) -> LanguageTag {
        match self.0.split_once('-') {
            Some((language, _)) => Self(language.to_string()),
            None => self.clone(),
        }
    }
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

/// `^[a-z]{2,3}(-[A-Z]{2})?$`.
fn is_tag(raw: &str) -> bool {
    match raw.split_once('-') {
        None => is_language(raw),
        Some((language, region)) => {
            is_language(language)
                && region.len() == 2
                && region.bytes().all(|b| b.is_ascii_uppercase())
        }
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
        for raw in ["es", "es-ES", "pt-BR", "fil"] {
            assert_eq!(LanguageTag::parse(raw).map(|t| t.0), Ok(raw.to_string()));
        }
        for raw in [
            "Es", "es_ES", "español", "e", "", "es-", "es-es", "es-ESP", "abcd", "es-ES-x",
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
    }

    #[test]
    fn a_system_language_falls_back_to_its_base() {
        for (raw, expected) in [
            ("es-419", Some("es")),
            ("sr-Latn-RS", Some("sr")),
            ("es-ES", Some("es-ES")),
            ("en", Some("en")),
            ("123", None),
            ("", None),
            ("Es-ES", None),
        ] {
            assert_eq!(LanguageTag::from_system(raw), expected.map(tag), "{raw}");
        }
    }
}
