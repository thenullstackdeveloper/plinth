//! What a template says of itself, read from its text alone: one that does
//! not load says it too.

use serde_json::Value;

use crate::strict_yaml;

/// What a template says of itself, also if it does not load.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateHead {
    /// The game, or what it is for. Empty if it cannot be read.
    pub game: String,
}

/// The head of the template `yaml`.
pub fn head_of(yaml: &str) -> TemplateHead {
    let Ok(doc) = strict_yaml::from_str(yaml) else {
        return TemplateHead::default();
    };
    let said = |field: &str| {
        doc.get("metadata")
            .and_then(|metadata| metadata.get(field))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    TemplateHead { game: said("game") }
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
}
