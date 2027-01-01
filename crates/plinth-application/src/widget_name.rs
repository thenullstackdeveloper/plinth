//! What a button with a widget is called: the name Plinth gives it, which goes with
//! what it measures, and what is left of one that said the value itself.
//! `ui/src/widgets.ts` has the same rules, and both are tested with the same names.

use plinth_domain::{LanguageTag, ParamValue};

use crate::editing::EditWidget;

/// Where a name says the value.
const VALUE: &str = "{value}";

/// The units that go with a value in any language.
const UNITS: [&str; 4] = ["%", "％", "{unit}", "GB"];

/// What a gigabyte is in the languages that do not say `GB`, as the panel writes it.
const GIGABYTES: [(&str, &str); 7] = [
    ("fr", "Go"),
    ("br", "Go"),
    ("fi", "Gt"),
    ("ru", "ГБ"),
    ("uk", "ГБ"),
    ("be", "ГБ"),
    ("kk", "ГБ"),
];

/// What parts two things in a name, and says nothing at an end of it.
const SEPARATORS: &str = ":：;；,，、·•・|｜/-–—=";

impl EditWidget {
    /// What Plinth calls a button with it, in every language, by what it measures;
    /// `None` if it gives it no name.
    pub fn plinths_name(&self) -> Option<&'static str> {
        if self.name.as_str() != "performance-meter" {
            return None;
        }
        let measure = self.params.iter().find(|(id, _)| id.as_str() == "measure");
        match measure {
            None => Some("CPU"),
            Some((_, ParamValue::Choice(measure))) => match measure.as_str() {
                "cpu" => Some("CPU"),
                "memory" => Some("RAM"),
                _ => None,
            },
            Some(_) => None,
        }
    }
}

/// `name` without the value, its unit and what parted it from the rest, as a button
/// with a widget is called: the widget says its value. Empty if it said no more; one
/// that does not say it is as it was. `language` is the one it is in, or `None` if it
/// is the same in all of them.
pub fn without_value(name: &str, language: Option<&LanguageTag>) -> String {
    let Some((first, rest)) = name.split_once(VALUE) else {
        return name.to_string();
    };
    let mut left = first.to_string();
    for part in rest.split(VALUE) {
        join(&mut left, without_unit(part, language));
    }
    for empty in ["()", "[]", "（）"] {
        while let Some((before, after)) = left.split_once(empty) {
            let mut without = before.to_string();
            join(&mut without, after);
            left = without;
        }
    }
    let is_loose = |c: char| c.is_whitespace() || SEPARATORS.contains(c);
    left.trim_matches(is_loose).to_string()
}

/// `after`, what a name says after the value, without the unit it starts with.
fn without_unit<'a>(after: &'a str, language: Option<&LanguageTag>) -> &'a str {
    let base = language.map(|language| language.as_str().split('-').next().unwrap_or_default());
    let of_language = GIGABYTES
        .iter()
        .filter(|(of, _)| base.is_none_or(|base| base == *of))
        .map(|(_, unit)| *unit);
    let beside = after.trim_start();
    UNITS
        .into_iter()
        .chain(of_language)
        .filter_map(|unit| Some((unit, beside.strip_prefix(unit)?)))
        // `Go` is not one in `Gold`.
        .find(|(unit, rest)| {
            !unit.ends_with(char::is_alphabetic) || !rest.starts_with(char::is_alphanumeric)
        })
        .map_or(after, |(_, rest)| rest)
}

/// Puts `after` at the end of `name`, with one space where each had its own.
fn join(name: &mut String, after: &str) {
    match name.ends_with(char::is_whitespace) {
        true => name.push_str(after.trim_start()),
        false => name.push_str(after),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(name: &str, language: &str) -> String {
        without_value(name, LanguageTag::parse(language).ok().as_ref())
    }

    /// The one the panel writes beside the number in that language, and no other: `Go` is a word in
    /// English. A name that is the same in all may be written in any.
    #[test]
    fn a_gigabyte_goes_as_its_language_says_it() {
        for (name, language, becomes) in [
            ("RAM {value} Go", "fr", "RAM"),
            ("RAM {value}\u{a0}Go", "fr-CA", "RAM"),
            ("Память: {value} ГБ", "ru", "Память"),
            ("{value}ГБ", "ru", ""),
            ("RAM {value} GB", "fr", "RAM"),
            ("{value} Gt", "fi", ""),
            ("{value} Go", "en", "Go"),
            ("RAM {value} ГБ", "es", "RAM ГБ"),
            ("{value} Gold", "fr", "Gold"),
        ] {
            assert_eq!(left(name, language), becomes, "{name} in {language}");
        }
        for name in ["RAM {value} Go", "RAM {value} ГБ", "RAM {value} GB"] {
            assert_eq!(without_value(name, None), "RAM", "{name}");
        }
    }

    #[test]
    fn what_is_around_the_value_is_left_as_it_was() {
        for (name, becomes) in [
            ("CPU {value}% now", "CPU now"),
            ("CPU\n{value}%\nnow", "CPU\nnow"),
            ("CPU (core 1) {value}%", "CPU (core 1)"),
            ("CPU [{value}%] 1", "CPU 1"),
            ("i7-9700: {value}%", "i7-9700"),
            ("-", "-"),
        ] {
            assert_eq!(without_value(name, None), becomes, "{name}");
        }
    }
}
