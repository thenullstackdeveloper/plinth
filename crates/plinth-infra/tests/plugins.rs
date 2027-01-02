//! Performance Meter as Plinth installs it: its card, its looks and its brain,
//! the compiled one, in `plugins/performance-meter/`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;

use plinth_application::{
    drawing_colours, look_failures, resolve, LookCard, PartKind, SettingKind, Shape, WidgetCard,
    WidgetRead, Widgets,
};
use plinth_domain::testing::{choice, values, word};
use plinth_domain::theme::Tone;
use plinth_domain::{
    contrast, LanguageTag, Level, MemoryUse, ParamValue, Readings, Rgba8, Srgb8, ThemeOverrides,
    TokenPath, TokenValue, Values, WidgetAnswer, WidgetAsk, WidgetName, WidgetValue,
};
use plinth_infra::design_tokens::embedded_catalog;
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

/// What it answers to `measure` of what was read, in percent and with what it comes
/// with.
fn asked(measure: &str, readings: Readings) -> WidgetAnswer {
    asked_in("percent", measure, readings)
}

/// [`asked`], with its number in `unit`.
fn asked_in(unit: &str, measure: &str, readings: Readings) -> WidgetAnswer {
    let widgets = plinths_own();
    let nothing = Values::new();
    let ask = WidgetAsk {
        name: name(),
        params: values(&[("measure", choice(measure)), ("unit", choice(unit))]),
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

/// C7: only the number is another. The drawing and the limits go in percent.
#[test]
fn the_memory_in_gigabytes_is_drawn_as_its_percent() {
    const GIB: u64 = 1024 * 1024 * 1024;
    // 19.5 of 31.9 GB, as a computer of 32 has them.
    let usual = MemoryUse {
        total_bytes: 319 * GIB / 10,
        available_bytes: 319 * GIB / 10 - 195 * GIB / 10,
    };
    for (memory, tenths, level) in [
        (usual, 195, Level::Ok),
        (memory_of(0), 0, Level::Ok),
        (memory_of(84), 840, Level::Ok),
        (memory_of(85), 850, Level::Warn),
        (memory_of(95), 950, Level::Alarm),
        (memory_of(100), 1000, Level::Alarm),
    ] {
        let readings = Readings {
            cpu: Some(33),
            memory: Some(memory),
        };
        let percent = asked("memory", readings);
        let gigabytes = asked_in("gb", "memory", readings);
        assert_eq!(
            gigabytes,
            WidgetAnswer {
                value: Some(WidgetValue::GigabyteTenths(tenths)),
                ..percent.clone()
            },
            "{tenths}"
        );
        assert_eq!(gigabytes.level, level, "{tenths}");
        let fill = i32::from(memory.percent());
        assert_eq!(gigabytes.numbers[&word("fill")], fill, "{tenths}");
        assert_eq!(percent.value, Some(WidgetValue::Percent(memory.percent())));
    }
    // The processor has no gigabytes, whatever its button asks for.
    let readings = Readings {
        cpu: Some(46),
        memory: Some(usual),
    };
    assert_eq!(asked_in("gb", "cpu", readings), asked("cpu", readings));
    // And what cannot be read is no gigabytes either.
    let unread = asked_in("gb", "memory", Readings::default());
    assert_eq!(seen(&unread), (None, Level::Ok, 0, 0));
}

/// C6: whatever the warning is, the two lines of a gauge and of a bar are told.
#[test]
fn the_limits_are_told_to_the_drawing() {
    let limits = |answer: &WidgetAnswer| ["warn", "alarm"].map(|id| answer.numbers[&word(id)]);
    assert_eq!(limits(&cpu(46)), [70, 80]);
    assert_eq!(limits(&memory(46)), [85, 95]);
    assert_eq!(limits(&asked("cpu", Readings::default())), [70, 80]);
}

/// The look `id` of the card.
fn look_in<'a>(card: &'a WidgetCard, id: &str) -> &'a LookCard {
    let look = card.looks.iter().find(|look| look.id.as_str() == id);
    look.unwrap_or_else(|| panic!("there is no look `{id}`"))
}

#[test]
fn it_comes_with_a_radar_a_gauge_and_a_bar() {
    let card = card(&plinths_own());
    let looks: Vec<_> = card
        .looks
        .iter()
        .map(|look| (look.id.as_str(), look.shape, look.warn_key, look.beats))
        .collect();
    assert_eq!(
        looks,
        [
            // The warning of the radar is its dot; and only its edge beats in the alarm.
            ("radar", Shape::Square, false, true),
            ("gauge", Shape::Square, true, false),
            ("bar", Shape::Wide, true, false),
        ]
    );
}

/// C6: what fills changes with each level, and so do the background, the text and
/// the border of the key, which are those of the tones. The two lines are of the
/// colour of the text, which is told from its key in every theme.
#[test]
fn the_gauge_and_the_bar_change_with_each_level() {
    let card = card(&plinths_own());
    for id in ["gauge", "bar"] {
        let look = look_in(&card, id);
        let of = |part: &str| {
            let found = look.parts.iter().find(|one| one.id.as_str() == part);
            let found = found.unwrap_or_else(|| panic!("`{id}` has no `{part}`"));
            (found.on_key, found.kind.clone())
        };
        for (part, toned) in [
            ("fill", None),
            ("fill_warn", Some(Tone::Warning)),
            ("fill_alarm", Some(Tone::Danger)),
        ] {
            let (on_key, kind) = of(part);
            assert!(!on_key, "{id}, {part}");
            assert!(
                matches!(kind, PartKind::Colour { tone, .. } if tone == toned),
                "{id}, {part}: {kind:?}"
            );
        }
        for (level, toned) in [("warn", Tone::Warning), ("alarm", Tone::Danger)] {
            for (part, token) in [
                ("key", "color.button.background.rest"),
                ("text", "color.button.text.rest"),
                ("border", "color.button.border"),
            ] {
                let part = format!("{part}_{level}");
                let (on_key, kind) = of(&part);
                assert!(on_key, "{id}, {part}");
                assert!(
                    matches!(&kind, PartKind::Colour { from, tone } if from.as_str() == token && *tone == Some(toned)),
                    "{id}, {part}: {kind:?}"
                );
            }
        }
        for part in ["glass", "glass_warn", "glass_alarm"] {
            assert_eq!(of(part), (true, PartKind::Image), "{id}");
        }
    }
}

/// C43: a picture for each level that changes the key, in the order of the levels, and each called
/// another thing in every language. The warning of the radar does not change its key.
#[test]
fn there_is_a_picture_for_each_level_that_changes_the_key() {
    let card = card(&plinths_own());
    for (id, wanted) in [
        ("radar", &["glass", "glass_alarm"][..]),
        ("gauge", &["glass", "glass_warn", "glass_alarm"]),
        ("bar", &["glass", "glass_warn", "glass_alarm"]),
    ] {
        let all = look_in(&card, id).parts.iter();
        let images: Vec<_> = all.filter(|part| part.kind == PartKind::Image).collect();
        let ids: Vec<&str> = images.iter().map(|part| part.id.as_str()).collect();
        assert_eq!(ids, wanted, "{id}");
        assert_eq!(images[0].label.len(), 10, "{id}");
        for language in images[0].label.keys() {
            let said: BTreeSet<&str> = images
                .iter()
                .map(|part| part.label[language].as_str())
                .collect();
            assert_eq!(said.len(), wanted.len(), "{id}, {language:?}: {said:?}");
        }
    }
}

/// C10: with the colours each theme gives it, on a key of any tone, at rest and as
/// it is touched, in each level.
#[test]
fn every_drawing_is_told_from_its_key_in_every_theme_and_tone() {
    let card = card(&plinths_own());
    let catalog = embedded_catalog().expect("the tokens are good");
    let (mut measured, mut failures) = (0, Vec::new());
    for name in catalog.theme_names() {
        let theme = catalog.resolve_with(name, vec![]).expect("it is a theme");
        for tone in std::iter::once(None).chain(Tone::ALL.map(Some)) {
            for id in ["radar", "gauge", "bar"] {
                measured += 1;
                let (style, parts) = (ThemeOverrides::default(), [].into());
                for short in look_failures(&theme, &style, tone, look_in(&card, id), &parts) {
                    // The dot of the warning is there only then.
                    if short.part.as_str() == "mark" && short.level != Level::Warn {
                        continue;
                    }
                    failures.push(format!(
                        "theme `{name}`, tone `{}`, {id}, {:?}: `{}` is {:.2}:1",
                        tone.map_or("none", Tone::as_str),
                        short.level,
                        short.part.as_str(),
                        short.ratio
                    ));
                }
            }
        }
    }
    assert_eq!(measured, 6 * 13 * 3, "every theme, with each tone and none");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// C10: as it is painted, on a key with a colour of its own too; and what is red for
/// the warning and the alarm is red to the eye wherever it is put.
#[test]
fn what_is_painted_is_told_from_its_key_and_its_red_stays_red() {
    const KEY: &str = "color.button.background.rest";
    const TOUCHED: &str = "color.button.background.pressed";
    let is_red = |c: Rgba8| {
        let [r, g, b] = [c.r, c.g, c.b].map(i32::from);
        r >= 120 && r - g >= 50 && r - b >= 50
    };
    let card = card(&plinths_own());
    let catalog = embedded_catalog().expect("the tokens are good");
    let (mut changed, mut wrong) = (0, Vec::new());
    for name in catalog.theme_names() {
        let theme = catalog.resolve_with(name, vec![]).expect("it is a theme");
        let colour = |own: &ThemeOverrides, token: &str| {
            let value = own.get(token).or_else(|| theme.get(token));
            match value.expect("every theme has it") {
                TokenValue::Color(colour) => *colour,
                other => panic!("{token}: {other:?}"),
            }
        };
        let page = colour(&ThemeOverrides::default(), "color.panel.background");
        let page = page.opaque().expect("the page is solid");
        let light = [KEY, TOUCHED].map(|token| {
            let white = Srgb8 {
                r: 240,
                g: 240,
                b: 240,
            };
            (
                TokenPath::new(token).unwrap(),
                TokenValue::Color(white.into()),
            )
        });
        let light: ThemeOverrides = light.into_iter().collect();
        let owns = std::iter::once(None)
            .chain(Tone::ALL.map(Some))
            .map(|tone| theme.button_style(false, tone, &ThemeOverrides::default()))
            .chain([light]);
        for (place, own) in owns.enumerate() {
            for (look, part, level) in [
                ("radar", "signal", Level::Ok),
                ("radar", "signal", Level::Warn),
                ("radar", "mark", Level::Warn),
                ("radar", "signal_alarm", Level::Alarm),
                ("gauge", "fill", Level::Ok),
                ("gauge", "fill_warn", Level::Warn),
                ("gauge", "fill_alarm", Level::Alarm),
                ("bar", "fill", Level::Ok),
            ] {
                let look = look_in(&card, look);
                let nothing = BTreeMap::new();
                let painted = drawing_colours(look, Some(level), &theme, &own, &nothing);
                let painted = painted[&word(part)];
                // The key each level leaves: that of a tone, or its own.
                let key = match level {
                    Level::Alarm => theme.tone_style(Tone::Danger),
                    Level::Warn if look.warn_key => theme.tone_style(Tone::Warning),
                    _ => own.clone(),
                };
                for token in [KEY, TOUCHED] {
                    let behind = colour(&key, token).over(page);
                    let ratio = contrast(painted.over(behind), behind);
                    if ratio < 3.0 {
                        wrong.push(format!("{name}, {place}: `{part}` is {ratio:.2}:1"));
                    }
                }
                if ["mark", "signal_alarm"].contains(&part) {
                    let red = colour(&theme.tone_style(Tone::Danger), "color.button.border");
                    changed += usize::from(painted != red);
                    if !is_red(painted) {
                        wrong.push(format!("{name}, {place}: `{part}` is {painted:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Without a change some are not told.
    assert!(changed > 20, "{changed}");
}

/// What a template writes is its own: it is not touched, and it is said.
#[test]
fn a_colour_somebody_wrote_is_painted_as_it_is() {
    let card = card(&plinths_own());
    let theme = embedded_catalog().unwrap().defaults();
    let none = ThemeOverrides::default();
    let black = Rgba8 {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    let look = look_in(&card, "gauge");
    let written = BTreeMap::from([(word("fill"), black)]);
    let painted = drawing_colours(look, Some(Level::Ok), &theme, &none, &written);
    assert_eq!(painted[&word("fill")], black);
    let said = look_failures(&theme, &none, None, look, &written);
    let said: Vec<_> = said
        .iter()
        .map(|one| (one.part.as_str(), one.level))
        .collect();
    assert_eq!(said, [("fill", Level::Ok)]);
    // On a key somebody wrote, those the look comes with are told from that one.
    let white = Rgba8 {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    let written = BTreeMap::from([(word("key_warn"), white)]);
    assert_eq!(look_failures(&theme, &none, None, look, &written), []);
    let painted = drawing_colours(look, Some(Level::Warn), &theme, &none, &written);
    let fill = painted[&word("fill_warn")].opaque().unwrap();
    assert!(contrast(fill, white.opaque().unwrap()) >= 3.0, "{fill:?}");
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
