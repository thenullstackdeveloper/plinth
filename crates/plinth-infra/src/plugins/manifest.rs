//! `plugin.json`, the card of a widget: what it is called, what it reads, what
//! can be changed in it and its looks. Anything it does not know is refused.

use std::collections::{BTreeMap, BTreeSet};

use plinth_application::{
    LookCard, PartCard, PartKind, Said, Setting, SettingKind, Shape, WidgetCard, WidgetRead,
};
use plinth_domain::theme::Tone;
use plinth_domain::{LanguageTag, TokenPath, WidgetName, Word};
use serde::Deserialize;

use super::plain_text;

/// The most a card may weigh, in bytes.
pub const MAX_CARD: usize = 64 * 1024;

/// The version of what a brain and Plinth say to each other, and of the card.
const ABI: u32 = 1;

/// A card, and the files of its folder it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub card: WidgetCard,
    pub brain: String,
    /// The drawing of each look.
    pub looks: BTreeMap<Word, String>,
}

/// Why a card is refused, for the log: it names the part that is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardProblem(pub String);

/// A text by language, as it is written.
type Texts = BTreeMap<String, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CardFile {
    abi: u32,
    id: String,
    version: String,
    author: String,
    name: Texts,
    description: Texts,
    brain: String,
    reads: Vec<ReadFile>,
    params: Vec<SettingFile>,
    settings: Vec<SettingFile>,
    looks: Vec<LookFile>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ReadFile {
    Cpu,
    Memory,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum SettingFile {
    Number {
        id: String,
        label: Texts,
        min: i32,
        max: i32,
        default: i32,
        unit: Option<UnitFile>,
        below: Option<String>,
    },
    Flag {
        id: String,
        label: Texts,
        default: bool,
    },
    Choice {
        id: String,
        label: Texts,
        of: Vec<OptionFile>,
        default: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum UnitFile {
    Percent,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionFile {
    id: String,
    label: Texts,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookFile {
    id: String,
    label: Texts,
    file: String,
    shape: ShapeFile,
    warn_key: Option<bool>,
    beats: Option<bool>,
    parts: Vec<PartFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ShapeFile {
    Square,
    Wide,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum PartFile {
    Colour {
        id: String,
        label: Texts,
        on: OnFile,
        from: String,
        tone: Option<String>,
    },
    Image {
        id: String,
        label: Texts,
        on: OnFile,
    },
    Time {
        id: String,
        label: Texts,
        on: OnFile,
        min: u32,
        max: u32,
        default: u32,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum OnFile {
    Key,
    Drawing,
}

/// `what` of the card is not as it has to be: `why`.
fn wrong<T>(what: &str, why: &str) -> Result<T, CardProblem> {
    Err(CardProblem(plain_text(&format!("`{what}` {why}"))))
}

/// The card written in `json`.
pub fn read(json: &str) -> Result<Manifest, CardProblem> {
    if json.len() > MAX_CARD {
        return wrong("plugin.json", "weighs more than 64 KB");
    }
    let file: CardFile =
        serde_json::from_str(json).map_err(|e| CardProblem(plain_text(&e.to_string())))?;
    if file.abi != ABI {
        return wrong("abi", "is not 1");
    }
    let Some(name) = WidgetName::new(&file.id) else {
        return wrong("id", "is not a name of a widget");
    };
    let author = plain_text(&file.author);
    if author.trim().is_empty() {
        return wrong("author", "is empty");
    }
    let params = settings_of("params", file.params)?;
    if params.iter().any(|param| param.below.is_some()) {
        return wrong("params", "has one with `below`, which is of the settings");
    }
    let settings = settings_of("settings", file.settings)?;
    check_below(&settings)?;
    if file.looks.is_empty() {
        return wrong("looks", "has none");
    }
    let mut drawings = BTreeMap::new();
    let mut looks = Vec::new();
    for look in file.looks {
        let drawing = path_of("looks", &look.file)?;
        let look = look_of(look)?;
        if drawings.insert(look.id.clone(), drawing).is_some() {
            return wrong("looks", &format!("has `{}` twice", look.id.as_str()));
        }
        looks.push(look);
    }
    let card = WidgetCard {
        name,
        version: version_of(&file.version)?,
        author,
        title: said("name", file.name)?,
        description: said("description", file.description)?,
        reads: file
            .reads
            .into_iter()
            .map(|read| match read {
                ReadFile::Cpu => WidgetRead::Cpu,
                ReadFile::Memory => WidgetRead::Memory,
            })
            .collect(),
        params,
        settings,
        looks,
    };
    Ok(Manifest {
        card,
        brain: path_of("brain", &file.brain)?,
        looks: drawings,
    })
}

/// `1.2.3`.
fn version_of(raw: &str) -> Result<[u32; 3], CardProblem> {
    let parts: Option<Vec<u32>> = raw
        .split('.')
        .map(|part| {
            let is_number = part.bytes().all(|digit| digit.is_ascii_digit());
            part.parse().ok().filter(|_| is_number)
        })
        .collect();
    match parts.and_then(|parts| <[u32; 3]>::try_from(parts).ok()) {
        Some(version) => Ok(version),
        None => wrong("version", "is not three numbers, like `1.0.0`"),
    }
}

/// The texts `written` of `what`, without what nobody would see. English is
/// always there, and none is empty.
fn said(what: &str, written: Texts) -> Result<Said, CardProblem> {
    let mut said = Said::new();
    for (tag, text) in written {
        let Ok(language) = LanguageTag::parse(&tag) else {
            return wrong(what, &format!("has `{tag}`, which is not a language"));
        };
        let text = plain_text(&text);
        if text.trim().is_empty() {
            return wrong(what, &format!("is empty in `{tag}`"));
        }
        said.insert(language, text);
    }
    match said.contains_key(&LanguageTag::english()) {
        true => Ok(said),
        false => wrong(what, "is not in English"),
    }
}

fn word(what: &str, raw: &str) -> Result<Word, CardProblem> {
    match Word::new(raw) {
        Some(word) => Ok(word),
        None => wrong(what, &format!("has `{raw}`, which is not a word")),
    }
}

/// `raw` as a file of the folder of the card, or of one inside it: parts of
/// letters, digits, `.`, `_` and `-`, each starting with a letter or a digit,
/// with `/` between them.
fn path_of(what: &str, raw: &str) -> Result<String, CardProblem> {
    let is_part = |part: &str| {
        part.starts_with(|first: char| first.is_ascii_alphanumeric())
            && !part.ends_with('.')
            && part
                .chars()
                .all(|one| one.is_ascii_alphanumeric() || matches!(one, '.' | '_' | '-'))
    };
    match raw.split('/').all(is_part) {
        true => Ok(raw.to_string()),
        false => wrong(
            what,
            &format!("has `{raw}`, which is not a file of its folder"),
        ),
    }
}

/// The settings `written` in `what`, each with a name of its own and a default it
/// can have.
fn settings_of(what: &str, written: Vec<SettingFile>) -> Result<Vec<Setting>, CardProblem> {
    let mut settings = Vec::new();
    let mut seen = BTreeSet::new();
    for one in written {
        let setting = setting_of(what, one)?;
        if !seen.insert(setting.id.clone()) {
            return wrong(what, &format!("has `{}` twice", setting.id.as_str()));
        }
        settings.push(setting);
    }
    Ok(settings)
}

fn setting_of(what: &str, written: SettingFile) -> Result<Setting, CardProblem> {
    let (id, label, kind, below) = match written {
        SettingFile::Number {
            id,
            label,
            min,
            max,
            default,
            unit,
            below,
        } => {
            if !(min..=max).contains(&default) {
                return wrong(&id, "has a `default` out of its `min` and its `max`");
            }
            let kind = SettingKind::Number {
                min,
                max,
                default,
                percent: matches!(unit, Some(UnitFile::Percent)),
            };
            (id, label, kind, below)
        }
        SettingFile::Flag { id, label, default } => {
            (id, label, SettingKind::Flag { default }, None)
        }
        SettingFile::Choice {
            id,
            label,
            of,
            default,
        } => {
            let mut options = Vec::new();
            for option in of {
                let option = (word(&id, &option.id)?, said(&option.id, option.label)?);
                if options.iter().any(|(known, _)| *known == option.0) {
                    return wrong(&id, &format!("has `{}` twice", option.0.as_str()));
                }
                options.push(option);
            }
            let default = word(&id, &default)?;
            if !options.iter().any(|(option, _)| *option == default) {
                return wrong(&id, "has a `default` that is not in its `of`");
            }
            let kind = SettingKind::Choice {
                of: options,
                default,
            };
            (id, label, kind, None)
        }
    };
    Ok(Setting {
        label: said(&id, label)?,
        below: below.map(|below| word(&id, &below)).transpose()?,
        id: word(what, &id)?,
        kind,
    })
}

/// Each setting that is always under another is under it as it comes, and both
/// have room to move next to any value of the other: `resolve` moves one of them
/// when they cross. The other is under no third one, or moving it could cross
/// those two.
fn check_below(settings: &[Setting]) -> Result<(), CardProblem> {
    for low in settings {
        let Some(below) = &low.below else { continue };
        let high = settings.iter().find(|setting| setting.id == *below);
        let id = low.id.as_str();
        let (
            SettingKind::Number {
                min, max, default, ..
            },
            Some(Setting {
                kind:
                    SettingKind::Number {
                        min: high_min,
                        max: high_max,
                        default: high_default,
                        ..
                    },
                below: None,
                ..
            }),
        ) = (&low.kind, high)
        else {
            return wrong(id, "is `below` what is not a number, or is below another");
        };
        if min >= high_min || max >= high_max || default >= high_default {
            return wrong(
                id,
                "has to have its `min`, its `max` and its `default` under those it is `below`",
            );
        }
    }
    Ok(())
}

fn look_of(written: LookFile) -> Result<LookCard, CardProblem> {
    let mut parts: Vec<PartCard> = Vec::new();
    for part in written.parts {
        let part = part_of(&written.id, part)?;
        if parts.iter().any(|known| known.id == part.id) {
            return wrong(&written.id, &format!("has `{}` twice", part.id.as_str()));
        }
        parts.push(part);
    }
    Ok(LookCard {
        label: said(&written.id, written.label)?,
        id: word("looks", &written.id)?,
        shape: match written.shape {
            ShapeFile::Square => Shape::Square,
            ShapeFile::Wide => Shape::Wide,
        },
        warn_key: written.warn_key.unwrap_or(true),
        beats: written.beats.unwrap_or(false),
        parts,
    })
}

fn part_of(look: &str, written: PartFile) -> Result<PartCard, CardProblem> {
    let (id, label, on, kind) = match written {
        PartFile::Colour {
            id,
            label,
            on,
            from,
            tone,
        } => {
            let Ok(from) = TokenPath::new(&from) else {
                return wrong(&id, "has a `from` that is not a token");
            };
            let Ok(tone) = tone.map(|tone| tone.parse::<Tone>()).transpose() else {
                return wrong(&id, "has a `tone` there is not");
            };
            (id, label, on, PartKind::Colour { from, tone })
        }
        PartFile::Image { id, label, on } => {
            // `url()` with a property paints nothing inside a drawing.
            if on != OnFile::Key {
                return wrong(&id, "is a picture, which is always `on` the key");
            }
            (id, label, on, PartKind::Image)
        }
        PartFile::Time {
            id,
            label,
            on,
            min,
            max,
            default,
        } => {
            if !(min..=max).contains(&default) {
                return wrong(&id, "has a `default` out of its `min` and its `max`");
            }
            let kind = PartKind::Time {
                min_ms: min,
                max_ms: max,
                default_ms: default,
            };
            (id, label, on, kind)
        }
    };
    Ok(PartCard {
        label: said(&id, label)?,
        id: word(look, &id)?,
        on_key: on == OnFile::Key,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::CARD;
    use super::*;
    use plinth_application::{
        LookCard, PartCard, PartKind, Said, Setting, SettingKind, Shape, WidgetRead,
    };
    use plinth_domain::testing::word;
    use plinth_domain::theme::Tone;
    use plinth_domain::{LanguageTag, TokenPath, WidgetName};
    use serde_json::{json, Value};

    fn said(english: &str) -> Said {
        [(LanguageTag::english(), english.to_string())].into()
    }

    /// Why [`CARD`] is refused once `change` has changed it.
    fn refused(change: impl FnOnce(&mut Value)) -> String {
        match changed(change) {
            Err(CardProblem(why)) => why,
            Ok(card) => panic!("it is taken: {card:?}"),
        }
    }

    fn changed(change: impl FnOnce(&mut Value)) -> Result<Manifest, CardProblem> {
        let mut card: Value = serde_json::from_str(CARD).unwrap();
        change(&mut card);
        read(&card.to_string())
    }

    #[test]
    fn a_card_is_read_whole() {
        let manifest = read(CARD).expect("the card is good");

        assert_eq!(manifest.brain, "brain.wasm");
        let drawing = "looks/radar.svg".to_string();
        assert_eq!(
            manifest.looks,
            [(word("radar"), drawing.clone()), (word("bar"), drawing)].into()
        );
        let number =
            |id, label, [min, max, default]: [i32; 3], percent, below: Option<&str>| Setting {
                id: word(id),
                label: said(label),
                kind: SettingKind::Number {
                    min,
                    max,
                    default,
                    percent,
                },
                below: below.map(word),
            };
        let part = |id, label, on_key, kind| PartCard {
            id: word(id),
            label: said(label),
            on_key,
            kind,
        };
        let colour = |from, tone| PartKind::Colour {
            from: TokenPath::new(from).unwrap(),
            tone,
        };
        let mut title = said("Performance Meter");
        title.insert(LanguageTag::parse("es").unwrap(), "Medidor".into());
        assert_eq!(
            manifest.card,
            WidgetCard {
                name: WidgetName::new("performance-meter").unwrap(),
                version: [1, 2, 3],
                author: "Plinth".into(),
                title,
                description: said("How busy the computer is."),
                reads: vec![WidgetRead::Cpu, WidgetRead::Memory],
                params: vec![Setting {
                    id: word("measure"),
                    label: said("What it measures"),
                    kind: SettingKind::Choice {
                        of: vec![(word("cpu"), said("CPU")), (word("memory"), said("Memory"))],
                        default: word("cpu"),
                    },
                    below: None,
                }],
                settings: vec![
                    number("cpu_warn", "Warning", [10, 99, 70], true, Some("cpu_alarm")),
                    number("cpu_alarm", "Alarm", [11, 100, 80], true, None),
                    number("samples", "Samples", [-5, 5, 0], false, None),
                    Setting {
                        id: word("sound"),
                        label: said("Blink"),
                        kind: SettingKind::Flag { default: true },
                        below: None,
                    },
                ],
                looks: vec![
                    LookCard {
                        id: word("radar"),
                        label: said("Radar"),
                        shape: Shape::Square,
                        warn_key: false,
                        // What it is when nobody says it.
                        beats: false,
                        parts: vec![
                            part(
                                "signal",
                                "Signal",
                                false,
                                colour("color.button.icon.rest", None)
                            ),
                            part(
                                "key_alarm",
                                "Key",
                                true,
                                colour("color.button.background.rest", Some(Tone::Danger))
                            ),
                            part("glass", "Glass", true, PartKind::Image),
                            part(
                                "turn",
                                "Turn",
                                false,
                                PartKind::Time {
                                    min_ms: 1000,
                                    max_ms: 20000,
                                    default_ms: 4000
                                }
                            ),
                        ],
                    },
                    LookCard {
                        id: word("bar"),
                        label: said("Bar"),
                        shape: Shape::Wide,
                        // What it is when nobody says it.
                        warn_key: true,
                        beats: false,
                        parts: vec![],
                    },
                ],
            }
        );
    }

    /// The edge of its key, in the alarm: only if it asks for it.
    #[test]
    fn a_look_says_whether_its_key_beats() {
        let beats = |said: &Value| {
            let card = changed(|card| card["looks"][1]["beats"] = said.clone());
            let card = card.unwrap_or_else(|why| panic!("{said}: {why:?}")).card;
            card.looks.iter().map(|look| look.beats).collect::<Vec<_>>()
        };
        assert_eq!(beats(&json!(true)), [false, true]);
        assert_eq!(beats(&json!(false)), [false, false]);
        let why = refused(|card| card["looks"][1]["beats"] = json!("slowly"));
        assert!(why.contains("slowly"), "{why}");
    }

    /// At any depth, so that one written wrong is never passed over.
    #[test]
    fn a_field_it_does_not_know_is_refused() {
        for at in [
            "",
            "/params/0",
            "/params/0/of/0",
            "/settings/0",
            "/settings/3",
            "/looks/0",
            "/looks/0/parts/0",
            "/looks/0/parts/2",
            "/looks/0/parts/3",
        ] {
            let why = refused(|card| card.pointer_mut(at).unwrap()["glow"] = json!(1));
            assert!(why.contains("glow"), "{at}: {why}");
        }
        // One of another type of setting, or of part.
        let why = refused(|card| card["settings"][3]["min"] = json!(1));
        assert!(why.contains("min"), "{why}");
        let why = refused(|card| card["looks"][0]["parts"][2]["from"] = json!("a.b"));
        assert!(why.contains("from"), "{why}");
    }

    #[test]
    fn every_text_has_to_be_in_english() {
        for at in [
            "/name",
            "/description",
            "/params/0/label",
            "/params/0/of/1/label",
            "/settings/1/label",
            "/looks/1/label",
            "/looks/0/parts/2/label",
        ] {
            let said_in = |texts: Value| {
                changed(|card| *card.pointer_mut(at).expect("the card has it") = texts)
            };
            assert!(said_in(json!({ "en": "A", "pt-BR": "B" })).is_ok(), "{at}");
            for texts in [
                json!({ "es": "A" }),
                json!({}),
                json!({ "en": "" }),
                json!({ "en": "A", "Spanish": "B" }),
                json!("A"),
            ] {
                assert!(said_in(texts.clone()).is_err(), "{at}: {texts}");
            }
        }
    }

    /// What it says is shown in the settings, and may come to be of others.
    #[test]
    fn what_it_says_has_no_hidden_characters() {
        let card = changed(|card| {
            card["name"]["en"] = json!("Per\u{202e}for\u{200b}mance\u{7}");
            card["description"]["en"] = json!("a\u{2066}b\u{feff}");
            card["author"] = json!("Pl\u{ad}inth\u{200e}");
        });
        let card = card.unwrap().card;
        assert_eq!(
            card.title,
            said("Performance")
                .into_iter()
                .chain([(LanguageTag::parse("es").unwrap(), "Medidor".to_string())])
                .collect()
        );
        assert_eq!(card.description, said("ab"));
        assert_eq!(card.author, "Plinth");
    }

    #[test]
    fn each_part_has_to_make_sense() {
        let cases: [(&str, &str, Value); 23] = [
            ("another contract", "/abi", json!(2)),
            ("a name that is not one", "/id", json!("../up")),
            ("half a version", "/version", json!("1.0")),
            ("a version of words", "/version", json!("1.0.x")),
            ("something nobody reads", "/reads/0", json!("files")),
            ("a type there is not", "/settings/0/type", json!("text")),
            ("a unit there is not", "/settings/0/unit", json!("litres")),
            (
                "a word that is not one",
                "/settings/0/id",
                json!("cpu-warn"),
            ),
            ("the same name twice", "/settings/0/id", json!("cpu_alarm")),
            ("under its least", "/settings/0/default", json!(9)),
            ("over its most", "/settings/0/default", json!(100)),
            ("its least over its most", "/settings/0/min", json!(100)),
            ("below one there is not", "/settings/0/below", json!("gone")),
            ("below a yes or no", "/settings/0/below", json!("sound")),
            ("an option there is not", "/params/0/default", json!("disk")),
            ("no options", "/params/0/of", json!([])),
            ("no looks", "/looks", json!([])),
            ("the same look twice", "/looks/1/id", json!("radar")),
            ("a shape there is not", "/looks/0/shape", json!("round")),
            ("no token", "/looks/0/parts/0/from", json!("red")),
            (
                "a tone there is not",
                "/looks/0/parts/1/tone",
                json!("loud"),
            ),
            // `url()` paints nothing inside a drawing.
            (
                "a picture in the drawing",
                "/looks/0/parts/2/on",
                json!("drawing"),
            ),
            (
                "a time over its most",
                "/looks/0/parts/3/default",
                json!(20001),
            ),
        ];
        for (what, at, value) in cases {
            let changed = changed(|card| *card.pointer_mut(at).expect(at) = value);
            assert!(changed.is_err(), "{what}: {changed:?}");
        }
        for field in ["abi", "id", "version", "name", "brain", "looks"] {
            let why = refused(|card| {
                card.as_object_mut().unwrap().remove(field);
            });
            assert!(why.contains(field), "{field}: {why}");
        }
    }

    /// Its files are those of its folder.
    #[test]
    fn a_file_outside_its_folder_is_refused() {
        for path in [
            "../brain.wasm",
            "looks/../../brain.wasm",
            "/brain.wasm",
            "C:\\brain.wasm",
            "C:brain.wasm",
            "\\\\server\\brain.wasm",
            "looks\\radar.svg",
            "https://example.com/brain.wasm",
            "",
            ".",
        ] {
            for at in ["/brain", "/looks/0/file"] {
                let changed = changed(|card| *card.pointer_mut(at).unwrap() = json!(path));
                assert!(changed.is_err(), "{at} {path}: {changed:?}");
            }
        }
    }

    #[test]
    fn a_card_of_more_than_64_kb_is_refused() {
        let of = |bytes: usize| read(&format!("{CARD}{}", " ".repeat(bytes - CARD.len())));
        assert!(of(65536).is_ok());
        assert!(of(65537).is_err());
    }

    /// What moves a limit that crosses another needs room for it: it can go next to
    /// any value the other may have, and never into a third one.
    #[test]
    fn a_limit_below_another_has_room_to_move() {
        // Where the other begins, where it ends, and where it comes.
        for (at, value) in [
            ("/settings/1/min", json!(10)),
            ("/settings/1/max", json!(99)),
            ("/settings/1/default", json!(70)),
        ] {
            let why = refused(|card| *card.pointer_mut(at).unwrap() = value);
            assert!(why.contains("cpu_warn"), "{at}: {why}");
        }
        let chained = refused(|card| {
            card["settings"][2] = json!({
                "id": "top", "label": {"en": "Top"}, "type": "number",
                "min": 20, "max": 200, "default": 150
            });
            card["settings"][1]["below"] = json!("top");
        });
        assert!(chained.contains("cpu_warn"), "{chained}");
        let itself = refused(|card| card["settings"][0]["below"] = json!("cpu_warn"));
        assert!(itself.contains("cpu_warn"), "{itself}");
        // It is of the settings, which are resolved with it.
        let param = refused(|card| {
            card["params"][0] = json!({
                "id": "size", "label": {"en": "Size"}, "type": "number",
                "min": 1, "max": 9, "default": 1, "below": "cpu_warn"
            });
        });
        assert!(param.contains("params"), "{param}");
    }

    #[test]
    fn nothing_is_there_twice_nor_empty() {
        let twice = |at: &str| {
            refused(|card| {
                let all = card.pointer_mut(at).unwrap().as_array_mut().unwrap();
                let first = all[0].clone();
                all.push(first);
            })
        };
        for (at, name) in [
            ("/params", "measure"),
            ("/params/0/of", "cpu"),
            ("/settings", "cpu_warn"),
            ("/looks", "radar"),
            ("/looks/0/parts", "signal"),
        ] {
            let why = twice(at);
            assert!(why.contains(name) && why.contains("twice"), "{at}: {why}");
        }
        let author = refused(|card| card["author"] = json!("\u{200b} "));
        assert!(author.contains("author"), "{author}");
    }
}
