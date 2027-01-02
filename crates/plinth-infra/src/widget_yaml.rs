//! What a template changes of a widget: the `widget.yaml` of its folder.
//!
//! It is a file of somebody else, and the template loads whatever it says: each
//! thing that is not understood is told ([`WidgetNote`]) and left out. It is read
//! without knowing the widget, which may not be here, so a value is what it is
//! written as, and whether the widget has it is for
//! [`check_widgets`](plinth_application::check_widgets).

use std::time::Duration;

use plinth_application::{ByHand, EditError, WidgetNote};
use plinth_domain::theme::TokenValue;
use plinth_domain::{ImagePath, ParamValue, PartValue, WidgetLooks, Word};
use serde_json::{json, Map, Value};

use crate::strict_yaml;
use crate::template_change::{at, Edit, Seg};
use crate::template_text::{
    comments_of, has_comments, room_in_lines, why_not_by_pieces, with_edits,
};
use crate::theme_scalars::parse_hex_color;

/// The file of a template that says what it changes of a widget, in
/// `widgets/<its name>/`.
pub const WIDGET_FILE: &str = "widget.yaml";

/// The most bytes it has.
pub const MAX_WIDGET_FILE: u64 = 64 * 1024;

/// The most it says once what it repeats with `*` is there each time
/// ([`strict_yaml::from_str_within`]): twice what the largest one weighs, which is
/// more than any says without repeating.
const MOST_SAID: usize = 2 * MAX_WIDGET_FILE as usize;

/// The version of the file Plinth reads.
const VERSION: u64 = 1;

/// How many letters of a name of the file are told: one that is right has 32.
const MOST_TOLD: usize = 64;

/// What `text` says, each thing by itself: one that is not understood is told, and
/// the others stay. Whether the widget has them is not said here.
pub fn read_widget(text: &str) -> (WidgetLooks, Vec<WidgetNote>) {
    let nothing = |note| (WidgetLooks::default(), vec![note]);
    let text = text.strip_prefix(MARK).unwrap_or(text);
    let said = match strict_yaml::from_str_within(text, MOST_SAID) {
        Ok(Value::Object(said)) => said,
        // An empty one, or with nothing but comments, does not say its version.
        Ok(Value::Null) => Map::new(),
        Ok(_) | Err(_) => return nothing(WidgetNote::NotYaml),
    };
    // In another version the same words may say something else.
    if said.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return nothing(WidgetNote::UnknownVersion);
    }
    let mut read = WidgetLooks::default();
    let mut notes = Vec::new();
    for (key, value) in &said {
        match key.as_str() {
            "version" => {}
            "settings" => {
                for (id, value) in entries(key, value, &mut notes) {
                    read_setting(id, value, &mut read, &mut notes);
                }
            }
            "looks" => {
                for (id, parts) in entries(key, value, &mut notes) {
                    read_look(id, parts, &mut read, &mut notes);
                }
            }
            _ => notes.push(WidgetNote::UnknownKey { at: told(key) }),
        }
    }
    (read, notes)
}

/// The mark some editors of Windows begin a file with.
const MARK: char = '\u{feff}';

/// Why Plinth does not change `text`, what the file of somebody says, if it does not: it could not tell
/// what is said there, or would say something else besides. An empty one is that of a file to be made.
pub fn why_by_hand(text: &str) -> Option<ByHand> {
    if text.is_empty() {
        return None;
    }
    value_of(text.strip_prefix(MARK).unwrap_or(text)).err()
}

/// What `text` says, once it is known that it can be changed here.
fn value_of(text: &str) -> Result<Value, ByHand> {
    let said = match strict_yaml::from_str_within(text, MOST_SAID) {
        Ok(Value::Object(said)) => said,
        Ok(Value::Null) => Map::new(),
        Ok(_) | Err(_) => return Err(ByHand::NotYaml),
    };
    if said.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return Err(ByHand::UnknownVersion);
    }
    let is_map = |value: &Value| value.is_object() || value.is_null();
    let looks = said.get("looks");
    let is_well = looks.is_none_or(|looks| {
        is_map(looks)
            && looks
                .as_object()
                .into_iter()
                .flatten()
                .all(|(_, parts)| is_map(parts))
    });
    if !is_well {
        return Err(ByHand::WrongKind);
    }
    match why_not_by_pieces(text) {
        None => Ok(Value::Object(said)),
        Some(EditError::Shortcuts) => Err(ByHand::Shortcuts),
        Some(_) => Err(ByHand::NotYaml),
    }
}

/// `text`, the `widget.yaml` of a template, with `value` as the part `part` of `look`, or without it
/// with `None`: the rest stays as it is, to the last byte. An empty text is that of a file that is not
/// there, and what comes out is empty when nothing is left to be said: then there is no file. One with
/// comments goes on, whatever is left of it: somebody wrote it.
pub fn with_part(
    text: &str,
    look: &Word,
    part: &Word,
    value: Option<&PartValue>,
) -> Result<String, EditError> {
    if text.is_empty() {
        return Ok(value.map_or_else(String::new, |value| {
            let (look, part) = (look.as_str(), part.as_str());
            format!(
                "version: {VERSION}\nlooks:\n  {look}:\n    {part}: {}\n",
                written(value)
            )
        }));
    }
    let (mark, bare) = match text.strip_prefix(MARK) {
        Some(bare) => (&text[..MARK.len_utf8()], bare),
        None => ("", text),
    };
    let said = value_of(bare).map_err(|why| match why {
        ByHand::Shortcuts => EditError::Shortcuts,
        why => by_hand(why),
    })?;
    let (after, wanted) = match value {
        Some(value) => put(bare, &said, look, part, value)?,
        None => taken(bare, &said, look, part)?,
    };
    if after == bare {
        return Ok(text.to_string());
    }
    let is_bare = |value: &Value| value.is_null() || value.as_object().is_some_and(Map::is_empty);
    let fields = wanted.as_object().into_iter().flatten();
    let mut others = fields.filter(|(key, _)| *key != "version");
    let says_nothing = others.all(|(key, value)| match key.as_str() {
        "settings" => is_bare(value),
        "looks" => value
            .as_object()
            .into_iter()
            .flatten()
            .all(|(_, one)| is_bare(one)),
        _ => false,
    });
    if value.is_none() && says_nothing && !has_comments(bare) {
        return Ok(String::new());
    }
    // It is read again: what it says is that and nothing else, and no comment is lost.
    let is_it = strict_yaml::from_str_within(&after, MOST_SAID).is_ok_and(|read| read == wanted);
    if !is_it || comments_of(&after) != comments_of(bare) {
        return Err(EditError::NotWhatWasAsked);
    }
    let after = format!("{mark}{after}");
    // One that is not read any more would be without all of its colours.
    let most = usize::try_from(MAX_WIDGET_FILE).unwrap_or(usize::MAX);
    if after.len() > most && after.len() > text.len() {
        return Err(by_hand(ByHand::TooLarge));
    }
    Ok(after)
}

/// Only its name is known here: who has it says where it is.
fn by_hand(why: ByHand) -> EditError {
    let file = WIDGET_FILE.to_string();
    EditError::WidgetByHand { file, why }
}

/// `text`, which says `said`, with `value` as the part `part` of `look`, and what it says then.
fn put(
    text: &str,
    said: &Value,
    look: &Word,
    part: &Word,
    value: &PartValue,
) -> Result<(String, Value), EditError> {
    let (looks, look, part) = (Seg::from("looks"), look.as_str(), part.as_str());
    let path = [looks.clone(), look.into(), part.into()];
    if at(said, &path).is_some_and(|there| part_value(there, "").as_ref() == Ok(value)) {
        return Ok((text.to_string(), said.clone()));
    }
    let new = json!(raw(value));
    let has_some = |path: &[Seg]| {
        let map = at(said, path).and_then(Value::as_object);
        map.is_some_and(|map| !map.is_empty())
    };
    if has_some(&path[..2]) {
        return with_edits(text, said, &[Edit::Set(path.into(), new)]);
    }
    let its = json!({ part: new });
    // What is not there goes among others in lines in lines too, as the guide writes it.
    let (edit, among, names) = match has_some(&path[..1]) {
        true => (Edit::Set(path[..2].into(), its), &path[..1], vec![look]),
        false => {
            let edit = Edit::Set(vec![looks], json!({ look: its }));
            (edit, &path[..0], vec!["looks", look])
        }
    };
    let is_new = at(said, &path[..=among.len()]).is_none();
    if let Some((end, indent, ending)) = room_in_lines(text, among).filter(|_| is_new) {
        let mut field = String::new();
        for (depth, name) in names.iter().enumerate() {
            field += &format!("{ending}{}{name}:", " ".repeat(indent + 2 * depth));
        }
        let spaces = " ".repeat(indent + 2 * names.len());
        field += &format!("{ending}{spaces}{part}: {}", written(value));
        let mut after = text.to_string();
        after.insert_str(end, &field);
        let mut wanted = said.clone();
        edit.on_value(&mut wanted)
            .ok_or(EditError::NotWhatWasAsked)?;
        return Ok((after, wanted));
    }
    with_edits(text, said, &[edit])
}

/// `text`, which says `said`, without the part `part` of `look`, and what it says then: with the last one
/// of a look goes the look, and with the last look the name of all of them.
fn taken(text: &str, said: &Value, look: &Word, part: &Word) -> Result<(String, Value), EditError> {
    let path: [Seg; 3] = ["looks", look.as_str(), part.as_str()].map(Seg::from);
    if at(said, &path).is_none() {
        return Ok((text.to_string(), said.clone()));
    }
    let is_alone = |path: &[Seg]| {
        let map = at(said, path).and_then(Value::as_object);
        map.is_some_and(|map| map.len() == 1)
    };
    let depth = match (is_alone(&path[..2]), is_alone(&path[..1])) {
        (true, true) => 1,
        (true, false) => 2,
        (false, _) => 3,
    };
    with_edits(text, said, &[Edit::Remove(path[..depth].into())])
}

/// `value` as it is written in the file, without its quotes.
fn raw(value: &PartValue) -> String {
    match value {
        PartValue::Colour(colour) => TokenValue::Color(*colour).to_string(),
        PartValue::Image(path) => path.as_str().to_string(),
        PartValue::Time(time) => match (time.as_millis() % 1000, time.as_secs()) {
            (0, seconds) => format!("{seconds}s"),
            _ => format!("{}ms", time.as_millis()),
        },
    }
}

fn written(value: &PartValue) -> String {
    json!(raw(value)).to_string()
}

/// What the map `value`, called `at`, has. One with nothing in it, as when all of it
/// is a comment, has nothing; one that is no map is told.
fn entries<'a>(
    at: &str,
    value: &'a Value,
    notes: &mut Vec<WidgetNote>,
) -> impl Iterator<Item = (&'a String, &'a Value)> {
    if !value.is_object() && !value.is_null() {
        notes.push(WidgetNote::WrongKind { at: told(at) });
    }
    value.as_object().into_iter().flatten()
}

fn read_setting(id: &str, value: &Value, read: &mut WidgetLooks, notes: &mut Vec<WidgetNote>) {
    let Some(word) = Word::new(id) else {
        notes.push(WidgetNote::UnknownSetting(told(id)));
        return;
    };
    let at = || id.to_string();
    let value = match value {
        Value::Bool(flag) => Ok(ParamValue::Flag(*flag)),
        Value::String(option) => Word::new(option)
            .map(ParamValue::Choice)
            .ok_or_else(|| WidgetNote::WrongKind { at: at() }),
        // No setting goes so far, whatever it is.
        Value::Number(number) if number.is_i64() || number.is_u64() => number
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())
            .map(ParamValue::Number)
            .ok_or_else(|| WidgetNote::OutOfRange { at: at() }),
        _ => Err(WidgetNote::WrongKind { at: at() }),
    };
    match value {
        Ok(value) => {
            read.settings.insert(word, value);
        }
        Err(note) => notes.push(note),
    }
}

fn read_look(id: &str, parts: &Value, read: &mut WidgetLooks, notes: &mut Vec<WidgetNote>) {
    let Some(look) = Word::new(id) else {
        notes.push(WidgetNote::UnknownLook(told(id)));
        return;
    };
    let own = read.looks.entry(look).or_default();
    for (part, value) in entries(id, parts, notes) {
        let Some(word) = Word::new(part) else {
            notes.push(WidgetNote::UnknownPart {
                look: id.to_string(),
                part: told(part),
            });
            continue;
        };
        match part_value(value, &format!("{id}.{part}")) {
            Ok(value) => {
                own.insert(word, value);
            }
            Err(note) => notes.push(note),
        }
    }
}

/// `value` as what it is written as: `#` and a colour, a time, or a picture, which is
/// what ends as one. `at` is the part it is for.
fn part_value(value: &Value, at: &str) -> Result<PartValue, WidgetNote> {
    let at = || at.to_string();
    let Some(raw) = value.as_str() else {
        return Err(WidgetNote::WrongKind { at: at() });
    };
    if let Some(colour) = parse_hex_color(raw) {
        return Ok(PartValue::Colour(colour));
    }
    if let Some(time) = parse_time(raw) {
        let time = time.ok_or_else(|| WidgetNote::OutOfRange { at: at() })?;
        return Ok(PartValue::Time(time));
    }
    if !ends_as_a_picture(raw) {
        return Err(WidgetNote::WrongKind { at: at() });
    }
    let path = ImagePath::parse(raw).map_err(|_| WidgetNote::ImageNotRead { at: at() })?;
    Ok(PartValue::Image(path))
}

/// `4s`, `2.5s` or `2500ms`, to the millisecond; `Some(None)` for more of them than
/// can be counted, and `None` if it is no time.
fn parse_time(raw: &str) -> Option<Option<Duration>> {
    let is_number = |digits: &str| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    if let Some(ms) = raw.strip_suffix("ms") {
        return is_number(ms).then(|| ms.parse().ok().map(Duration::from_millis));
    }
    let seconds = raw.strip_suffix('s')?;
    let (whole, rest) = seconds.split_once('.').unwrap_or((seconds, "0"));
    if !is_number(whole) || !is_number(rest) {
        return None;
    }
    let ms = rest.bytes().chain(*b"00").take(3);
    let ms = ms.fold(0, |ms, digit| ms * 10 + u64::from(digit - b'0'));
    let whole = whole.parse().ok().map(Duration::from_secs);
    Some(whole.and_then(|whole| whole.checked_add(Duration::from_millis(ms))))
}

/// Whether `raw` is the path of a picture by its end, in any case: whether Plinth
/// reads it is another question.
fn ends_as_a_picture(raw: &str) -> bool {
    const ENDS: [&str; 6] = ["png", "webp", "jpg", "jpeg", "gif", "svg"];
    let end = raw.rsplit_once('.').map(|(_, end)| end);
    end.is_some_and(|end| ENDS.iter().any(|one| end.eq_ignore_ascii_case(one)))
}

/// `name` as it is told: one nobody could read whole, cut.
fn told(name: &str) -> String {
    match name.char_indices().nth(MOST_TOLD) {
        Some((end, _)) => format!("{}…", &name[..end]),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is written in one.
    mod writing;

    /// What is said of those that are not written.
    mod by_hand;

    use plinth_domain::testing::{choice, values, word};
    use plinth_domain::{ImagePath, ParamValue, PartValue, Rgba8, Word};
    use std::collections::BTreeMap;
    use std::time::Duration;

    fn colour(r: u8, g: u8, b: u8, a: u8) -> PartValue {
        PartValue::Colour(Rgba8 { r, g, b, a })
    }

    fn image(path: &str) -> PartValue {
        PartValue::Image(ImagePath::parse(path).unwrap())
    }

    fn millis(ms: u64) -> PartValue {
        PartValue::Time(Duration::from_millis(ms))
    }

    fn parts(all: &[(&str, PartValue)]) -> BTreeMap<Word, PartValue> {
        all.iter()
            .map(|(id, value)| (word(id), value.clone()))
            .collect()
    }

    fn looks(all: &[(&str, &[(&str, PartValue)])]) -> BTreeMap<Word, BTreeMap<Word, PartValue>> {
        all.iter().map(|(id, own)| (word(id), parts(own))).collect()
    }

    fn at(at: &str) -> String {
        at.to_string()
    }

    /// The notes, in an order of their own: that of the file is not promised.
    fn sorted(mut notes: Vec<WidgetNote>) -> Vec<WidgetNote> {
        notes.sort_by_key(|note| format!("{note:?}"));
        notes
    }

    /// Nothing of the file is used, and only that is said.
    fn is_ignored(text: &str, what: &str) {
        let (said, notes) = read_widget(text);
        assert_eq!(said, WidgetLooks::default(), "{what}");
        assert_eq!(notes, [WidgetNote::NotYaml], "{what}");
    }

    #[test]
    fn a_file_says_settings_and_the_parts_of_each_look() {
        let (said, notes) = read_widget(
            r##"version: 1
settings: { cpu_warn: 75, cpu_alarm: 90, loud: true, mode: fast }
looks:
  radar:
    signal: "#7dffa0"
    signal_alarm: "#FF7A5C80"
    key_alarm: "#5e1409"
    glass: "glass.webp"
    turn: "4s"
  bar: { fill: "#00d050", glass_alarm: "alarm/red.png" }
"##,
        );
        assert_eq!(notes, []);
        assert_eq!(
            said,
            WidgetLooks {
                settings: values(&[
                    ("cpu_warn", ParamValue::Number(75)),
                    ("cpu_alarm", ParamValue::Number(90)),
                    ("loud", ParamValue::Flag(true)),
                    ("mode", choice("fast")),
                ]),
                looks: looks(&[
                    (
                        "radar",
                        &[
                            ("signal", colour(0x7d, 0xff, 0xa0, 255)),
                            ("signal_alarm", colour(0xff, 0x7a, 0x5c, 0x80)),
                            ("key_alarm", colour(0x5e, 0x14, 0x09, 255)),
                            ("glass", image("glass.webp")),
                            ("turn", millis(4000)),
                        ]
                    ),
                    (
                        "bar",
                        &[
                            ("fill", colour(0x00, 0xd0, 0x50, 255)),
                            ("glass_alarm", image("alarm/red.png")),
                        ]
                    ),
                ]),
            }
        );
    }

    /// Only the version: it changes nothing, and nothing is wrong. Neither has to be there.
    #[test]
    fn a_file_may_change_nothing() {
        for text in [
            "version: 1\n",
            "version: 1\nsettings: {}\nlooks: {}\n",
            "version: 1\nlooks: { radar: {} }\n",
        ] {
            let (said, notes) = read_widget(text);
            assert_eq!(notes, [], "{text}");
            assert_eq!(said.settings, BTreeMap::new(), "{text}");
            assert!(said.looks.values().all(BTreeMap::is_empty), "{text}");
        }
    }

    /// A value is understood by how it is written; what one is out of its range is said by
    /// who knows the widget.
    #[test]
    fn a_time_is_in_seconds_or_in_milliseconds() {
        let turn = |raw: &str| {
            read_widget(&format!(
                "version: 1\nlooks: {{ radar: {{ turn: {raw} }} }}\n"
            ))
        };
        for (raw, ms) in [
            (r#""4s""#, 4000),
            ("4s", 4000),
            ("2.5s", 2500),
            ("2500ms", 2500),
            ("0.25s", 250),
            ("90s", 90_000),
            ("0s", 0),
        ] {
            let (said, notes) = turn(raw);
            assert_eq!(notes, [], "{raw}");
            assert_eq!(
                said.looks,
                looks(&[("radar", &[("turn", millis(ms))])]),
                "{raw}"
            );
        }
        // None of these is a time, and none of them stops Plinth.
        for raw in [
            "4", "4.5", "s", "ms", "'4 s'", "'-4s'", "'+4s'", "1e3s", "infs", "NaNs", "4m", "4S",
            "'4s '", ".s", "'2,5s'",
        ] {
            let (said, notes) = turn(raw);
            assert_eq!(
                notes,
                [WidgetNote::WrongKind {
                    at: at("radar.turn")
                }],
                "{raw}"
            );
            assert!(said.looks.values().all(BTreeMap::is_empty), "{raw}");
        }
        // One nobody can count is said, whichever way.
        for raw in ["99999999999999999999999s", "99999999999999999999999ms"] {
            let (_, notes) = turn(raw);
            assert!(format!("{notes:?}").len() < 500, "{notes:?}");
        }
    }

    /// C19: for each thing that is wrong, what it says of it and that all the rest stays.
    #[test]
    fn what_is_wrong_is_told_and_the_rest_stays() {
        let wrong = |raw: &str| WidgetNote::WrongKind { at: at(raw) };
        let unread = |raw: &str| WidgetNote::ImageNotRead { at: at(raw) };
        let part = |look: &str, part: &str| WidgetNote::UnknownPart {
            look: look.into(),
            part: part.into(),
        };
        // (in `settings`, in `radar`, in `looks`) and what is said.
        let cases: Vec<(&str, &str, &str, WidgetNote)> = vec![
            // Of a setting.
            ("cpu_alarm: 7.5", "", "", wrong("cpu_alarm")),
            ("cpu_alarm: '90'", "", "", wrong("cpu_alarm")),
            ("cpu_alarm: [90]", "", "", wrong("cpu_alarm")),
            ("cpu_alarm: { at: 90 }", "", "", wrong("cpu_alarm")),
            ("cpu_alarm:", "", "", wrong("cpu_alarm")),
            (
                "CPU-alarm: 90",
                "",
                "",
                WidgetNote::UnknownSetting("CPU-alarm".into()),
            ),
            // Of a part.
            ("", "mark: red", "", wrong("radar.mark")),
            ("", "mark: '#fff'", "", wrong("radar.mark")),
            ("", "mark: 'ff5a3c'", "", wrong("radar.mark")),
            ("", "mark: 'rgb(1, 2, 3)'", "", wrong("radar.mark")),
            // Without its quotes it is a comment.
            ("", "mark: #ff5a3c\n   ", "", wrong("radar.mark")),
            ("", "mark: 3", "", wrong("radar.mark")),
            ("", "mark: true", "", wrong("radar.mark")),
            ("", "mark: ['#ff5a3c']", "", wrong("radar.mark")),
            ("", "mark: 'url(x.svg#a)'", "", wrong("radar.mark")),
            ("", "Mark: '#ff5a3c'", "", part("radar", "Mark")),
            ("", "'mark;x': '#ff5a3c'", "", part("radar", "mark;x")),
            // Of a picture, which is what it would be by its end.
            ("", "glass: '../up.png'", "", unread("radar.glass")),
            ("", "glass: '/etc/up.png'", "", unread("radar.glass")),
            ("", "glass: 'C:\\up.png'", "", unread("radar.glass")),
            ("", "glass: 'con.png'", "", unread("radar.glass")),
            // Of a look.
            (
                "",
                "",
                "Radar: { mark: '#ff5a3c' }",
                WidgetNote::UnknownLook("Radar".into()),
            ),
            (
                "",
                "",
                "../gauge: { mark: '#ff5a3c' }",
                WidgetNote::UnknownLook("../gauge".into()),
            ),
            ("", "", "gauge: 3", wrong("gauge")),
            ("", "", "gauge: ['#ff5a3c']", wrong("gauge")),
        ];
        let well = WidgetLooks {
            settings: values(&[("cpu_warn", ParamValue::Number(75))]),
            looks: looks(&[
                (
                    "radar",
                    &[
                        ("signal", colour(0x7d, 0xff, 0xa0, 255)),
                        ("turn", millis(2000)),
                    ],
                ),
                ("bar", &[("fill", colour(0, 0xd0, 0x50, 255))]),
            ]),
        };
        for (setting, in_radar, in_looks, said) in cases {
            let text = format!(
                "version: 1\nsettings:\n  cpu_warn: 75\n  {setting}\nlooks:\n  radar:\n    signal: '#7dffa0'\n    {in_radar}\n    turn: 2s\n  {in_looks}\n  bar: {{ fill: '#00d050' }}\n"
            );
            let (mut kept, notes) = read_widget(&text);
            // One without any part that is understood says nothing.
            kept.looks.retain(|_, parts| !parts.is_empty());
            assert_eq!(notes, [said], "{text}");
            assert_eq!(kept, well, "{text}");
        }
    }

    /// Each half is apart: one that is not what it has to be leaves the other.
    #[test]
    fn one_half_that_is_wrong_leaves_the_other() {
        let wrong = |raw: &str| vec![WidgetNote::WrongKind { at: at(raw) }];
        let (said, notes) =
            read_widget("version: 1\nsettings: [75]\nlooks: { bar: { fill: '#00d050' } }\n");
        assert_eq!(notes, wrong("settings"));
        assert_eq!(
            said.looks,
            looks(&[("bar", &[("fill", colour(0, 0xd0, 0x50, 255))])])
        );
        let (said, notes) = read_widget("version: 1\nsettings: { cpu_warn: 75 }\nlooks: radar\n");
        assert_eq!(notes, wrong("looks"));
        assert_eq!(
            said.settings,
            values(&[("cpu_warn", ParamValue::Number(75))])
        );
    }

    /// With several wrong, all of them are told: nobody mends a file one line at a time.
    #[test]
    fn everything_that_is_wrong_is_told() {
        let (said, notes) = read_widget(
            r##"version: 1
settings: { cpu_warn: high noon, CPU: 3, cpu_alarm: 90 }
looks:
  radar: { signal: red, turn: 4, glass: "../x.png", mark: "#ff5a3c" }
  Sonar: {}
  bar: 3
"##,
        );
        let expected = vec![
            WidgetNote::WrongKind { at: at("cpu_warn") },
            WidgetNote::UnknownSetting("CPU".into()),
            WidgetNote::WrongKind {
                at: at("radar.signal"),
            },
            WidgetNote::WrongKind {
                at: at("radar.turn"),
            },
            WidgetNote::ImageNotRead {
                at: at("radar.glass"),
            },
            WidgetNote::UnknownLook("Sonar".into()),
            WidgetNote::WrongKind { at: at("bar") },
        ];
        assert_eq!(sorted(notes), sorted(expected));
        assert_eq!(
            said.settings,
            values(&[("cpu_alarm", ParamValue::Number(90))])
        );
        assert_eq!(
            said.looks[&word("radar")],
            parts(&[("mark", colour(0xff, 0x5a, 0x3c, 255))])
        );
    }

    /// What the file says that is none of its three things is told by its name, and so is a
    /// version Plinth does not know.
    #[test]
    fn what_has_no_place_in_the_file_is_told() {
        let (said, notes) =
            read_widget("version: 1\ncolours: { signal: '#7dffa0' }\nsettings: { cpu_warn: 75 }\n");
        assert_eq!(notes, [WidgetNote::UnknownKey { at: at("colours") }]);
        // The rest of the file stays.
        assert_eq!(
            said.settings,
            values(&[("cpu_warn", ParamValue::Number(75))])
        );
        for version in ["2", "0", "one", "'1'", "1.5", "[1]"] {
            let (_, notes) = read_widget(&format!("version: {version}\n"));
            assert_eq!(notes, [WidgetNote::UnknownVersion], "{version}");
        }
    }

    #[test]
    fn what_is_no_yaml_is_ignored_whole() {
        for text in [
            "version: 1\nlooks: {",
            "version: 1\n\tlooks: {}\n",
            "version: 1\nlooks: { radar: { turn: 2s } }\n---\nversion: 1\n",
            // A name twice: nobody knows which one is meant.
            "version: 1\nlooks: { radar: { turn: 2s, turn: 3s } }\n",
            "version: 1\0\n",
            // It is YAML, and no file of a widget.
            "radar\n",
            "- version: 1\n",
        ] {
            is_ignored(text, text);
        }
    }

    /// A file of somebody else: those made to take all the memory, or to go down without an
    /// end, are files that are not read.
    #[test]
    fn a_file_that_unfolds_without_an_end_is_ignored() {
        // Each line is ten of the one before.
        let mut laughs = String::from("version: 1\na0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for line in 1..12 {
            let ten = vec![format!("*a{}", line - 1); 10].join(", ");
            laughs += &format!("a{line}: &a{line} [{ten}]\n");
        }
        is_ignored(&laughs, "ten times ten times ten");
        is_ignored("version: 1\nlooks: &all { radar: *all }\n", "itself in it");
        is_ignored(&format!("looks: {}", "[".repeat(60_000)), "open and open");
        is_ignored(
            &format!("looks: {}", "{a: ".repeat(15_000)),
            "a map in a map",
        );
    }

    /// What is anchored once can be used in several places, as in any YAML.
    #[test]
    fn what_is_written_once_can_be_used_again() {
        let (said, notes) = read_widget(
            "version: 1\nlooks:\n  gauge: &red { key_alarm: &dark '#300000', fill_alarm: '#ffffff' }\n  bar: *red\n  radar: { key_alarm: *dark }\n",
        );
        assert_eq!(notes, []);
        let dark = colour(0x30, 0, 0, 255);
        let red = [
            ("key_alarm", dark.clone()),
            ("fill_alarm", colour(255, 255, 255, 255)),
        ];
        assert_eq!(
            said.looks,
            looks(&[
                ("gauge", &red),
                ("bar", &red),
                ("radar", &[("key_alarm", dark)])
            ])
        );
    }

    /// A half with all of it in comments changes nothing, and there is nothing to mend.
    #[test]
    fn a_half_with_nothing_in_it_says_nothing() {
        let (said, notes) = read_widget("version: 1\nsettings:\nlooks:\n  radar:\n  # turn: 2s\n");
        assert_eq!(notes, []);
        assert_eq!(said.looks, looks(&[("radar", &[])]));
    }

    /// Nobody knows what a file that says no version means, nor one of another.
    #[test]
    fn a_file_without_its_version_is_not_used() {
        for text in [
            "",
            "# nothing yet\n",
            "looks: { radar: { turn: 2s } }\n",
            "version: 2\ncolours: {}\nlooks: { radar: { turn: 2s } }\n",
        ] {
            let (said, notes) = read_widget(text);
            assert_eq!(said, WidgetLooks::default(), "{text}");
            assert_eq!(notes, [WidgetNote::UnknownVersion], "{text}");
        }
    }

    /// As the Notepad of Windows saves it.
    #[test]
    fn a_file_of_windows_is_read() {
        let (said, notes) =
            read_widget("\u{feff}version: 1\r\nlooks:\r\n  radar:\r\n    turn: 2s\r\n");
        assert_eq!(notes, []);
        assert_eq!(said.looks, looks(&[("radar", &[("turn", millis(2000))])]));
    }

    /// However large, a number is one thing that is wrong, and not the whole file.
    #[test]
    fn a_number_nobody_can_count_leaves_the_rest() {
        for raw in ["3000000000", "-3000000000", "99999999999999999999999999"] {
            let (said, notes) =
                read_widget(&format!("version: 1\nsettings: {{ a: {raw}, b: 2 }}\n"));
            assert_eq!(
                said.settings,
                values(&[("b", ParamValue::Number(2))]),
                "{raw}"
            );
            let [WidgetNote::OutOfRange { at } | WidgetNote::WrongKind { at }] = &notes[..] else {
                panic!("{raw}: {notes:?}");
            };
            assert_eq!(at, "a");
        }
    }

    /// A name that nobody could read whole in a window is cut.
    #[test]
    fn a_name_without_an_end_is_told_by_its_beginning() {
        let long = "ñ".repeat(500);
        let (_, notes) = read_widget(&format!(
            "version: 1\n{long}: 1\nsettings: {{ {long}: 1 }}\nlooks: {{ {long}: {{}}, radar: {{ {long}: 2s }} }}\n"
        ));
        let cut = format!("{}…", "ñ".repeat(64));
        let expected = vec![
            WidgetNote::UnknownKey { at: cut.clone() },
            WidgetNote::UnknownSetting(cut.clone()),
            WidgetNote::UnknownLook(cut.clone()),
            WidgetNote::UnknownPart {
                look: "radar".into(),
                part: cut,
            },
        ];
        assert_eq!(sorted(notes), sorted(expected));
    }
}
