//! The unit that goes from a name with the value, in the file: as the language of the name says it.

use plinth_application::widget_name::without_value;

use super::*;

/// `ui/src/widgets.test.ts` reads it too.
const UNITS: &str = include_str!("../../../../ui/src/testing/fixtures/widget-units.json");

#[test]
fn the_unit_goes_as_its_language_says_it() {
    let all: Vec<Value> = serde_json::from_str(UNITS).unwrap();
    assert!(all.len() > 10);
    for one in &all {
        let [text, becomes] = ["text", "becomes"].map(|field| one[field].as_str().unwrap());
        let language = one["language"].as_str();
        let tag = language.map(|tag| LanguageTag::parse(tag).unwrap());
        let left = without_value(text, tag.as_ref());
        // With nothing left it has the name of Plinth, which the button gives it.
        let left = if left.is_empty() { "RAM" } else { &left };
        assert_eq!(left, becomes, "{one}");
    }
}
