//! What Plinth writes of its own in an imported template: the buttons of the
//! sidebar, and the name of a folder that has none. They are the contents of
//! a template, as its author would write them, and not what Plinth says.

use super::yaml::TextYaml;

/// A text in each language Plinth speaks, English first.
pub type Word = &'static [(&'static str, &'static str)];

pub const BACK: Word = &[("en", "Back"), ("es", "Atrás")];
pub const HOME: Word = &[("en", "Home"), ("es", "Inicio")];
pub const LOCK: Word = &[("en", "Lock"), ("es", "Bloquear")];
pub const MOUSE: Word = &[("en", "Mouse"), ("es", "Ratón")];
pub const QUIT: Word = &[("en", "Quit"), ("es", "Salir")];

/// The name of the folder `{n}`.
const FOLDER: Word = &[("en", "Folder {n}"), ("es", "Carpeta {n}")];

/// `word` as a template writes it.
pub fn text(word: Word) -> TextYaml {
    TextYaml::ByLanguage(
        word.iter()
            .map(|&(language, text)| (language, text.to_string()))
            .collect(),
    )
}

/// The name of the folder `number`, which has none of its own.
pub fn folder(number: usize) -> TextYaml {
    TextYaml::ByLanguage(
        FOLDER
            .iter()
            .map(|&(language, text)| (language, text.replace("{n}", &number.to_string())))
            .collect(),
    )
}
