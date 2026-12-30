//! What a template says of itself, read from its text alone: one that does
//! not load says it too.

use plinth_domain::{LanguageTag, TemplateTitle};
use serde_json::Value;

use crate::strict_yaml;
use crate::template_change::entry_of;

/// What a template says of itself, also if it does not load.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateHead {
    /// The game, or what it is for. Empty if it cannot be read.
    pub game: String,
    /// What people call it; `None` if it does not say it, or what it says
    /// cannot be a title.
    pub title: Option<Titles>,
}

/// What people call a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Titles {
    /// The same in every language.
    One(String),
    ByLanguage(serde_json::Map<String, Value>),
}

impl Titles {
    /// The one who has `language` sees.
    pub fn shown(&self, language: &LanguageTag) -> &str {
        match self {
            Self::One(title) => title,
            Self::ByLanguage(titles) => entry_of(titles, Some(language))
                .and_then(|entry| titles.get(&entry)?.as_str())
                .unwrap_or_default(),
        }
    }

    /// The entry that changes with a new title for who has `language`; `None`
    /// in [`Titles::One`].
    pub fn entry(&self, language: &LanguageTag) -> Option<LanguageTag> {
        match self {
            Self::One(_) => None,
            Self::ByLanguage(titles) => {
                entry_of(titles, Some(language)).and_then(|entry| LanguageTag::parse(&entry).ok())
            }
        }
    }

    /// The titles `name` says, if each of them can be one and there is one in
    /// English, which is what is seen where another language is missing.
    fn read(name: &Value) -> Option<Self> {
        let title = |value: &Value| TemplateTitle::new(value.as_str()?).ok();
        match name {
            Value::Object(titles) => {
                entry_of(titles, None)?;
                let all = titles
                    .iter()
                    .all(|(tag, value)| LanguageTag::parse(tag).is_ok() && title(value).is_some());
                all.then(|| Self::ByLanguage(titles.clone()))
            }
            name => title(name).map(|title| Self::One(title.as_str().to_string())),
        }
    }
}

/// The head of the template `yaml`.
pub fn head_of(yaml: &str) -> TemplateHead {
    let Ok(doc) = strict_yaml::from_str(yaml) else {
        return TemplateHead::default();
    };
    let said = |field: &str| doc.get("metadata")?.get(field);
    TemplateHead {
        game: said("game")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        title: said("name").and_then(Titles::read),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_of(yaml: &str) -> String {
        head_of(yaml).game
    }

    #[test]
    fn the_game_is_read_from_one_that_does_not_load() {
        let loads = "schema_version: \"1\"\n\
                     metadata: { game: Enshrouded, version: \"1\", author: dev }\n\
                     pages: [{ id: main, components: [] }]\n\
                     sidebar: { default_side: right, components: [] }\n";
        assert_eq!(game_of(loads), "Enshrouded");

        for (why, yaml) in [
            (
                "it lacks what the schema asks for",
                "metadata:\n  game: Enshrouded\n",
            ),
            (
                "a field that is not of the format",
                "metadata: { game: Enshrouded, colour: blue }\npages: 3\n",
            ),
            (
                "of another version of the format",
                "schema_version: \"9\"\nmetadata: { game: \"Enshrouded\" }\n",
            ),
        ] {
            assert_eq!(game_of(yaml), "Enshrouded", "{why}");
        }
        // As it is written, with its spaces and its letters.
        assert_eq!(
            game_of("metadata: { game: \"Diablo II: Resurrected ñ 日本\" }\n"),
            "Diablo II: Resurrected ñ 日本"
        );
    }

    #[test]
    fn what_is_not_yaml_has_no_game() {
        for yaml in [
            "",
            "pages: [",
            "metadata: { game: Enshrouded",
            "\u{0}\u{1}",
            // YAML, with no game to read.
            "just words",
            "- metadata",
            "metadata: Enshrouded\n",
            "metadata: { version: \"1\" }\n",
            "metadata: { game: [Enshrouded] }\n",
            "game: Enshrouded\n",
        ] {
            assert_eq!(head_of(yaml), TemplateHead::default(), "{yaml:?}");
        }
    }

    fn tag(raw: &str) -> LanguageTag {
        LanguageTag::parse(raw).unwrap()
    }

    fn one(title: &str) -> Option<Titles> {
        Some(Titles::One(title.into()))
    }

    fn by_language(titles: &[(&str, &str)]) -> Titles {
        let entries = titles.iter();
        Titles::ByLanguage(
            entries
                .map(|(tag, title)| (tag.to_string(), Value::from(*title)))
                .collect(),
        )
    }

    #[test]
    fn the_title_is_read_from_one_that_does_not_load() {
        for yaml in [
            "metadata: { name: Mist, game: Enshrouded, colour: blue }\npages: 3\n",
            "metadata:\n  name: \"Mist\"\n",
            "schema_version: \"9\"\nmetadata: { name: 'Mist' }\n",
        ] {
            assert_eq!(head_of(yaml).title, one("Mist"), "{yaml}");
        }
        let longest = "霧".repeat(40);
        assert_eq!(
            head_of(&format!("metadata: {{ name: \"{longest}\" }}\n")).title,
            one(&longest)
        );
        assert_eq!(
            head_of("metadata: { name: { en: Mist, es: Niebla } }\n").title,
            Some(by_language(&[("en", "Mist"), ("es", "Niebla")]))
        );
    }

    /// The template goes by its folder then, as one that says nothing.
    #[test]
    fn what_cannot_be_a_title_is_none() {
        for name in [
            "\"\"".to_string(),
            "\"  \"".into(),
            "\"Mist\\nRaid\"".into(),
            format!("\"{}\"", "霧".repeat(41)),
            "3".into(),
            "[Mist]".into(),
            "{}".into(),
            // Nobody would know what to show in another language.
            "{ es: Niebla }".into(),
        ] {
            let yaml = format!("metadata: {{ name: {name}, game: Enshrouded }}\n");
            let head = head_of(&yaml);
            assert_eq!(
                (head.title, head.game.as_str()),
                (None, "Enshrouded"),
                "{name}"
            );
        }
    }

    #[test]
    fn each_language_sees_its_title_or_the_english_one() {
        let titles = by_language(&[("en", "Mist"), ("es", "Niebla"), ("pt-BR", "Névoa")]);
        for (language, shown, entry) in [
            ("en", "Mist", "en"),
            ("es", "Niebla", "es"),
            ("pt-BR", "Névoa", "pt-BR"),
            // Without its own, the one it sees is the one that changes.
            ("ja", "Mist", "en"),
        ] {
            let language = tag(language);
            assert_eq!(titles.shown(&language), shown, "{language:?}");
            assert_eq!(titles.entry(&language), Some(tag(entry)), "{language:?}");
        }
        let british = by_language(&[("en-GB", "Mist"), ("es", "Niebla")]);
        assert_eq!(british.shown(&tag("ja")), "Mist");
        assert_eq!(british.entry(&tag("ja")), Some(tag("en-GB")));

        // One text is for all of them.
        for language in ["en", "es", "ja"] {
            let titles = Titles::One("V Rising".into());
            assert_eq!(titles.shown(&tag(language)), "V Rising");
            assert_eq!(titles.entry(&tag(language)), None);
        }
    }
}
