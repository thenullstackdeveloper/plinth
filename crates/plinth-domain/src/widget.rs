//! A widget on a button: the one a template asks for by its name, what its
//! brain is asked and what it answers. Plinth draws it and does what the
//! button says; a widget never fires anything.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::image::ImagePath;
use crate::show::{write_tenths, MemoryUse};
use crate::theme::Rgba8;

/// The most letters the name of a widget, or one of its words, has.
const MAX_NAME: usize = 32;

/// Whether `raw` is from 1 to [`MAX_NAME`] lower-case letters, digits and
/// `joint`, a letter first.
fn is_named(raw: &str, joint: u8) -> bool {
    raw.len() <= MAX_NAME
        && raw.starts_with(|first: char| first.is_ascii_lowercase())
        && raw
            .bytes()
            .all(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || one == joint)
}

/// The name of a widget, like `performance-meter`: `[a-z][a-z0-9-]{0,31}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetName(String);

impl WidgetName {
    pub fn new(raw: &str) -> Option<Self> {
        is_named(raw, b'-').then(|| Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A word of a widget, as the name of a look, of a setting or of an option:
/// `[a-z][a-z0-9_]{0,31}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Word(String);

impl Word {
    pub fn new(raw: &str) -> Option<Self> {
        is_named(raw, b'_').then(|| Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A value of a setting, understood by how it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamValue {
    Number(i32),
    Flag(bool),
    Choice(Word),
}

/// The values of some settings, by their names.
pub type Values = BTreeMap<Word, ParamValue>;

/// The widget a button asks for, as its template writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetUse {
    pub name: WidgetName,
    pub look: Option<Word>,
    pub params: BTreeMap<Word, ParamValue>,
    pub hide_value: bool,
}

/// What a template writes in the place of a part of a look, understood by how it is
/// written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartValue {
    Colour(Rgba8),
    /// Relative to the folder of the widget in that of the template.
    Image(ImagePath),
    Time(Duration),
}

/// What a template changes of a widget, for all its buttons that have it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WidgetLooks {
    /// The values of the template for the settings of the widget.
    pub settings: BTreeMap<Word, ParamValue>,
    /// The parts of each look, by its name.
    pub looks: BTreeMap<Word, BTreeMap<Word, PartValue>>,
}

/// How what it reads is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Alarm,
}

/// The value a widget shows. Plinth writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetValue {
    Percent(u8),
    GigabyteTenths(u32),
}

impl WidgetValue {
    /// The number as the panel writes it, without its unit, with `decimal_mark`
    /// before its decimals.
    pub fn text(self, decimal_mark: char) -> String {
        match self {
            Self::Percent(percent) => percent.to_string(),
            Self::GigabyteTenths(tenths) => write_tenths(tenths, decimal_mark),
        }
    }
}

/// What a brain answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetAnswer {
    pub value: Option<WidgetValue>,
    pub level: Level,
    pub numbers: BTreeMap<Word, i32>,
}

/// What a brain is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetAsk {
    pub name: WidgetName,
    pub params: Values,
    pub settings: Values,
    pub readings: Readings,
}

/// What was read of the system. In a [`WidgetAsk`], only what the card of the
/// widget says it reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Readings {
    pub cpu: Option<u8>,
    pub memory: Option<MemoryUse>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `a` and `length - 1` more letters.
    fn long(length: usize) -> String {
        "a".repeat(length)
    }

    #[test]
    fn a_widget_is_named_with_letters_digits_and_dashes() {
        for name in ["performance-meter", "a", "a1-", "clock2", &long(32)] {
            let read = WidgetName::new(name);
            assert_eq!(read.as_ref().map(WidgetName::as_str), Some(name), "{name}");
        }
        for name in [
            "",
            "1a",
            "-a",
            "Performance",
            "performance_meter",
            "a b",
            "a/b",
            "..",
            "a.b",
            "a\n",
            "ñ",
            &long(33),
        ] {
            assert_eq!(WidgetName::new(name), None, "{name:?}");
        }
    }

    #[test]
    fn a_word_is_letters_digits_and_low_lines() {
        for word in ["cpu", "cpu_warn", "a", "a1_", &long(32)] {
            let read = Word::new(word);
            assert_eq!(read.as_ref().map(Word::as_str), Some(word), "{word}");
        }
        for word in [
            "",
            "1a",
            "_a",
            "Cpu",
            "cpu-warn",
            "a b",
            "a;b",
            "a\n",
            "é",
            &long(33),
        ] {
            assert_eq!(Word::new(word), None, "{word:?}");
        }
    }
}
