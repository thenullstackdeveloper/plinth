//! A part of a look written in the `widget.yaml` of somebody: only that changes, and the rest of the
//! file is as they wrote it, to the last byte.

use plinth_application::EditError;
use plinth_domain::WidgetLooks;

use super::*;

/// Each look with its parts in lines, and something of everything a file can have.
const LINES: &str = r##"# The colours of my panel.
version: 1

settings: { cpu_warn: 75 }   # before it is late

looks:
  # The one of the left.
  radar:
    signal: "#7dffa0"   # the green of the old ones
    signal_alarm: '#FF7A5C'
    # Slow.
    turn: 4s
    glow: "a thing of tomorrow"
  bar:
    fill: '#00d050'
# The end.
"##;

/// The same things, each look in one line.
const IN_A_LINE: &str = "version: 1\nlooks:\n  radar: { signal: \"#7dffa0\", signal_alarm: '#FF7A5C', turn: 4s, glow: \"a thing of tomorrow\" }   # the left\n  bar: { fill: '#00d050' }\nsettings:\n  cpu_warn: 75   # before it is late\n";

/// All of it in one line, and without an end to it.
const IN_ONE: &str = "{ version: 1, looks: { radar: { signal: \"#7dffa0\", signal_alarm: '#FF7A5C', turn: 4s, glow: \"a thing of tomorrow\" }, bar: { fill: '#00d050' } }, settings: { cpu_warn: 75 } }";

/// The brackets open in one line and close in another.
const BETWEEN: &str = "version: 1\nlooks: {\n  radar: {\n    signal: \"#7dffa0\",   # the green\n    signal_alarm: '#FF7A5C',\n    turn: 4s,\n    glow: \"a thing of tomorrow\"\n  },\n  # Mine.\n  bar: { fill: '#00d050' },\n}\nsettings: { cpu_warn: 75 }\n";

/// The four, as each system ends its lines, and as the Notepad of Windows begins them.
fn files() -> Vec<String> {
    let all = [LINES, IN_A_LINE, IN_ONE, BETWEEN];
    let ends = |text: &str| {
        let windows = text.replace('\n', "\r\n");
        [text.to_string(), format!("\u{feff}{windows}"), windows]
    };
    all.into_iter().flat_map(ends).collect()
}

fn put(text: &str, look: &str, part: &str, value: &PartValue) -> String {
    let after = with_part(text, &word(look), &word(part), Some(value));
    after.unwrap_or_else(|why| panic!("{look}.{part}: {why:?}\n{text}"))
}

fn take(text: &str, look: &str, part: &str) -> String {
    let after = with_part(text, &word(look), &word(part), None);
    after.unwrap_or_else(|why| panic!("{look}.{part}: {why:?}\n{text}"))
}

/// What the file says, and nothing of it is wrong but what Plinth does not know.
fn said(text: &str) -> WidgetLooks {
    let (said, notes) = read_widget(text);
    let known =
        |note: &WidgetNote| !matches!(note, WidgetNote::WrongKind { at } if at.ends_with(".glow"));
    let wrong: Vec<_> = notes.into_iter().filter(known).collect();
    assert_eq!(wrong, [], "{text}");
    said
}

/// What is in `after` in the place of `old`, which is once in `before`; everything else is the same.
fn in_the_place_of<'a>(before: &str, old: &str, after: &'a str) -> Option<&'a str> {
    let (head, tail) = before.split_once(old).unwrap();
    assert!(!tail.contains(old), "`{old}` is there twice");
    after.strip_prefix(head)?.strip_suffix(tail)
}

/// What `long` has that `short` does not, if it is in one piece and the rest is the same.
fn piece(short: &str, long: &str) -> Option<String> {
    let extra = long.len().checked_sub(short.len())?;
    let is_it = |at: &usize| {
        short.is_char_boundary(*at)
            && long.is_char_boundary(at + extra)
            && long.starts_with(&short[..*at])
            && long.ends_with(&short[*at..])
    };
    let at = (0..=short.len()).find(is_it)?;
    Some(long[at..at + extra].to_string())
}

/// The comments of `text`, in their order.
fn comments(text: &str) -> Vec<&str> {
    let lines = text.lines().filter_map(|line| {
        // None of these files has a ` #` in a value.
        let at = match line.trim_start().starts_with('#') {
            true => line.find('#'),
            false => line.find(" #").map(|at| at + 1),
        };
        at.map(|at| line[at..].trim_end())
    });
    lines.collect()
}

/// Whether every line of `text` ends as in `like`.
fn ends_as(text: &str, like: &str) {
    let windows = like.contains("\r\n");
    let bare = text.matches('\n').count() - text.matches("\r\n").count();
    assert_eq!(
        text.contains('\r'),
        windows && text.contains('\n'),
        "{text:?}"
    );
    assert!(!windows || bare == 0, "{text:?}");
    assert_eq!(text.starts_with('\u{feff}'), like.starts_with('\u{feff}'));
    assert_eq!(
        text.matches('\u{feff}').count(),
        usize::from(like.starts_with('\u{feff}'))
    );
}

const RED: (u8, u8, u8, u8) = (0xff, 0x20, 0x30, 255);

fn red() -> PartValue {
    colour(RED.0, RED.1, RED.2, RED.3)
}

// --- One that is there ---

/// A colour, a time and one that is another kind of thing now: in its place, and nothing else.
#[test]
fn a_part_changes_in_its_place() {
    for text in files() {
        for (part, old, value) in [
            ("signal", "\"#7dffa0\"", red()),
            ("signal", "\"#7dffa0\"", colour(1, 2, 3, 0x80)),
            ("signal_alarm", "'#FF7A5C'", red()),
            ("turn", "4s", millis(2500)),
            ("turn", "4s", millis(20_000)),
        ] {
            let after = put(&text, "radar", part, &value);
            let new = in_the_place_of(&text, old, &after);
            assert!(new.is_some_and(|new| !new.contains('\n')), "{after}");
            let mut wanted = said(&text);
            let radar = wanted.looks.get_mut(&word("radar")).unwrap();
            radar.insert(word(part), value.clone());
            assert_eq!(said(&after), wanted, "{after}");
            ends_as(&after, &text);
        }
    }
}

/// The value it has already is no change: the file is the same, however it writes it.
#[test]
fn the_value_it_has_changes_nothing() {
    for text in files() {
        for (look, part, value) in [
            ("radar", "signal", colour(0x7d, 0xff, 0xa0, 255)),
            ("radar", "signal_alarm", colour(0xff, 0x7a, 0x5c, 255)),
            ("radar", "turn", millis(4000)),
            ("bar", "fill", colour(0, 0xd0, 0x50, 255)),
        ] {
            assert_eq!(put(&text, look, part, &value), text, "{look}.{part}");
        }
        // Nor is to take away what is not there, of a look that is and of one that is not.
        assert_eq!(take(&text, "radar", "mark"), text);
        assert_eq!(take(&text, "gauge", "fill"), text);
    }
}

/// What is wrong there gives its place too, whatever it is.
#[test]
fn a_part_that_is_wrong_is_put_right() {
    for wrong in ["red", "'#fff'", "[1, 2]", "{ a: 1 }", "7", "", "~"] {
        for end in ["\n", "\r\n"] {
            let text = format!(
                "version: 1\nlooks:\n  radar:\n    signal: {wrong}   # not a colour\n    turn: 4s\n"
            );
            let text = text.replace('\n', end);
            let after = put(&text, "radar", "signal", &red());
            let parts = &said(&after).looks[&word("radar")];
            assert_eq!(parts[&word("signal")], red(), "{wrong}: {after}");
            assert_eq!(parts[&word("turn")], millis(4000), "{wrong}: {after}");
            assert_eq!(comments(&after), ["# not a colour"], "{wrong}: {after}");
            ends_as(&after, &text);
        }
    }
}

// --- One that is not there ---

/// In a look that has others: one piece more, and every byte there was is still there.
#[test]
fn a_part_more_goes_with_those_of_its_look() {
    for text in files() {
        for (look, part, value) in [
            ("radar", "mark", red()),
            ("radar", "glass", image("glass.webp")),
            ("bar", "fill_alarm", red()),
            ("bar", "glass_alarm", image("alarm/red.png")),
        ] {
            let after = put(&text, look, part, &value);
            let more = piece(&text, &after).unwrap_or_else(|| panic!("{after}"));
            assert!(more.contains(part), "{more:?}");
            let mut wanted = said(&text);
            let parts = wanted.looks.get_mut(&word(look)).unwrap();
            parts.insert(word(part), value);
            assert_eq!(said(&after), wanted, "{after}");
            ends_as(&after, &text);
            // And taken away it is as it was before.
            assert_eq!(take(&after, look, part), text, "{after}");
        }
    }
}

/// A look that is not there is one piece more too, and it goes with its only part.
#[test]
fn a_look_more_goes_with_the_others() {
    for text in files() {
        let after = put(&text, "gauge", "fill", &red());
        let more = piece(&text, &after).unwrap_or_else(|| panic!("{after}"));
        assert!(more.contains("gauge") && more.contains("fill"), "{more:?}");
        let mut wanted = said(&text);
        wanted
            .looks
            .insert(word("gauge"), parts(&[("fill", red())]));
        assert_eq!(said(&after), wanted, "{after}");
        ends_as(&after, &text);
        assert_eq!(take(&after, "gauge", "fill"), text, "{after}");
    }
}

/// With nothing of the looks written, or only their name: what the file says besides stays.
#[test]
fn a_file_without_looks_has_them() {
    for looks in [
        "",
        "looks: {}\n",
        "looks: {}   # none yet\n",
        "looks:\n",
        "looks: ~\n",
        "looks: { radar: {} }\n",
        "looks: { radar: }\n",
        "looks:\n  radar: {}\n",
        "looks:\n  radar:\n",
        "looks:\n  # turn: 2s\n  radar:\n  # mark: red\n",
    ] {
        for (before, after_it) in [
            ("version: 1\n", ""),
            (
                "# Mine.\nversion: 1   # the first\nsettings: { cpu_warn: 75 }\n",
                "",
            ),
            ("version: 1\n", "settings:\n  cpu_warn: 75   # before\n"),
        ] {
            for end in ["\n", "\r\n"] {
                let text = format!("{before}{looks}{after_it}").replace('\n', end);
                let after = put(&text, "radar", "signal", &red());
                let mut wanted = said(&text);
                wanted.looks = looks_of_red();
                assert_eq!(said(&after), wanted, "{text}\n{after}");
                assert_eq!(comments(&after), comments(&text), "{text}\n{after}");
                let (head, tail) = (before.replace('\n', end), after_it.replace('\n', end));
                assert!(after.starts_with(&head), "{after}");
                assert!(after.contains(tail.trim_end()), "{after}");
                ends_as(&after, &text);
            }
        }
    }
}

fn looks_of_red() -> BTreeMap<Word, BTreeMap<Word, PartValue>> {
    looks(&[("radar", &[("signal", red())])])
}

/// Without a last line that ends, nothing is joined to it.
#[test]
fn a_file_that_does_not_end_its_last_line_is_added_to() {
    for text in [
        "version: 1",
        "version: 1   # one",
        "version: 1\nlooks:\n  radar:\n    turn: 4s",
        "version: 1\r\nlooks:\r\n  radar:\r\n    turn: 4s   # slow",
        "version: 1\nlooks: { radar: { turn: 4s } }",
    ] {
        let after = put(text, "radar", "signal", &red());
        assert_eq!(
            said(&after).looks[&word("radar")][&word("signal")],
            red(),
            "{after}"
        );
        assert_eq!(comments(&after), comments(text), "{after}");
    }
}

/// There is no file yet: it is a whole one, which a person can go on with.
#[test]
fn the_first_part_makes_the_file() {
    for (value, part) in [
        (red(), "signal"),
        (millis(2500), "turn"),
        (image("glass.webp"), "glass"),
    ] {
        let text = put("", "radar", part, &value);
        assert!(text.starts_with("version: 1\n"), "{text}");
        assert!(text.ends_with('\n') && !text.contains('\r'), "{text:?}");
        let all = said(&text);
        assert_eq!(all.looks, looks(&[("radar", &[(part, value)])]), "{text}");
        assert_eq!(all.settings, BTreeMap::new());
        // Each thing in its line, as the guide of the templates writes it.
        assert!(text.contains("\nlooks:\n"), "{text}");
        assert!(text.contains(&format!("\n    {part}: ")), "{text}");
        assert_eq!(take(&text, "radar", part), "", "and it goes with it");
    }
}

// --- One that goes ---

/// With others beside it, it goes alone: one piece less, and every comment that fills a line stays.
#[test]
fn a_part_goes_and_the_rest_stays() {
    for text in files() {
        for part in ["signal", "signal_alarm", "turn"] {
            let after = take(&text, "radar", part);
            let gone = piece(&after, &text).unwrap_or_else(|| panic!("{part}: {after}"));
            assert!(gone.contains(part), "{gone:?}");
            let mut wanted = said(&text);
            let radar = wanted.looks.get_mut(&word("radar")).unwrap();
            radar.remove(&word(part)).unwrap();
            assert_eq!(said(&after), wanted, "{after}");
            assert!(after.contains("a thing of tomorrow"), "{after}");
            let stays = |text: &str| -> Vec<String> {
                let lines = text.lines().map(str::trim);
                let lines = lines.filter(|line| line.starts_with('#'));
                lines.map(str::to_string).collect()
            };
            assert_eq!(stays(&after), stays(&text), "{part}: {after}");
            ends_as(&after, &text);
        }
    }
}

/// The last one Plinth knows leaves what it does not know where it was; and the last one of a look
/// takes the look with it.
#[test]
fn what_plinth_does_not_know_is_not_taken_away() {
    for text in files() {
        let mut left = text.clone();
        for part in ["turn", "signal", "signal_alarm"] {
            left = take(&left, "radar", part);
        }
        assert!(left.contains("glow: \"a thing of tomorrow\""), "{left}");
        let without = take(&left, "bar", "fill");
        assert!(!without.contains("bar"), "{without}");
        assert!(
            without.contains("glow: \"a thing of tomorrow\""),
            "{without}"
        );
        assert_eq!(said(&without).settings, said(&text).settings, "{without}");
        ends_as(&without, &text);
    }
}

/// The limits of the template are of its author: with nothing else, the file is theirs.
#[test]
fn the_limits_stay_when_every_part_goes() {
    for limits in [
        "settings: { cpu_warn: 75, cpu_alarm: 90 }   # mine\n",
        "settings:\n  # Late.\n  cpu_warn: 75\n  cpu_alarm: 90\n",
    ] {
        for end in ["\n", "\r\n"] {
            let whole = |parts: &str| {
                [
                    format!("version: 1\n{limits}{parts}"),
                    format!("version: 1\n{parts}{limits}"),
                ]
                .map(|text| text.replace('\n', end))
            };
            let bare = format!("version: 1\n{limits}").replace('\n', end);
            for parts in [
                "looks: { radar: { turn: 2s } }\n",
                "looks:\n  radar: { turn: 2s }\n",
                "looks:\n  radar:\n    turn: 2s\n",
            ] {
                for text in whole(parts) {
                    assert_eq!(take(&text, "radar", "turn"), bare, "{text}");
                }
            }
        }
    }
}

/// With nothing left to be said there is no file. What somebody wrote in it for people is not nothing,
/// nor is what Plinth does not understand.
#[test]
fn a_file_with_nothing_left_is_empty() {
    for text in [
        "version: 1\nlooks:\n  radar:\n    turn: 2s\n",
        "version: 1\nlooks: { radar: { turn: 2s } }\n",
        "looks: { radar: { turn: 2s } }\nversion: 1\n",
        "version: 1\r\nlooks:\r\n  radar: { turn: 2s }\r\n",
        "\u{feff}version: 1\r\nlooks:\r\n  radar: { turn: 2s }\r\n",
        "{ version: 1, looks: { radar: { turn: 2s } } }",
        "version: 1\nsettings: {}\nlooks: { bar: {}, radar: { turn: 2s } }\n",
    ] {
        assert_eq!(take(text, "radar", "turn"), "", "{text}");
    }
    for (kept, text) in [
        (
            "# Mine.",
            "# Mine.\nversion: 1\nlooks: { radar: { turn: 2s } }\n",
        ),
        (
            "# One.",
            "version: 1   # One.\nlooks: { radar: { turn: 2s } }\n",
        ),
        (
            "# Mine.",
            "version: 1\nlooks:\n  # Mine.\n  radar:\n    turn: 2s\n",
        ),
        (
            "colours: 3",
            "version: 1\ncolours: 3\nlooks: { radar: { turn: 2s } }\n",
        ),
    ] {
        let after = take(text, "radar", "turn");
        assert!(
            after.contains(kept) && after.contains("version: 1"),
            "{text}\n{after}"
        );
        let (said, _) = read_widget(&after);
        assert!(said.looks.values().all(BTreeMap::is_empty), "{after}");
    }
}

// --- One that cannot be changed ---

/// With `&` or `*` a change in one place would be one in others: it is said, whatever is asked.
#[test]
fn a_file_with_shortcuts_is_only_changed_by_hand() {
    for text in [
        "version: 1\nlooks:\n  gauge: &red { fill: '#300000' }\n  bar: *red\n",
        "version: 1\nlooks:\n  radar: { signal: &green '#7dffa0', mark: *green }\n",
        "version: 1\nlooks:\n  radar: { signal: &green '#7dffa0' }\n",
    ] {
        for value in [Some(red()), None] {
            let after = with_part(text, &word("radar"), &word("signal"), value.as_ref());
            assert_eq!(after, Err(EditError::Shortcuts), "{text}");
        }
    }
}

/// Nor is one that is not read written over, as if there were nothing in it: what it says may be half
/// an hour of somebody.
#[test]
fn a_file_that_is_not_read_is_not_written() {
    for text in [
        "version: 1\nlooks: {\n",
        "version: 1\nlooks: { radar: { turn: 2s, turn: 3s } }\n",
        "version: 2\nlooks: { radar: { turn: 2s } }\n",
        "version: '1'\nlooks: { radar: { turn: 2s } }\n",
        "looks: { radar: { turn: 2s } }\n",
        "# nothing yet\n",
        "- version: 1\n",
        "radar\n",
    ] {
        for value in [Some(red()), None] {
            let after = with_part(text, &word("radar"), &word("signal"), value.as_ref());
            assert!(after.is_err(), "{text}: {after:?}");
        }
    }
    // Nor one where what has to be a map is another thing.
    for text in [
        "version: 1\nlooks: radar\n",
        "version: 1\nlooks: [radar]\n",
        "version: 1\nlooks: { radar: 3 }\n",
    ] {
        let after = with_part(text, &word("radar"), &word("signal"), Some(&red()));
        assert!(after.is_err(), "{text}: {after:?}");
    }
}

/// One that would not be read again, being too large, is not given: every colour would go at once.
#[test]
fn a_file_is_not_made_larger_than_what_is_read() {
    let most = usize::try_from(MAX_WIDGET_FILE).unwrap();
    let text = "version: 1\nlooks: { radar: { turn: 2s } }\n";
    let filled = |bytes: usize| format!("{text}# {}\n", "x".repeat(bytes - text.len() - 3));
    for (bytes, fits) in [(most - 200, true), (most, false)] {
        let text = filled(bytes);
        assert_eq!(text.len(), bytes);
        let after = with_part(&text, &word("radar"), &word("signal"), Some(&red()));
        assert_eq!(after.is_ok(), fits, "{bytes}");
    }
    // To take something away is always possible.
    assert!(with_part(&filled(most), &word("radar"), &word("turn"), None).is_ok());
}

// --- All of them ---

/// Every part of Performance Meter, in each of the files, put and taken away: nothing but it changes.
#[test]
fn every_part_of_plinth_is_put_and_taken_away() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let card = std::fs::read_to_string(repo.join("plugins/performance-meter/plugin.json")).unwrap();
    let card: Value = serde_json::from_str(&card).unwrap();
    let mut seen = 0;
    for look in card["looks"].as_array().unwrap() {
        let id = look["id"].as_str().unwrap();
        for part in look["parts"].as_array().unwrap() {
            let name = part["id"].as_str().unwrap();
            let value = match part["type"].as_str().unwrap() {
                "colour" => red(),
                "image" => image("new/glass-2.webp"),
                _ => millis(1000),
            };
            for text in files() {
                let after = put(&text, id, name, &value);
                let mut wanted = said(&text);
                let own = wanted.looks.entry(word(id)).or_default();
                own.insert(word(name), value.clone());
                assert_eq!(said(&after), wanted, "{id}.{name}: {after}");
                assert_eq!(comments(&after), comments(&text), "{id}.{name}: {after}");

                let without = take(&after, id, name);
                let own = wanted.looks.get_mut(&word(id)).unwrap();
                own.remove(&word(name)).unwrap();
                wanted.looks.retain(|_, parts| !parts.is_empty());
                assert_eq!(said(&without), wanted, "{id}.{name}: {without}");
                seen += 1;
            }
        }
    }
    assert!(seen >= 12 * 30, "{seen}");
}
