//! Performance Meter as Plinth installs it: its card, its looks and its brain,
//! the compiled one, in `plugins/performance-meter/`.

use std::path::PathBuf;
use std::process::Command;

use plinth_application::{resolve, PartKind, SettingKind, WidgetCard, WidgetRead, Widgets};
use plinth_domain::testing::{choice, values, word};
use plinth_domain::theme::Tone;
use plinth_domain::{
    LanguageTag, Level, MemoryUse, ParamValue, Readings, Values, WidgetAnswer, WidgetAsk,
    WidgetName, WidgetValue,
};
use plinth_infra::plugins::WasmWidgets;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn name() -> WidgetName {
    WidgetName::new("performance-meter").unwrap()
}

/// The widgets Plinth comes with. Says first which file is missing, if one is.
fn plinths_own() -> WasmWidgets {
    for file in ["plugin.json", "brain.wasm", "looks/radar.svg"] {
        let path = format!("plugins/performance-meter/{file}");
        assert!(repo().join(&path).is_file(), "{path} is not there");
    }
    WasmWidgets::builtin(&repo())
}

fn card(widgets: &WasmWidgets) -> WidgetCard {
    let card = widgets.card(&name()).expect("its card is good");
    (*card).clone()
}

/// What it answers to `measure` of what was read, with what it comes with.
fn asked(measure: &str, readings: Readings) -> WidgetAnswer {
    let widgets = plinths_own();
    let nothing = Values::new();
    let ask = WidgetAsk {
        name: name(),
        params: values(&[("measure", choice(measure)), ("unit", choice("percent"))]),
        settings: resolve(&card(&widgets), &nothing, &nothing).values,
        readings,
    };
    widgets
        .ask(&ask)
        .unwrap_or_else(|why| panic!("{measure}, {readings:?}: {why:?}"))
}

fn cpu(load: u8) -> WidgetAnswer {
    let readings = Readings {
        cpu: Some(load),
        // Read too, and another number: the one shown is the one measured.
        memory: Some(memory_of(33)),
    };
    asked("cpu", readings)
}

fn memory_of(percent: u64) -> MemoryUse {
    const GIB: u64 = 1024 * 1024 * 1024;
    MemoryUse {
        total_bytes: 100 * GIB,
        available_bytes: (100 - percent) * GIB,
    }
}

fn memory(percent: u64) -> WidgetAnswer {
    let readings = Readings {
        cpu: Some(33),
        memory: Some(memory_of(percent)),
    };
    asked("memory", readings)
}

/// Its value, its level, and how many dots it shows and which is the red one.
fn seen(answer: &WidgetAnswer) -> (Option<WidgetValue>, Level, i32, i32) {
    (
        answer.value,
        answer.level,
        answer.numbers[&word("points")],
        answer.numbers[&word("mark")],
    )
}

/// C2, C3, C4 and C5 with the CPU.
#[test]
fn the_cpu_warns_at_70_and_is_in_alarm_at_80() {
    for (load, level, points, mark) in [
        (0, Level::Ok, 0, 0),
        (9, Level::Ok, 0, 0),
        (10, Level::Ok, 1, 0),
        (46, Level::Ok, 4, 0),
        (69, Level::Ok, 6, 0),
        (70, Level::Warn, 7, 7),
        (79, Level::Warn, 7, 7),
        (80, Level::Alarm, 8, 0),
        (100, Level::Alarm, 10, 0),
    ] {
        let answer = cpu(load);
        assert_eq!(
            seen(&answer),
            (Some(WidgetValue::Percent(load)), level, points, mark),
            "{load}"
        );
        assert_eq!(answer.numbers[&word("fill")], i32::from(load), "{load}");
    }
}

/// C3, C4 and C5 with the memory.
#[test]
fn the_memory_warns_at_85_and_is_in_alarm_at_95() {
    for (percent, level, points, mark) in [
        (61, Level::Ok, 6, 0),
        (84, Level::Ok, 8, 0),
        (85, Level::Warn, 8, 8),
        (94, Level::Warn, 9, 8),
        (95, Level::Alarm, 9, 0),
    ] {
        let value = Some(WidgetValue::Percent(percent as u8));
        assert_eq!(
            seen(&memory(percent)),
            (value, level, points, mark),
            "{percent}"
        );
    }
}

/// The dot that turns red is that of the warning there is, one at the least.
#[test]
fn the_red_dot_is_that_of_the_warning() {
    let widgets = plinths_own();
    let card = card(&widgets);
    for (warn, load, mark) in [(85, 91, 8), (40, 74, 4), (10, 12, 1), (5, 6, 1)] {
        let mut settings = resolve(&card, &Values::new(), &Values::new()).values;
        settings.insert(word("cpu_warn"), ParamValue::Number(warn));
        settings.insert(word("cpu_alarm"), ParamValue::Number(99));
        let ask = WidgetAsk {
            name: name(),
            params: values(&[("measure", choice("cpu")), ("unit", choice("percent"))]),
            settings,
            readings: Readings {
                cpu: Some(load),
                memory: None,
            },
        };
        let answer = widgets.ask(&ask).unwrap();
        assert_eq!(answer.level, Level::Warn, "{warn}");
        assert_eq!(answer.numbers[&word("mark")], mark, "{warn}");
    }
}

/// C8: nothing in the drawing and no number, which is not a zero.
#[test]
fn what_cannot_be_read_has_no_value() {
    for (measure, readings) in [
        ("cpu", Readings::default()),
        ("memory", Readings::default()),
        (
            "cpu",
            Readings {
                cpu: None,
                memory: Some(memory_of(90)),
            },
        ),
        (
            "memory",
            Readings {
                cpu: Some(90),
                memory: None,
            },
        ),
    ] {
        let answer = asked(measure, readings);
        assert_eq!(seen(&answer), (None, Level::Ok, 0, 0), "{measure}");
        assert_eq!(answer.numbers[&word("fill")], 0, "{measure}");
    }
}

#[test]
fn its_card_says_what_it_reads_and_what_can_be_changed() {
    let card = card(&plinths_own());

    assert_eq!(card.author, "Plinth");
    assert_eq!(card.title[&LanguageTag::english()], "Performance Meter");
    assert_eq!(card.reads, vec![WidgetRead::Cpu, WidgetRead::Memory]);
    let params: Vec<(&str, Vec<&str>, &str)> = card
        .params
        .iter()
        .map(|param| match &param.kind {
            SettingKind::Choice { of, default } => (
                param.id.as_str(),
                of.iter().map(|(option, _)| option.as_str()).collect(),
                default.as_str(),
            ),
            other => panic!("{}: {other:?}", param.id.as_str()),
        })
        .collect();
    assert_eq!(
        params,
        vec![
            ("measure", vec!["cpu", "memory"], "cpu"),
            ("unit", vec!["percent", "gb"], "percent"),
        ]
    );
    let limits: Vec<(&str, i32, bool, Option<&str>)> = card
        .settings
        .iter()
        .map(|setting| match setting.kind {
            SettingKind::Number {
                default, percent, ..
            } => (
                setting.id.as_str(),
                default,
                percent,
                setting.below.as_ref().map(|below| below.as_str()),
            ),
            ref other => panic!("{}: {other:?}", setting.id.as_str()),
        })
        .collect();
    assert_eq!(
        limits,
        vec![
            ("cpu_warn", 70, true, Some("cpu_alarm")),
            ("cpu_alarm", 80, true, None),
            ("memory_warn", 85, true, Some("memory_alarm")),
            ("memory_alarm", 95, true, None),
        ]
    );
}

/// C3 and C4: what is red is so because its card takes it from the tone `danger`,
/// and the drawing from its border: the icon of that tone is nearly white.
#[test]
fn what_is_red_in_the_radar_is_of_the_tone_danger() {
    let card = card(&plinths_own());
    let colours: Vec<(&str, bool, String, Option<Tone>)> = card.looks[0]
        .parts
        .iter()
        .filter_map(|part| match &part.kind {
            PartKind::Colour { from, tone } => {
                Some((part.id.as_str(), part.on_key, from.to_string(), *tone))
            }
            _ => None,
        })
        .collect();
    let of = |id, on_key, from: &str, tone| (id, on_key, from.to_string(), tone);
    let danger = Some(Tone::Danger);
    assert_eq!(
        colours,
        vec![
            of("signal", false, "color.button.icon.rest", None),
            of("signal_alarm", false, "color.button.border", danger),
            of("mark", false, "color.button.border", danger),
            of("key_alarm", true, "color.button.background.rest", danger),
            of("text_alarm", true, "color.button.text.rest", danger),
            of("border_alarm", true, "color.button.border", danger),
        ]
    );
}

/// C2: it goes round once every four seconds, and its warning is only a dot.
#[test]
fn the_radar_turns_every_four_seconds() {
    let widgets = plinths_own();
    let card = card(&widgets);
    let radar = &card.looks[0];
    assert_eq!(radar.id.as_str(), "radar", "the one without a `look`");
    assert!(!radar.warn_key);
    let turn = radar.parts.iter().find(|part| part.id.as_str() == "turn");
    let turn = turn.expect("its turn can be changed");
    assert!(
        matches!(
            turn.kind,
            PartKind::Time {
                default_ms: 4000,
                ..
            }
        ),
        "{:?}",
        turn.kind
    );
    let ids: Vec<&str> = radar.parts.iter().map(|part| part.id.as_str()).collect();
    for part in [
        "signal",
        "signal_alarm",
        "mark",
        "key_alarm",
        "text_alarm",
        "border_alarm",
        "glass",
        "glass_alarm",
    ] {
        assert!(ids.contains(&part), "{part} is not in {ids:?}");
    }
    for look in &card.looks {
        assert!(widgets.look(&name(), &look.id).is_some(), "{:?}", look.id);
    }
}

/// `brain.wasm` is versioned, so it is compiled again and compared. Needs the
/// compiler: `npm ci` in `plugins/`. CI runs it with `--ignored`.
#[test]
#[ignore = "compiles the brain again: `npm --prefix plugins ci`, and then `cargo test -p plinth-infra --test plugins -- --ignored`"]
fn the_versioned_brain_is_the_one_its_source_makes() {
    let plugins = repo().join("plugins");
    let out = std::env::temp_dir().join(format!("plinth-brain-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();

    let made = Command::new("node")
        .arg("build.mjs")
        .arg(&out)
        .current_dir(&plugins)
        .output()
        .expect("node runs");

    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let made = std::fs::read(out.join("performance-meter").join("brain.wasm")).unwrap();
    let versioned = std::fs::read(plugins.join("performance-meter").join("brain.wasm")).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    assert!(
        made == versioned,
        "plugins/performance-meter/brain.wasm is not what brain.ts makes: run `node plugins/build.mjs`"
    );
}
