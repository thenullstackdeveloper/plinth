//! A button with a widget in the editor: what the page is told of the widgets there are, how each
//! is seen in the small panel, and what is written once a text of the CPU or the memory is one.
//! The card, the drawings and the brain are those Plinth comes with.

use plinth_application::testing::{FakeReadings, FakeWidgets};
use plinth_application::SystemReadings;
use plinth_domain::{LocalTime, MemoryUse};
use plinth_infra::plugins::WasmWidgets;

use super::*;

/// What the template changes of its looks, from the card of a button.
mod looks;

/// What is left by half, and what is gone back to.
mod again;

/// The template Plinth opens with, whose two radars have colours and glasses of its own.
mod night_shift;

/// A template with the CPU and the memory as texts, and with the three looks of the widget.
const METERED: &str = r##"schema_version: "1"
metadata: { name: "Metered", game: "Demo", version: "metered", author: "thenullstackdeveloper" }
grid: { rows: 3, cols: 5 }
pages:
  - id: main
    components:
      # The processor, as a text.
      - id: cpu
        position: { row: 0, col: 0, col_span: 2 }   # wide
        label: { en: "CPU {value}%", es: "Uso {value} %" }   # in two languages
        sublabel: { en: "now {value}", es: "ahora {value}" }
        icon: "lucide:cpu"
        image: 'img/fire.svg'   # behind
        tone: warning
        style: { color.button.border: "#80808080", color.button.text.rest: '#FFFFFF' }   # mine
        keys: { en: "ctrl+shift+esc", es: 'ctrl+e' }  # the task manager
        long_press: { keys: { en: "n", es: "o" } }
        double_tap: { action: "app.home" }
        show:
          source: system.cpu
          states:
            # Hot.
            - when: { above: 80 }
              label: { en: "HOT {value}%", es: "ARDE {value} %" }
              image: "img/sword.svg"
              tone: danger

      - { id: memory, position: { row: 0, col: 2 }, label: "{value} GB", sublabel: "RAM", show: { source: system.memory, params: { unit: gb } } }
      - { id: radar, position: { row: 1, col: 0 }, label: "CPU", widget: { name: performance-meter } }   # as it comes
      - id: gauge
        position: { row: 1, col: 1 }
        label: { en: "RAM", es: "Mi RAM", fr: "RAM" }
        tone: success
        long_press: { keys: "k" }
        widget: { name: performance-meter, look: gauge, params: { measure: memory } }
      - { id: bar, position: { row: 1, col: 2 }, label: "Lock", style: { color.button.background.rest: "#203040" }, action: "app.toggle_lock", widget: { name: performance-meter, look: bar } }
      - { id: map, position: { row: 2, col: 0 }, label: "Map", keys: "m" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

/// What the template changes of the widget.
const COLOURS: &str = "version: 1\nlooks:\n  radar: { signal: \"#7dffa0\", signal_alarm: \"#ff7a5c\", turn: 2s }\n  gauge: { fill: \"#33ccff\" }\n";

const KEY: &str = "metered/";

fn plinths_own() -> Arc<dyn Widgets> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Arc::new(WasmWidgets::builtin(&repo))
}

fn meter(look: &str, measure: &str) -> EditWidget {
    EditWidget {
        name: WidgetName::new("performance-meter").unwrap(),
        look: Some(word(look)),
        params: BTreeMap::from([(word("measure"), choice(measure))]),
        hide_value: false,
    }
}

/// `yaml` on the panel, with the widgets of Plinth and what they read, as a template of the user in
/// its folder, which has `colours` for the widget if it is given any.
fn metered(test: &str, yaml: &str, colours: Option<&str>) -> Bench {
    let mut bench = Bench::showing(&format!("metered-{test}"), None, None, &[]);
    let folder = bench.root.join("user/metered");
    std::fs::create_dir_all(folder.join("img")).unwrap();
    std::fs::write(folder.join("template.yaml"), yaml).unwrap();
    for image in ["img/fire.svg", "img/sword.svg"] {
        std::fs::write(folder.join(image), SWORD).unwrap();
    }
    if let Some(colours) = colours {
        let widgets = folder.join("widgets/performance-meter");
        std::fs::create_dir_all(&widgets).unwrap();
        std::fs::write(widgets.join("widget.yaml"), colours).unwrap();
    }
    let mut panel = Panel::new(
        &read(&bench.folders, Some(KEY)).unwrap(),
        StaticKeybindProvider::none(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::default(),
        PANEL_SIZE,
    )
    .expect("the template loads")
    .named(Some(KEY.into()));
    let readings = FakeReadings::at(LocalTime {
        year: 2026,
        month: 12,
        day: 10,
        hour: 13,
        minute: 5,
        second: 9,
    });
    const GIB: u64 = 1024 * 1024 * 1024;
    let (cpu, memory) = SAMPLE;
    readings.set_cpu_load(Ok(Some(cpu)));
    readings.set_memory(Some(MemoryUse {
        total_bytes: 100 * GIB,
        available_bytes: u64::from(100 - memory) * GIB,
    }));
    panel.set_readings(Arc::new(readings) as Arc<dyn SystemReadings>);
    panel.set_widgets(plinths_own());
    bench.panel = Arc::new(Mutex::new(panel));
    bench
}

/// What the widgets of the page on the panel show, by their buttons, once they are read.
fn on_the_panel(bench: &Bench) -> BTreeMap<String, WidgetDto> {
    let mut panel = bench.panel.lock().unwrap();
    panel.read_due(Instant::now());
    let buttons = panel.render().view.page.components;
    buttons
        .into_iter()
        .filter_map(|button| Some((button.id, button.widget?)))
        .collect()
}

fn in_small(bench: &Bench, desk: &Desk<'_>, draft: &EditTemplate) -> BTreeMap<String, WidgetDto> {
    let number = desk.now.revision;
    let widgets = plinths_own();
    widgets_in_small(&bench.all, number, number, draft, widgets.as_ref()).unwrap()
}

/// `text`, a button that shows the CPU or the memory, as the page makes a widget of it: called `name`.
fn convert(text: &mut EditButton, widget: EditWidget, name: &str) {
    text.label = name.into();
    text.reads = None;
    text.widget = Some(widget);
    text.faces = Vec::new();
    text.look.icon = None;
    text.look.sublabel = None;
}

fn in_gigabytes() -> EditWidget {
    let mut meter = meter("radar", "memory");
    meter.params.insert(word("unit"), choice("gb"));
    meter
}

/// A button more with a widget, as the page adds it.
fn new_meter(row: u16, col: u16) -> EditButton {
    EditButton {
        label: "CPU".into(),
        tap: None,
        shows: true,
        widget: Some(meter("radar", "cpu")),
        ..new_button("button_1", root_page("main"), row, col)
    }
}

// --- What the page is told ---

/// In each language, as `ui/src/testing/fixtures/widget-cards.json` has it for the tests of the page.
#[test]
fn the_page_gets_the_widgets_in_the_language_of_plinth() {
    let bench = metered("cards", METERED, None);
    let mut drawings = BTreeMap::new();
    let mut cards = BTreeMap::new();
    for language in UiLanguage::ALL {
        let all = OpenedTemplates::default();
        let dto = open_on(&bench.folders, &bench.panel, &all, language).unwrap();
        let mut sent = serde_json::to_value(&dto.widgets).unwrap();
        for card in sent.as_array_mut().unwrap() {
            let name = card["id"].as_str().unwrap().to_string();
            for look in card["looks"].as_array_mut().unwrap() {
                let key = format!("{name}/{}", look["id"].as_str().unwrap());
                let drawing = look.as_object_mut().unwrap().remove("drawing").unwrap();
                assert!(drawing.as_str().unwrap().contains("<svg"), "{key}");
                drawings.insert(key, drawing);
            }
        }
        cards.insert(language.tag(), sent);
    }
    let [card] = cards["es"].as_array().unwrap().as_slice() else {
        panic!("{cards:?}");
    };
    assert_eq!(
        (&card["id"], &card["on"]),
        (&"performance-meter".into(), &true.into())
    );
    let ids = |of: &serde_json::Value| -> Vec<String> {
        let all = of.as_array().unwrap().iter();
        all.map(|one| one["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(ids(&card["params"]), ["measure", "unit"]);
    assert_eq!(ids(&card["params"][0]["of"]), ["cpu", "memory"]);
    assert_eq!(card["params"][0]["of"][0]["label"], "Procesador");
    assert_eq!(ids(&card["looks"]), ["radar", "gauge", "bar"]);
    let turn = serde_json::json!({ "id": "turn", "label": "Una vuelta", "kind": "time", "min": 1000, "max": 20000, "default": 4000 });
    let parts = card["looks"][0]["parts"].as_array().unwrap();
    assert!(parts.contains(&turn), "{parts:?}");

    let sent = serde_json::json!({ "drawings": drawings, "cards": cards });
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ui/src/testing/fixtures/widget-cards.json"
    );
    if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
        let text = serde_json::to_string_pretty(&sent).unwrap();
        std::fs::write(path, format!("{text}\n")).unwrap();
    }
    let shared: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(sent, shared, "run it with PLINTH_UPDATE_FIXTURES=1");
}

// --- The small panel ---

/// With its look, its colours and its number, in every theme, with what the template changes of it
/// and without.
#[test]
fn the_small_panel_shows_each_widget_as_the_panel_does() {
    for theme in ["default", "neon", "mosaico", "continuo", "arte", "cristal"] {
        for colours in [None, Some(COLOURS)] {
            let case = format!("{theme}, {colours:?}");
            let yaml = with(METERED, "grid:", &format!("theme: {theme}\ngrid:"));
            let bench = metered("small", &yaml, colours);
            let desk = Desk::new(&bench);
            let (_, draft) = desk.moment();
            let small = in_small(&bench, &desk, &draft);
            assert_eq!(small, on_the_panel(&bench), "{case}");
            assert_eq!(small.len(), 3, "{case}");
            let said = |id: &str| small[id].value.as_ref().map(|value| value.text.as_str());
            let all = ["radar", "gauge", "bar"].map(said);
            assert_eq!(all, [Some("46"), Some("61"), Some("46")], "{case}");
            if colours.is_some() {
                assert_eq!(small["radar"].parts["signal"], "#7dffa0", "{case}");
                assert_eq!(small["radar"].parts["turn"], "2000ms", "{case}");
                assert_eq!(small["gauge"].parts["fill"], "#33ccff", "{case}");
            }
        }
    }
}

/// What is chosen is seen before it is saved, whatever else the draft still lacks; and once it is
/// saved, it is as it was seen.
#[test]
fn the_small_panel_follows_the_draft() {
    let bench = metered("draft", METERED, Some(COLOURS));
    let mut desk = Desk::new(&bench);
    let (base, mut draft) = desk.moment();
    button(&mut draft, "radar").widget = Some(meter("bar", "memory"));
    button(&mut draft, "radar").label = "RAM".into();
    button(&mut draft, "gauge")
        .widget
        .as_mut()
        .unwrap()
        .hide_value = true;
    button(&mut draft, "bar").widget.as_mut().unwrap().look = Some(word("gauge"));
    convert(button(&mut draft, "cpu"), meter("radar", "cpu"), "CPU");
    convert(button(&mut draft, "memory"), in_gigabytes(), "RAM");
    draft.buttons.push(new_meter(2, 1));

    let mut lacking = draft.clone();
    button(&mut lacking, "button_1").label = String::new();
    button(&mut lacking, "map").tap = None;
    let small = in_small(&bench, &desk, &lacking);
    assert_eq!(small, in_small(&bench, &desk, &draft));
    let seen = |id: &str| {
        let WidgetDto {
            look,
            value,
            hide_value,
            ..
        } = &small[id];
        let look = look.strip_prefix("performance-meter/").unwrap();
        let unit = value.as_ref().unwrap().unit;
        (look, unit, *hide_value)
    };
    assert_eq!(seen("radar"), ("bar", "percent", false));
    assert_eq!(seen("gauge"), ("gauge", "percent", true));
    assert_eq!(seen("bar"), ("gauge", "percent", false));
    assert_eq!(seen("cpu"), ("radar", "percent", false));
    assert_eq!(seen("memory"), ("radar", "gb", false));
    assert_eq!(seen("button_1"), ("radar", "percent", false));
    assert_eq!(small["radar"].value.as_ref().unwrap().text, "61");
    assert_eq!(small["button_1"].parts["signal"], "#7dffa0");

    desk.save(&(base, draft)).unwrap();
    let mut panel = on_the_panel(&bench);
    // How many gigabytes there are is of the computer, and the small panel makes it up.
    let mut small = small;
    for all in [&mut panel, &mut small] {
        all.get_mut("memory").unwrap().value = None;
    }
    assert_eq!(small, panel);
}

/// A colour of the button is that of its drawing where the template says none, as it is chosen.
#[test]
fn the_drawing_takes_the_colours_of_its_button() {
    let bench = metered("dressed", METERED, None);
    let desk = Desk::new(&bench);
    let (_, mut draft) = desk.moment();
    let signal =
        |draft: &EditTemplate| in_small(&bench, &desk, draft)["radar"].parts["signal"].clone();
    let was = signal(&draft);
    let style = [("color.button.icon.rest".to_string(), "#ffcc00".to_string())];
    button(&mut draft, "radar").look.style = style.into();
    assert_eq!(
        (signal(&draft), was == "#ffcc00"),
        ("#ffcc00".into(), false)
    );
}

/// The template may have the colours of a widget none of its buttons has yet: the first one is seen
/// with them, as it will be.
#[test]
fn the_first_widget_has_the_colours_of_its_template() {
    let yaml: String = METERED
        .replace(
            "      - id: gauge\n",
            "      - id: gauge\n        keys: \"g\"\n",
        )
        .lines()
        .filter(|line| !line.contains("widget:"))
        .map(|line| format!("{line}\n"))
        .collect();
    let bench = metered("first", &yaml, Some(COLOURS));
    let desk = Desk::new(&bench);
    let (_, mut draft) = desk.moment();
    assert!(draft.buttons.iter().all(|button| button.widget.is_none()));
    assert_eq!(in_small(&bench, &desk, &draft), BTreeMap::new());
    convert(button(&mut draft, "cpu"), meter("radar", "cpu"), "CPU");
    let small = in_small(&bench, &desk, &draft);
    assert_eq!(small["cpu"].parts["signal"], "#7dffa0");
    assert_eq!(small["cpu"].parts["turn"], "2000ms");
}

/// One this Plinth does not have has no drawing and no number, and is kept as it is written.
#[test]
fn a_widget_nobody_has_is_seen_by_its_name_alone() {
    let others = "widget: { name: my-clock, look: round, params: { hours: 24, seconds: false } } }";
    let yaml = with(METERED, "widget: { name: performance-meter } }", others);
    let bench = metered("nobody", &yaml, None);
    let mut desk = Desk::new(&bench);
    let (base, mut draft) = desk.moment();
    let small = in_small(&bench, &desk, &draft);
    assert_eq!(
        (small["radar"].look.as_str(), &small["radar"].value),
        ("", &None)
    );
    button(&mut draft, "radar").label = "Hour".into();
    desk.save(&(base, draft)).unwrap();
    assert!(desk.text().contains(others), "{}", desk.text());
}

// --- From a text to a widget ---

/// C34, one by one, and there and back: in the file, in the draft and on the panel.
#[test]
fn a_text_is_a_widget_with_all_that_was_its_own() {
    for end in ["\n", "\r\n"] {
        let yaml = METERED.replace('\n', end);
        let bench = metered("convert", &yaml, Some(COLOURS));
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let changed = of(&first, |draft| {
            convert(button(draft, "cpu"), meter("radar", "cpu"), "CPU");
        });
        desk.save(&changed).unwrap();
        let after = desk.text();

        let (was, is) = (said(&yaml), said(&after));
        let of_cpu = |root: &serde_json::Value| root["pages"][0]["components"][0].clone();
        let mut wanted = of_cpu(&was);
        let fields = wanted.as_object_mut().unwrap();
        for gone in ["show", "sublabel", "icon"] {
            fields.remove(gone).unwrap();
        }
        fields["label"] = serde_json::json!({ "en": "CPU", "es": "Uso" });
        fields.insert(
            "widget".into(),
            serde_json::json!({ "name": "performance-meter", "look": "radar", "params": { "measure": "cpu" } }),
        );
        assert_eq!(of_cpu(&is), wanted);
        let others = |root: &serde_json::Value| {
            root["pages"][0]["components"].as_array().unwrap()[1..].to_vec()
        };
        assert_eq!(others(&is), others(&was), "the others stay");
        assert!(!after.contains("sword.svg"), "nor the picture of its limit");
        assert!(after.contains("# The processor, as a text.") && after.contains("# Hot."));
        assert_eq!(after.contains('\r'), end == "\r\n");

        // What is opened is what was asked: nothing is left to save.
        let (_, now) = desk.moment();
        assert_eq!(changes(&now, &changed.1), Vec::new());
        // And it is on the panel, where the template has its picture and its colours.
        let seen = on_the_panel(&bench);
        assert_eq!(seen["cpu"].look, "performance-meter/radar");
        assert_eq!(seen["cpu"].parts["signal"], "#7dffa0");
        let key = bench.panel.lock().unwrap().render().view.page.components;
        let key = key.into_iter().find(|one| one.id == "cpu").unwrap();
        assert_eq!(
            (key.label.as_deref(), key.sublabel, key.icon_id),
            (Some("CPU"), None, None)
        );
        assert!(key.image_id.is_some() && key.long_press.is_some() && key.double_tap.is_some());

        // Undone it is as it was, to the last byte, and done again as it was then, each time.
        for _ in 0..3 {
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), yaml);
            desk.save(&changed).unwrap();
            assert_eq!(desk.text(), after);
        }
    }
}

/// What is done to it before it is saved goes with it, in one save.
#[test]
fn a_text_is_converted_and_changed_at_once() {
    let bench = metered("at-once", METERED, None);
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let changed = of(&first, |draft| {
        let memory = button(draft, "memory");
        convert(memory, in_gigabytes(), "Memory in use");
        memory.tap = key("t");
        memory.cell = Cell {
            row: 2,
            col: 3,
            row_span: 1,
            col_span: 2,
        };
        memory.look.tone = Some("info".into());
        memory.look.hide_label = true;
        // And the other one, with another look than the one it got.
        convert(button(draft, "cpu"), meter("bar", "cpu"), "CPU");
        button(draft, "cpu").look.image = None;
    });
    desk.save(&changed).unwrap();
    let all = said(&desk.text())["pages"][0]["components"].clone();
    assert_eq!(
        all[1],
        serde_json::json!({
            "id": "memory", "position": { "row": 2, "col": 3, "col_span": 2 }, "label": "Memory in use", "keys": "t",
            "tone": "info", "hide_label": true,
            "widget": { "name": "performance-meter", "look": "radar", "params": { "measure": "memory", "unit": "gb" } },
        })
    );
    assert_eq!(all[0]["widget"]["look"], "bar");
    assert_eq!(all[0].get("image"), None);
    desk.save(&first).unwrap();
    assert_eq!(desk.text(), METERED);
}

// --- What is done with a widget ---

/// Its name goes with what it measures until the user writes one, also the one it had.
#[test]
fn the_name_of_the_draft_is_the_one_that_is_saved() {
    for (name, spanish) in [("CPU", "Mi RAM"), ("RAM", "Mi RAM"), ("Load", "Mi RAM")] {
        let bench = metered("named", METERED, None);
        let mut desk = Desk::new(&bench);
        let changed = of(&desk.moment(), |draft| {
            button(draft, "gauge").widget = Some(meter("gauge", "cpu"));
            button(draft, "gauge").label = name.into();
        });
        desk.save(&changed).unwrap();
        let label = said(&desk.text())["pages"][0]["components"][3]["label"].clone();
        // In French it was that of Plinth, and here it was the user who wrote another.
        let wanted = serde_json::json!({ "en": name, "es": spanish, "fr": "CPU" });
        assert_eq!(label, wanted, "{name}");

        // And in a button that says the same in all, with the name it had.
        let changed = of(&desk.moment(), |draft| {
            button(draft, "radar").widget = Some(meter("radar", "memory"));
        });
        desk.save(&changed).unwrap();
        let label = said(&desk.text())["pages"][0]["components"][2]["label"].clone();
        assert_eq!(label, "CPU", "{name}");
    }
}

/// The tap it had was the lock, which has two looks in any other button: in a widget it has none,
/// and another tap in its place, or none at all, is saved.
#[test]
fn the_tap_of_a_widget_that_locks_is_changed_and_taken_away() {
    for tap in [key("x"), None, Some(EditAction::App("app.home".into()))] {
        let bench = metered("unlocked", METERED, None);
        let mut desk = Desk::new(&bench);
        let changed = of(&desk.moment(), |draft| {
            button(draft, "bar").tap.clone_from(&tap);
        });
        desk.save(&changed).unwrap();
        let (_, mut now) = desk.moment();
        assert_eq!(button(&mut now, "bar").tap, tap);
        assert_eq!(
            button(&mut now, "bar").widget,
            Some(meter_as_written("bar"))
        );
    }
}

/// A widget with a look and nothing else, as `METERED` has it.
fn meter_as_written(look: &str) -> EditWidget {
    EditWidget {
        params: BTreeMap::new(),
        ..meter(look, "cpu")
    }
}

/// How it is while the lock is on is not one of its looks: the small panel has only that of rest,
/// the same as with any other tap.
#[test]
fn a_widget_that_locks_is_seen_at_rest() {
    let bench = metered("locks", METERED, None);
    let desk = Desk::new(&bench);
    let (_, mut draft) = desk.moment();
    let number = desk.now.revision;
    let all = |draft: &EditTemplate| look_on(&bench.all, number, number, draft).unwrap().buttons;
    let of_bar = |all: Vec<ButtonLookDto>| -> Vec<ButtonLookDto> {
        all.into_iter().filter(|one| one.button == "bar").collect()
    };
    let locks = of_bar(all(&draft));
    button(&mut draft, "bar").tap = key("x");
    let types = of_bar(all(&draft));
    assert_eq!(locks.len(), 1, "{locks:?}");
    assert_eq!(locks, types);
    assert_eq!(
        locks[0].vars["--plinth-color-button-background-rest"],
        "#203040"
    );
}

/// A widget needs no tap, nor the other gestures one; any other button still does.
#[test]
fn a_new_widget_is_saved_without_a_tap() {
    let bench = metered("new", METERED, None);
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let changed = of(&first, |draft| {
        draft.buttons.push(new_meter(0, 4));
        draft.buttons.push(EditButton {
            id: "button_2".into(),
            long_press: key("n"),
            double_tap: Some(EditAction::App("app.home".into())),
            ..new_meter(1, 4)
        });
    });
    desk.save(&changed).unwrap();
    let (_, now) = desk.moment();
    assert_eq!(changes(&now, &changed.1), Vec::new());
    let seen = on_the_panel(&bench);
    for id in ["button_1", "button_2"] {
        assert_eq!(seen[id].look, "performance-meter/radar", "{id}");
        assert_eq!(seen[id].value.as_ref().unwrap().text, "46", "{id}");
    }
    // Nothing of what there was is another thing.
    let after = desk.text();
    let mut lines = after.lines();
    assert!(
        METERED.lines().all(|line| lines.any(|one| one == line)),
        "{after}"
    );
    desk.save(&first).unwrap();
    assert_eq!(desk.text(), METERED);

    let without = of(&first, |draft| {
        draft
            .buttons
            .push(new_button("button_1", root_page("main"), 2, 2));
        button(draft, "button_1").tap = None;
    });
    assert_eq!(
        desk.save(&without),
        Err(EditError::NoAction("button_1".into()))
    );
}

/// A copy of each kind, moved and of another size, and the first one taken away: each is whole.
#[test]
fn a_widget_is_duplicated_moved_and_taken_away() {
    let bench = metered("moved", METERED, Some(COLOURS));
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let changed = of(&first, |draft| {
        let copy = copy_of(draft, "gauge", "button_1", 2, 1);
        draft.buttons.push(copy);
        let mut text = copy_of(draft, "cpu", "button_2", 2, 2);
        convert(&mut text, meter("radar", "cpu"), "CPU");
        draft.buttons.push(text);
        button(draft, "radar").cell = Cell {
            row: 0,
            col: 3,
            row_span: 2,
            col_span: 2,
        };
        draft.buttons.retain(|button| button.id != "gauge");
    });
    desk.save(&changed).unwrap();
    let all = said(&desk.text())["pages"][0]["components"].clone();
    let whole = |root: &serde_json::Value, id: &str| {
        let all = root.as_array().unwrap();
        let mut one = all.iter().find(|one| one["id"] == id).unwrap().clone();
        let fields = one.as_object_mut().unwrap();
        (fields.remove("id"), fields.remove("position").unwrap(), one)
    };
    let was = said(METERED)["pages"][0]["components"].clone();
    assert_eq!(whole(&all, "button_1").2, whole(&was, "gauge").2);
    assert_eq!(whole(&all, "radar").2, whole(&was, "radar").2);
    assert_eq!(whole(&all, "cpu"), whole(&was, "cpu"), "it is still a text");
    assert_eq!(
        whole(&all, "button_2").2["label"],
        serde_json::json!({ "en": "CPU", "es": "Uso" })
    );
    assert!(all
        .as_array()
        .unwrap()
        .iter()
        .all(|one| one["id"] != "gauge"));
    let seen: Vec<String> = on_the_panel(&bench).into_keys().collect();
    assert_eq!(seen, ["bar", "button_1", "button_2", "radar"]);
    desk.save(&first).unwrap();
    assert_eq!(desk.text(), METERED);
}

// --- The fake backend ---

/// What the three commands say of each draft the page makes with a widget: the fake backend of
/// `ui/e2e` is checked against it.
#[test]
fn what_the_page_asks_of_a_widget_is_answered() {
    let bench = metered("asked", METERED, Some(COLOURS));
    let desk = Desk::new(&bench);
    let opened = bench
        .all
        .get(Some(KEY), desk.now.revision, desk.now.revision);
    let opened = opened.unwrap();
    let cases: [Case<'_>; 7] = [
        ("as it is", &|_| {}),
        ("a text that is a widget now", &|draft| {
            convert(button(draft, "cpu"), meter("radar", "cpu"), "CPU");
        }),
        ("a text in gigabytes that is a widget now", &|draft| {
            convert(button(draft, "memory"), in_gigabytes(), "RAM");
        }),
        ("another look and another measure", &|draft| {
            button(draft, "radar").widget = Some(meter("bar", "memory"));
            button(draft, "radar").label = "RAM".into();
        }),
        ("a new widget, without a tap", &|draft| {
            draft.buttons.push(new_meter(2, 1));
        }),
        ("a new widget without a name", &|draft| {
            draft.buttons.push(new_meter(2, 1));
            button(draft, "button_1").label = String::new();
        }),
        ("another tap where it was the lock", &|draft| {
            button(draft, "bar").tap = key("x");
        }),
    ];
    let situation = Situation::of(&*bench.panel.lock().unwrap());
    let asked: Vec<serde_json::Value> = cases
        .iter()
        .map(|(name, change)| {
            let mut draft = opened.template.clone();
            change(&mut draft);
            let sent = serde_json::to_value(EditTemplateDto::from(draft)).unwrap();
            // What comes is read as the commands read it.
            let read: EditTemplateDto = serde_json::from_value(sent.clone()).unwrap();
            let draft = EditTemplate::from(read);
            let checked = check(&opened, &draft, &situation);
            let problem = checked.as_ref().err();
            let problem = problem.map(|why| problem_of(why, "metered", UiLanguage::English));
            let after = checked
                .ok()
                .map(|checked| EditTemplateDto::from(checked.template));
            // How many gigabytes there are is made up, and is nobody's to compare.
            let mut widgets = in_small(&bench, &desk, &draft);
            let values = widgets.values_mut().filter_map(|one| one.value.as_mut());
            for value in values.filter(|value| value.unit == "gb") {
                value.text = String::new();
            }
            serde_json::json!({
                "name": name,
                "draft": sent,
                "widgets": widgets,
                "problem": problem,
                "after": after,
            })
        })
        .collect();
    let problems: Vec<bool> = asked.iter().map(|one| !one["problem"].is_null()).collect();
    assert_eq!(
        problems,
        [false, false, false, false, false, true, false],
        "{asked:#?}"
    );
    let answered = serde_json::json!({ "opened": desk.now.template, "asked": asked });
    shared_with_the_page("editor-widgets.json", &answered);
}

// --- The key of a widget in small ---

/// The picture of the template behind each radar, and another one for its alarm.
const GLASS: &str =
    "version: 1\nlooks:\n  radar: { signal: \"#7dffa0\", glass: glass.svg, glass_alarm: red.svg }\n";

/// Puts `colours` in the template of `bench`, with the pictures they name.
fn with_glass(bench: &Bench, colours: &str) {
    let folder = bench.root.join("user/metered/widgets/performance-meter");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("widget.yaml"), colours).unwrap();
    for image in ["glass.svg", "amber.svg", "red.svg"] {
        std::fs::write(folder.join(image), SWORD).unwrap();
    }
}

/// How `draft` looks, as `look_edit` says it.
fn all_looks(bench: &Bench, desk: &Desk<'_>, draft: &EditTemplate) -> LooksDto {
    let number = desk.now.revision;
    let widgets = plinths_own();
    let mut looks = look_on(&bench.all, number, number, draft).unwrap();
    let small = small_widgets(&bench.all, number, number, draft, widgets.as_ref()).unwrap();
    looks.take_widgets(small);
    looks
}

/// The picture the template puts behind a look goes over that of the button, in small as on the
/// panel; and the page has it from the start, for the first widget of a template too.
#[test]
fn the_glass_of_the_template_is_seen_in_small() {
    const FILE: &str = "widgets/performance-meter/glass.svg";
    let without: String = METERED
        .replace("- id: gauge\n", "- id: gauge\n        keys: \"g\"\n")
        .lines()
        .filter(|line| !line.contains("widget:"))
        .map(|line| format!("{line}\n"))
        .collect();
    for (yaml, id) in [(METERED, "radar"), (&without, "cpu")] {
        let bench = metered("glass", yaml, None);
        with_glass(&bench, GLASS);
        let desk = Desk::new(&bench);
        let (_, mut draft) = desk.moment();
        // `cpu` has a picture of its own, and now so has the other one.
        button(&mut draft, id).look.image = Some(Picture::File("img/fire.svg".into()));
        button(&mut draft, id).widget = Some(meter("radar", "cpu"));
        let looks = all_looks(&bench, &desk, &draft);
        let wanted = WidgetKeyDto {
            image: Some(FILE.into()),
            vars: BTreeMap::new(),
        };
        // No other look has one.
        let keys: Vec<_> = looks.widget_keys.into_iter().collect();
        assert_eq!(keys, [(id.to_string(), wanted)]);
        let drawing = &desk.now.images[FILE];
        assert!(drawing.uri.starts_with("data:image/svg+xml"), "{id}");
    }
}

/// Over that picture nobody can measure the name of the button: only its border is told.
#[test]
fn over_the_glass_only_the_border_is_measured() {
    let measured = |colours: &str| {
        let bench = metered("measured", METERED, None);
        with_glass(&bench, colours);
        let desk = Desk::new(&bench);
        let (_, mut draft) = desk.moment();
        let same = ["background.rest", "text.rest", "border"];
        let same = same.map(|token| (format!("color.button.{token}"), "#101010".to_string()));
        button(&mut draft, "radar").look.style = same.into();
        let looks = all_looks(&bench, &desk, &draft);
        let mut all = looks.buttons.into_iter();
        let failures = all.find(|one| one.button == "radar").unwrap().failures;
        let mut parts: Vec<String> = failures.into_iter().map(|one| one.foreground).collect();
        parts.dedup();
        parts
    };
    let without = measured(COLOURS);
    assert!(
        without.iter().any(|one| one.contains(".text.")),
        "{without:?}"
    );
    assert_eq!(measured(GLASS), ["color.button.border"]);
}

/// The limits are those of the template: where the sample is over one, the key is as the panel has it
/// then, with its colours and without the picture that would hide them: only the one it has for that
/// level, if it has it.
#[test]
fn a_key_past_a_limit_of_the_template_is_seen_so_in_small() {
    const WARN: (&str, &str, Option<&str>) = ("cpu_warn: 40", "warn", None);
    const ALARM: (&str, &str, Option<&str>) =
        ("cpu_warn: 30, cpu_alarm: 40", "alarm", Some("red.svg"));
    for ((limits, level, image), of_bar, behind) in [
        (WARN, "", None),
        (ALARM, "", None),
        // C43: each picture of the bar is that of its level.
        (WARN, "glass: glass.svg, glass_alarm: red.svg", None),
        (WARN, "glass_warn: amber.svg", Some("amber.svg")),
        (ALARM, "glass: glass.svg, glass_warn: amber.svg", None),
        (
            ALARM,
            "glass_warn: amber.svg, glass_alarm: red.svg",
            Some("red.svg"),
        ),
    ] {
        let bench = metered("limits", METERED, None);
        let bar = format!("  bar: {{ {of_bar} }}\n");
        with_glass(&bench, &format!("{GLASS}{bar}settings: {{ {limits} }}\n"));
        // The panel reads it again.
        bench
            .panel
            .lock()
            .unwrap()
            .put_edited(&read(&bench.folders, Some(KEY)).unwrap())
            .unwrap();
        let desk = Desk::new(&bench);
        let (_, mut draft) = desk.moment();
        button(&mut draft, "bar").look.image = Some(Picture::File("img/fire.svg".into()));
        let looks = all_looks(&bench, &desk, &draft);
        let seen = on_the_panel(&bench);
        for id in ["radar", "bar"] {
            assert_eq!(looks.widgets[id].level, level, "{id}, {limits}");
            assert_eq!(looks.widgets[id], seen[id], "{id}, {limits}");
        }
        // The bar changes its key in both, and its own picture is not seen.
        let bar = &looks.widget_keys["bar"];
        let behind = behind.map(|file| format!("widgets/performance-meter/{file}"));
        assert_eq!(bar.image, behind, "{limits}, {of_bar}");
        let panel = bench.panel.lock().unwrap().render().view.page.components;
        let on_panel = panel.into_iter().find(|one| one.id == "bar").unwrap();
        let background = "--plinth-color-button-background-rest";
        assert_eq!(bar.vars[background], on_panel.style[background], "{limits}");
        assert_ne!(
            bar.vars[background], "#203040",
            "{limits}: nor is its colour"
        );
        // The radar only in the alarm, where it has a picture of its own.
        let radar = &looks.widget_keys["radar"];
        let file = image.unwrap_or("glass.svg");
        let file = format!("widgets/performance-meter/{file}");
        assert_eq!(radar.image, Some(file), "{limits}");
        assert_eq!(radar.vars.is_empty(), level == "warn", "{limits}");
    }
}

/// What is beside the text is read once, and again when the template is opened again.
#[test]
fn another_glass_is_seen_once_it_is_opened_again() {
    let bench = metered("another", METERED, None);
    with_glass(&bench, GLASS);
    let desk = Desk::new(&bench);
    // The draft has what the template changes: that of each opening.
    let signal = |desk: &Desk<'_>| {
        let small = in_small(&bench, desk, &desk.moment().1);
        small["radar"].parts["signal"].clone()
    };
    assert_eq!(signal(&desk), "#7dffa0");
    with_glass(&bench, &GLASS.replace("7dffa0", "ff00ff"));
    assert_eq!(signal(&desk), "#7dffa0");
    assert_eq!(signal(&Desk::new(&bench)), "#ff00ff");
}

/// What is asked for the small panel says nothing of how the widget goes: three failures in a row on
/// the panel stop it, and one that goes well here would begin to count again.
#[test]
fn the_small_panel_counts_no_failure() {
    let bench = metered("counted", METERED, None);
    let desk = Desk::new(&bench);
    let (_, draft) = desk.moment();
    let number = desk.now.revision;
    let widgets = FakeWidgets::new();
    let small = widgets_in_small(&bench.all, number, number, &draft, &widgets).unwrap();
    assert!(small["radar"].value.is_some());
    assert_eq!((widgets.asks().len(), widgets.settled()), (3, vec![]));
}

/// The gigabytes as the language of each name says them go with the value, in the file too.
#[test]
fn a_gigabyte_goes_from_the_name_of_each_language() {
    let yaml = with(
        METERED,
        "label: \"{value} GB\"",
        "label: { en: \"RAM {value} GB\", fr: \"Mémoire {value} Go\", ru: \"{value} ГБ\" }",
    );
    let bench = metered("gigabytes", &yaml, None);
    let mut desk = Desk::new(&bench);
    let changed = of(&desk.moment(), |draft| {
        convert(button(draft, "memory"), in_gigabytes(), "RAM");
    });
    desk.save(&changed).unwrap();
    let label = said(&desk.text())["pages"][0]["components"][1]["label"].clone();
    let wanted = serde_json::json!({ "en": "RAM", "fr": "Mémoire", "ru": "RAM" });
    assert_eq!(label, wanted);
}

/// Nothing writes a button without the widget it has: a draft that lacks it, or one the page sends
/// wrong, is told and not saved as if it were done.
#[test]
fn a_widget_that_would_be_lost_is_told() {
    let bench = metered("lost", METERED, None);
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let lost = of(&first, |draft| button(draft, "radar").widget = None);
    assert_eq!(desk.save(&lost), Err(EditError::NotWhatWasAsked));
    assert_eq!(desk.text(), METERED);

    let mut sent = serde_json::to_value(EditTemplateDto::from(first.1.clone())).unwrap();
    let all = sent["buttons"].as_array_mut().unwrap();
    let radar = all.iter_mut().find(|one| one["id"] == "radar").unwrap();
    radar["widget"]["params"]["measure"] = "Not a word".into();
    let read: EditTemplateDto = serde_json::from_value(sent).unwrap();
    let wrong = (first.0, EditTemplate::from(read));
    assert_eq!(desk.save(&wrong), Err(EditError::NotWhatWasAsked));
}

// --- What the user chose of the widgets, in Plugins ---

/// Gives the panel of `bench` what the user chose of the meter, and reads it at once.
fn choose(bench: &Bench, one: plinth_application::OnePlugin) {
    let plugins = [(WidgetName::new("performance-meter").unwrap(), one)];
    let prefs = plinth_application::PluginPrefs {
        plugins: plugins.into(),
    };
    bench.panel.lock().unwrap().set_plugin_prefs(&prefs);
}

/// How `draft` looks on that panel, as `look_edit` answers.
fn asked_of_the_panel(bench: &Bench, desk: &Desk<'_>, draft: &EditTemplate) -> LooksDto {
    let number = desk.now.revision;
    look_for(&bench.panel, &bench.all, (number, number), draft)
        .unwrap()
        .looks
}

/// The card says it is off when it is opened, and each time a draft is looked at: it may be turned
/// off, or stop, with changes that are not saved. It is seen in small all the same.
#[test]
fn a_widget_that_is_off_says_so_with_the_draft_open() {
    use plinth_application::{OnePlugin, Stopped, WidgetError};
    let off = OnePlugin {
        off: true,
        ..OnePlugin::default()
    };
    let stopped = OnePlugin {
        stopped: Some(Stopped {
            why: WidgetError::OutOfTime,
        }),
        ..OnePlugin::default()
    };
    let bench = metered("turned", METERED, None);
    let desk = Desk::new(&bench);
    let (_, draft) = desk.moment();
    for (one, is_on) in [
        (OnePlugin::default(), true),
        (off, false),
        (stopped, false),
        (OnePlugin::default(), true),
    ] {
        choose(&bench, one.clone());
        let said = asked_of_the_panel(&bench, &desk, &draft);
        let wanted = if is_on {
            vec![]
        } else {
            vec!["performance-meter"]
        };
        assert_eq!(said.widgets_off, wanted, "{one:?}");
        assert!(said.widgets["radar"].value.is_some(), "{one:?}");
        let opened = Desk::new(&bench);
        let on: Vec<bool> = opened.now.widgets.iter().map(|card| card.on).collect();
        assert_eq!(on, [is_on], "{one:?}");
    }
}

/// Over those of the template, as on the panel: the level, its marks and the key.
#[test]
fn the_limits_of_the_user_are_seen_in_small() {
    let bench = metered("mine", METERED, None);
    with_glass(&bench, &format!("{GLASS}settings: {{ cpu_warn: 50 }}\n"));
    let package = read(&bench.folders, Some(KEY)).unwrap();
    bench.panel.lock().unwrap().put_edited(&package).unwrap();
    let desk = Desk::new(&bench);
    let (_, draft) = desk.moment();
    for (mine, level, warn) in [
        (vec![], "ok", 50),
        (vec![("cpu_warn", 40)], "warn", 40),
        (vec![("cpu_warn", 30), ("cpu_alarm", 45)], "alarm", 30),
    ] {
        let mine = mine.into_iter();
        let settings = mine.map(|(id, n)| (word(id), ParamValue::Number(n)));
        choose(
            &bench,
            plinth_application::OnePlugin {
                settings: settings.collect(),
                ..Default::default()
            },
        );
        let looks = asked_of_the_panel(&bench, &desk, &draft);
        for id in ["radar", "bar"] {
            assert_eq!(looks.widgets[id].level, level, "{id}, {warn}");
            assert_eq!(looks.widgets[id].numbers["warn"], warn, "{id}");
        }
        assert_eq!(looks.widgets, on_the_panel(&bench), "{warn}");
        assert_eq!(looks.widget_keys.contains_key("bar"), level != "ok");
    }
}

// --- Without a name ---

/// Two buttons that may have no name: a widget and a text of the processor, with what `names` says of it.
fn nameless(names: &str) -> String {
    format!(
        "schema_version: \"1\"\nmetadata: {{ name: \"Metered\", game: \"Demo\", version: \"metered\", author: \"thenullstackdeveloper\" }}\ngrid: {{ rows: 2, cols: 3 }}\npages:\n  - id: main\n    components:\n      # By hand.\n      - {{ id: radar, position: {{ row: 0, col: 0 }}, {names}widget: {{ name: performance-meter }} }}   # as it comes\n      - {{ id: cpu, position: {{ row: 0, col: 1 }}, {names}show: {{ source: system.cpu }} }}   # a text\nsidebar: {{ default_side: right, components: [] }}\n"
    )
}

/// No name, one only in a language that is not seen here, and one the user left empty.
const WITHOUT_A_NAME: [&str; 3] = [
    "",
    "languages: { es: { label: \"CPU\" }, fr: { label: \"Ma CPU\" } }, ",
    "label: \"\", ",
];

/// A widget without a name here goes on without one, in the file, in the card and on the panel,
/// whatever changes of it. In the languages where it has that of Plinth, it goes with the measure.
#[test]
fn a_widget_without_a_name_stays_without_one() {
    let mut in_gigabytes = meter("radar", "memory");
    in_gigabytes.params.insert(word("unit"), choice("gb"));
    for names in WITHOUT_A_NAME {
        for widget in [
            meter("radar", "memory"),
            in_gigabytes.clone(),
            meter("bar", "cpu"),
        ] {
            let case = format!("{names}{widget:?}");
            let bench = metered("nameless", &nameless(names), None);
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            assert_eq!(first.1.buttons[0].label, "", "{case}");
            let on_panel = || {
                let all = bench.panel.lock().unwrap().render().view.page.components;
                all.into_iter().find(|one| one.id == "radar").unwrap().label
            };
            let was_called = on_panel();
            let changed = of(&first, |draft| {
                button(draft, "radar").widget = Some(widget.clone());
            });
            desk.save(&changed)
                .unwrap_or_else(|why| panic!("{case}: {why}"));

            let radar = |text: &str| said(text)["pages"][0]["components"][0].clone();
            let (was, is) = (radar(&nameless(names)), radar(&desk.text()));
            assert_eq!(is.get("label"), was.get("label"), "{case}");
            let is_memory = widget.params[&word("measure")] == choice("memory");
            if names.starts_with("languages") {
                let own = if is_memory { "RAM" } else { "CPU" };
                let wanted =
                    serde_json::json!({ "es": { "label": own }, "fr": { "label": "Ma CPU" } });
                assert_eq!(is["languages"], wanted, "{case}");
            }
            let (_, now) = desk.moment();
            assert_eq!(now.buttons[0].label, "", "{case}");
            assert_eq!(now.buttons[0].widget, Some(widget.clone()), "{case}");
            assert_eq!(on_panel(), was_called, "{case}");
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), nameless(names), "{case}");
        }
    }
}

/// Nor does a copy of it have one, with what is changed of it before it is saved.
#[test]
fn a_copy_of_a_widget_without_a_name_has_none() {
    for names in WITHOUT_A_NAME {
        let bench = metered("nameless-copy", &nameless(names), None);
        let mut desk = Desk::new(&bench);
        let changed = of(&desk.moment(), |draft| {
            let mut copy = copy_of(draft, "radar", "button_1", 1, 0);
            copy.widget = Some(meter("gauge", "memory"));
            draft.buttons.push(copy);
        });
        desk.save(&changed)
            .unwrap_or_else(|why| panic!("{names}: {why}"));
        let all = said(&desk.text())["pages"][0]["components"].clone();
        assert_eq!(all[2]["widget"]["look"], "gauge");
        assert_eq!(all[2].get("label"), all[0].get("label"), "{names}");
    }
}

/// A text without a name that is made a widget is called as Plinth calls it, as one whose name was
/// only the value; and it is not left without one in silence.
#[test]
fn a_text_without_a_name_is_converted() {
    for names in WITHOUT_A_NAME {
        let bench = metered("nameless-text", &nameless(names), None);
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let changed = of(&first, |draft| {
            convert(button(draft, "cpu"), meter("radar", "cpu"), "CPU");
        });
        desk.save(&changed)
            .unwrap_or_else(|why| panic!("{names}: {why}"));
        let all = said(&desk.text())["pages"][0]["components"].clone();
        assert_eq!(all[1]["label"], "CPU", "{names}");
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), nameless(names), "{names}");

        let emptied = of(&first, |draft| {
            convert(button(draft, "cpu"), meter("radar", "cpu"), "");
        });
        let told = desk.save(&emptied);
        assert_eq!(told, Err(EditError::NoName("cpu".into())), "{names}");
    }
}
