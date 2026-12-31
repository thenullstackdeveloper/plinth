//! What the tables of `say` ask of every language but the two they are written
//! in: that it says the case, with all it has to say, in words of its own.

use std::collections::BTreeSet;

use super::{Catalogue, UiLanguage};

/// The texts a language writes as in English.
const AS_IN_ENGLISH: &[(UiLanguage, &str)] = &[
    (UiLanguage::Polish, "Program"),
    (UiLanguage::BrazilianPortuguese, "Mouse"),
];

/// The texts two languages write in the same way.
const AS_IN_ANOTHER: &[(UiLanguage, UiLanguage, &str)] = &[
    (UiLanguage::French, UiLanguage::Polish, "Profil Stream Deck"),
    (
        UiLanguage::Spanish,
        UiLanguage::BrazilianPortuguese,
        "Bloquear",
    ),
    (
        UiLanguage::Spanish,
        UiLanguage::BrazilianPortuguese,
        "falta `metadata`",
    ),
    (
        UiLanguage::Spanish,
        UiLanguage::BrazilianPortuguese,
        "Programa",
    ),
];

/// Words English and Spanish share, and that another language has its own for.
const SHARED: &[&str] = &[
    "a", "alias", "bytes", "Ctrl", "id", "MiB", "ms", "No", "no", "Panel", "panel", "plugin",
    "plugins", "token", "virtual", "web", "Windows",
];

/// What does not change with the language in `text`: what is between backticks,
/// and the numbers.
fn marks(text: &str) -> BTreeSet<String> {
    let mut marks = BTreeSet::new();
    for (index, part) in text.split('`').enumerate() {
        if index % 2 == 1 {
            marks.insert(format!("`{part}`"));
        } else {
            let numbers = part.split(|c: char| !c.is_ascii_digit());
            marks.extend(numbers.filter(|n| !n.is_empty()).map(str::to_string));
        }
    }
    marks
}

/// The words of `text` that are not between backticks, without the marks around them.
fn words(text: &str) -> BTreeSet<&str> {
    let plain = text.split('`').step_by(2);
    plain
        .flat_map(|part| part.split(|c: char| c.is_whitespace() || "()[]{};:,\"“”«»‘’".contains(c)))
        .map(|word| word.trim_matches('.'))
        .filter(|word| word.chars().any(char::is_alphabetic))
        .collect()
}

/// What is wrong in what `say` gives in each of the other languages for a case
/// that is `english` and `spanish`, a line each. What has to be in all of them
/// is what both say.
pub(super) fn problems(
    english: &str,
    spanish: &str,
    say: impl Fn(&dyn Catalogue) -> String,
) -> Vec<String> {
    let needed: BTreeSet<String> = marks(english)
        .intersection(&marks(spanish))
        .cloned()
        .collect();
    let (in_english, in_spanish) = (words(english), words(spanish));
    let values: Vec<&str> = in_english
        .intersection(&in_spanish)
        .copied()
        .filter(|word| !SHARED.contains(word))
        .collect();
    let mut wrong = Vec::new();
    // One copied from its neighbour is told as one left in English is.
    let all = UiLanguage::ALL.map(|language| (language, say(language.catalogue())));
    for (index, (one, said)) in all.iter().enumerate() {
        for (other, _) in all[index + 1..].iter().filter(|(_, other)| other == said) {
            let is_known = said == english || english == spanish;
            if !is_known && !AS_IN_ANOTHER.contains(&(*one, *other, said.as_str())) {
                wrong.push(format!("{one:?} and {other:?} say the same: {said}"));
            }
        }
    }
    for language in UiLanguage::ALL {
        if matches!(language, UiLanguage::English | UiLanguage::Spanish) {
            continue;
        }
        let said = say(language.catalogue());
        let missing: Vec<String> = needed.difference(&marks(&said)).cloned().collect();
        if !missing.is_empty() {
            wrong.push(format!("{language:?} does not say {missing:?}: {said}"));
        }
        let lost: Vec<&&str> = values
            .iter()
            .filter(|word| !said.contains(**word))
            .collect();
        if !lost.is_empty() && english != spanish {
            wrong.push(format!("{language:?} loses {lost:?}: {said}"));
        }
        let same = AS_IN_ENGLISH.contains(&(language, english)) || english == spanish;
        if (said == english) != same {
            wrong.push(format!("{language:?}, as in English or not: {said}"));
        }
    }
    wrong
}

#[test]
fn what_has_to_be_in_every_language_is_found() {
    let marks = marks("`a b` has 17 steps, more than 16: `c`");
    assert_eq!(marks, ["16", "17", "`a b`", "`c`"].map(String::from).into());
    let words = words("`a b` (com.elgato.text) is not \"red\": denied.");
    assert_eq!(
        words,
        ["com.elgato.text", "is", "not", "red", "denied"].into()
    );
}
