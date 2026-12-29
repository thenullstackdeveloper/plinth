//! The words for a number of things, which some languages write in more than
//! two ways.

use super::UiLanguage;

/// The ways a language writes what is counted: `few` and `many` are those of
/// the Slavic ones. A language that does not have one of them never asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forms<'a> {
    pub one: &'a str,
    pub few: &'a str,
    pub many: &'a str,
}

/// The one of `forms` that goes with the whole number `n` in `language`, by the
/// plural rules of CLDR.
pub fn plural<'a>(language: UiLanguage, n: u64, forms: Forms<'a>) -> &'a str {
    let (units, tens) = (n % 10, n % 100);
    let few = matches!(units, 2..=4) && !matches!(tens, 12..=14);
    match language {
        UiLanguage::English | UiLanguage::Spanish | UiLanguage::German if n == 1 => forms.one,
        UiLanguage::BrazilianPortuguese | UiLanguage::French if n < 2 => forms.one,
        UiLanguage::Polish if n == 1 => forms.one,
        UiLanguage::Russian if units == 1 && tens != 11 => forms.one,
        UiLanguage::Polish | UiLanguage::Russian if few => forms.few,
        UiLanguage::English
        | UiLanguage::Spanish
        | UiLanguage::BrazilianPortuguese
        | UiLanguage::French
        | UiLanguage::German
        | UiLanguage::Polish
        | UiLanguage::Russian
        | UiLanguage::SimplifiedChinese
        | UiLanguage::Japanese
        | UiLanguage::Korean => forms.many,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_takes_its_form_in_each_language() {
        use UiLanguage::*;
        let forms = Forms {
            one: "one",
            few: "few",
            many: "many",
        };
        let numbers = [0, 1, 2, 5, 11, 12, 21, 22, 25, 112];
        for (language, expected) in [
            (
                Russian,
                [
                    "many", "one", "few", "many", "many", "many", "one", "few", "many", "many",
                ],
            ),
            (
                Polish,
                [
                    "many", "one", "few", "many", "many", "many", "many", "few", "many", "many",
                ],
            ),
        ] {
            assert_eq!(numbers.map(|n| plural(language, n, forms)), expected);
        }
        for language in [English, Spanish, German] {
            assert_eq!(
                [0, 1, 2, 21].map(|n| plural(language, n, forms)),
                ["many", "one", "many", "many"]
            );
        }
        for language in [BrazilianPortuguese, French] {
            assert_eq!(
                [0, 1, 2, 21].map(|n| plural(language, n, forms)),
                ["one", "one", "many", "many"]
            );
        }
        for language in [SimplifiedChinese, Japanese, Korean] {
            assert_eq!(
                [0, 1, 2, 21].map(|n| plural(language, n, forms)),
                ["many"; 4]
            );
        }
    }
}
