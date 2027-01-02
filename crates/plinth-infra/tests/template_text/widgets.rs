//! A button with a widget in the file: added, changed, and made of one that showed the CPU or
//! the memory as a text. As in the rest, what to expect is worked out here on the JSON value.

use plinth_application::editing::EditWidget;
use plinth_application::WidgetRead;
use plinth_domain::testing::{choice, word};
use plinth_domain::{MemoryUnit, ParamValue, WidgetName};

use super::*;

/// What a name that said the value is without it, written by hand for both sides:
/// `ui/src/widgets.test.ts` reads it too.
const NAMES: &str = include_str!("../../../../ui/src/testing/fixtures/widget-names.json");

/// What Plinth calls a button that measures `measure`, in every language.
fn plinths_name(measure: &str) -> &'static str {
    match measure {
        "cpu" => "CPU",
        "memory" => "RAM",
        other => panic!("nobody measures `{other}`"),
    }
}

fn meter(measure: &str) -> EditWidget {
    EditWidget {
        name: WidgetName::new("performance-meter").unwrap(),
        look: Some(word("radar")),
        params: BTreeMap::from([(word("measure"), choice(measure))]),
        hide_value: false,
    }
}

fn in_gigabytes() -> EditWidget {
    let mut meter = meter("memory");
    meter.params.insert(word("unit"), choice("gb"));
    meter
}

fn to_widget(id: &str, widget: EditWidget) -> Change {
    Change::ToWidget {
        id: id.into(),
        widget,
    }
}

fn of_widget(id: &str, widget: EditWidget) -> Change {
    Change::Widget {
        id: id.into(),
        widget,
    }
}

fn measure_of(widget: &EditWidget) -> &str {
    match widget.params.get(&word("measure")) {
        Some(ParamValue::Choice(measure)) => measure.as_str(),
        None => "cpu",
        other => panic!("{other:?} is no measure"),
    }
}

/// `widget` as a template says it. What is not said is as the widget comes.
fn said(widget: &EditWidget) -> Value {
    let mut said = json!({ "name": widget.name.as_str() });
    if let Some(look) = &widget.look {
        said["look"] = json!(look.as_str());
    }
    if !widget.params.is_empty() {
        let params = widget.params.iter().map(|(name, value)| {
            let value = match value {
                ParamValue::Number(number) => json!(number),
                ParamValue::Flag(flag) => json!(flag),
                ParamValue::Choice(word) => json!(word.as_str()),
            };
            (name.as_str().to_string(), value)
        });
        said["params"] = Value::Object(params.collect());
    }
    if widget.hide_value {
        said["hide_value"] = json!(true);
    }
    said
}

/// Every name of `button`, in every language: its own, those beside it and those apart.
fn each_name(button: &mut Map<String, Value>, mut change: impl FnMut(&str) -> String) {
    match button.get_mut("label") {
        Some(Value::Object(all)) => {
            for text in all.values_mut() {
                *text = json!(change(text.as_str().unwrap()));
            }
        }
        Some(Value::String(text)) => *text = change(text),
        _ => {}
    }
    let apart = button.get_mut("languages").and_then(Value::as_object_mut);
    for entry in apart.into_iter().flatten().map(|(_, entry)| entry) {
        if let Some(Value::String(text)) = entry.get_mut("label") {
            *text = change(text);
        }
    }
}

/// `text` without the value, for the names there are in the templates of the repository. The rule is
/// in [`NAMES`]: those here are only letters with the value at an end, or in the middle of none.
fn without_value(text: &str, measure: &str) -> String {
    if !text.contains("{value}") {
        return text.to_string();
    }
    let mut left = text.to_string();
    for value in [
        "{value}\u{a0}%",
        "{value} %",
        "{value}%",
        "{value} GB",
        "{value}",
    ] {
        left = left.replace(value, "");
    }
    match left.trim() {
        "" => plinths_name(measure).to_string(),
        left => left.to_string(),
    }
}

/// `button` once it is a widget.
pub(super) fn expect_converted(button: &mut Map<String, Value>, widget: &EditWidget) {
    let measure = measure_of(widget);
    each_name(button, |text| without_value(text, measure));
    button
        .entry("label")
        .or_insert_with(|| json!(plinths_name(measure)));
    for gone in ["show", "sublabel", "icon"] {
        button.remove(gone);
    }
    if let Some(Value::Object(all)) = button.get_mut("languages") {
        for entry in all.values_mut() {
            entry.as_object_mut().unwrap().remove("sublabel");
        }
        // An entry that said only that goes, and with the last one `languages`.
        all.retain(|_, entry| entry.as_object().is_some_and(|entry| !entry.is_empty()));
        if all.is_empty() {
            button.remove("languages");
        }
    }
    button.insert("widget".into(), said(widget));
}

/// `button`, which has a widget, once it has this one.
pub(super) fn expect_changed(button: &mut Map<String, Value>, widget: &EditWidget) {
    let was = button["widget"].get("params");
    let was = was.and_then(|params| params.get("measure"));
    let was = was.map_or("cpu", |was| was.as_str().unwrap()).to_string();
    let is = measure_of(widget);
    if was != is {
        each_name(button, |text| match text == plinths_name(&was) {
            true => plinths_name(is).to_string(),
            false => text.to_string(),
        });
    }
    button.insert("widget".into(), said(widget));
}

/// What of the computer `button` shows as a text, and in what; the templates with a mistake in that
/// are of the messages.
fn shown_of(button: &Known) -> Option<EditWidget> {
    let show = button.fields.get("show")?;
    let unit = show.get("params").and_then(|params| params.get("unit"));
    match show.get("source")?.as_str()? {
        "system.cpu" => Some(meter("cpu")),
        "system.memory" if unit == Some(&json!("gb")) => Some(in_gigabytes()),
        "system.memory" => Some(meter("memory")),
        _ => None,
    }
}

// --- The sweep ---

#[test]
fn every_button_that_shows_the_computer_is_a_widget_in_every_template() {
    let asked = AtomicUsize::new(0);
    on_every(&readable(), |(found, root)| {
        let all: Vec<Change> = known(root)
            .iter()
            .filter_map(|button| Some(to_widget(&button.id, shown_of(button)?)))
            .collect();
        if all.is_empty() {
            return Ok(());
        }
        // With a comment in each line, too.
        for yaml in [found.yaml.clone(), commented(&found.yaml)] {
            for (end, yaml) in both_ends(&yaml) {
                let name = format!("{} ({end})", found.name());
                for language in [None, Some("es")] {
                    check_and_blame(&name, &yaml, root, &all, language)?;
                }
                for change in &all {
                    let text = edited(
                        &Revision::new(&yaml),
                        std::slice::from_ref(change),
                        &reading_in(Some("es")),
                    );
                    text.map_err(|error| format!("{name}: {change:?}: {error}"))?;
                    asked.fetch_add(1, Ordering::SeqCst);
                }
            }
        }
        Ok(())
    });
    let asked = asked.into_inner();
    assert!(asked >= 60, "only {asked} were asked");
}

/// It loads, in every language it has, with all that was the button's: not in the sidebar, which
/// takes no widget.
#[test]
fn a_template_of_plinth_loads_with_its_meters_as_widgets() {
    let source = FsTemplateSource::new(ActionCatalog::from_actions(
        ["demo.open_map", "demo.open_bags"].map(ActionId::new),
    ))
    .unwrap();
    let mut asked = 0;
    for found in that_load() {
        let root = read(&found.yaml);
        let all: Vec<Change> = known(&root)
            .iter()
            .filter(|button| button.place != Place::Sidebar)
            .filter_map(|button| Some(to_widget(&button.id, shown_of(button)?)))
            .collect();
        if all.is_empty()
            || source
                .load_package(&found.package(found.yaml.clone()))
                .is_err()
        {
            continue;
        }
        asked += all.len();
        let text = changed(&found.yaml, &all, None);
        let loaded = source.load_package(&found.package(text.clone()));
        assert!(
            loaded.is_ok(),
            "{}: {:?}\n{text}",
            found.name(),
            loaded.err()
        );
    }
    assert!(asked >= 8, "only {asked} were asked");
}

#[test]
fn every_widget_change_on_every_template_reads_back() {
    let mut hidden = meter("memory");
    hidden.hide_value = true;
    let news = [
        meter("cpu"),
        in_gigabytes(),
        EditWidget {
            look: Some(word("gauge")),
            ..meter("memory")
        },
        EditWidget {
            look: None,
            params: BTreeMap::new(),
            ..meter("cpu")
        },
        hidden,
    ];
    let asked = AtomicUsize::new(0);
    let meters = [("METERS", METERS)].map(|(name, yaml)| Found {
        path: name.into(),
        yaml: yaml.to_string(),
    });
    let own = meters.map(|found| {
        let root = read(&found.yaml);
        (found, root)
    });
    let all: Vec<(Found, Value)> = readable().into_iter().chain(own).collect();
    on_every(&all, |(found, root)| {
        // One with a mistake in its widget is of the messages.
        let is_good = |button: &Known| {
            let widget = button.fields.get("widget");
            let measure = |one: &Value| match one.get("params") {
                Some(params) => params.get("measure").cloned().unwrap_or(json!("cpu")),
                None => json!("cpu"),
            };
            let is_ours = |one: &Value| one["name"] == "performance-meter";
            widget.is_some_and(|one| {
                is_ours(one) && ["cpu", "memory"].contains(&measure(one).as_str().unwrap_or(""))
            })
        };
        let buttons: Vec<Known> = known(root).into_iter().filter(is_good).collect();
        if buttons.is_empty() {
            return Ok(());
        }
        for yaml in [found.yaml.clone(), commented(&found.yaml)] {
            for (end, yaml) in both_ends(&yaml) {
                let name = format!("{} ({end})", found.name());
                for new in &news {
                    let all: Vec<Change> = buttons
                        .iter()
                        .map(|button| of_widget(&button.id, new.clone()))
                        .collect();
                    asked.fetch_add(all.len(), Ordering::SeqCst);
                    check_and_blame(&name, &yaml, root, &all, Some("es"))?;
                }
            }
        }
        Ok(())
    });
    let asked = asked.into_inner();
    assert!(asked >= 100, "only {asked} were asked");
}

// --- One at a time ---

/// Widgets written in each way there is, and what is around them.
const METERS: &str = r##"schema_version: "1"
# Made by hand.
metadata: { game: "Game", version: "1", author: "me" }   # the game
grid: { rows: 2, cols: 4 }
pages:
  - id: main
    components:
      # The processor.
      - { id: cpu, position: { row: 0, col: 0 }, label: "CPU", keys: 'ctrl+shift+esc', widget: { name: performance-meter, look: radar, params: { measure: cpu } } }  # the radar

      - id: ram
        position: { row: 0, col: 1, col_span: 2 }  # wide
        label: { en: "RAM", es: 'Memoria', fr: RAM, ru: "RAM" }   # by hand in one
        widget:
          name: performance-meter   # the one of Plinth
          # Its drawing.
          look: 'bar'
          params:
            measure: memory  # and not the processor
        long_press: { keys: "n" }  # the big one
      - { id: bare, position: { row: 1, col: 0 }, label: "Mine", widget: { name: performance-meter } }
      - id: old
        position: { row: 1, col: 1 }
        label: "CPU"
        keys: "c"
        widget: { name: performance-meter, hide_value: true }
        languages: { es: { keys: "p", label: "CPU" }, de: { label: "Prozessor" } }
      - { id: map, position: { row: 1, col: 2 }, keys: "m", label: "CPU" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

/// The lines of `is` that are not in `was`, and those of `was` that are not in `is`, without the quotes.
fn other_lines(was: &str, is: &str) -> (Vec<String>, Vec<String>) {
    let bare = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.replace(['"', '\''], ""))
            .collect()
    };
    let (was, is) = (bare(was), bare(is));
    let less =
        |a: &[String], b: &[String]| a.iter().filter(|line| !b.contains(line)).cloned().collect();
    (less(&was, &is), less(&is, &was))
}

#[test]
fn only_what_is_changed_of_a_widget_changes_in_the_file() {
    let gauge = EditWidget {
        look: Some(word("gauge")),
        ..meter("cpu")
    };
    let memory = EditWidget {
        look: Some(word("gauge")),
        ..meter("memory")
    };
    for (id, widget, was, is) in [
        ("cpu", gauge, "look: radar", "look: gauge"),
        (
            "ram",
            memory,
            "          look: bar",
            "          look: gauge",
        ),
    ] {
        for (end, yaml) in both_ends(METERS) {
            let text = changed(&yaml, &[of_widget(id, widget.clone())], None);
            assert_eq!(comments(&text), comments(&yaml), "{id} ({end})");
            let (gone, new) = other_lines(&yaml, &text);
            let [gone, new] = [gone, new].map(|lines| {
                let [line] = lines.as_slice() else {
                    panic!("{id} ({end}): {lines:?}");
                };
                line.clone()
            });
            assert!(gone.contains(was), "{id} ({end}): {gone}");
            assert_eq!(new, gone.replace(was, is), "{id} ({end})");
            // And it is as long as it was, but for that.
            let more = text.len() as isize - yaml.len() as isize;
            assert!((0..=5).contains(&more), "{id} ({end}): {more} more");
        }
    }
}

/// To see the value again leaves nothing behind, and the widget as it was is the same file.
#[test]
fn a_widget_put_back_as_it_was_is_as_it_was_written() {
    let bare = |id: &str| EditWidget {
        look: None,
        params: BTreeMap::new(),
        hide_value: id == "old",
        ..meter("cpu")
    };
    for (end, yaml) in both_ends(METERS) {
        for (id, was) in [
            ("bare", bare("bare")),
            ("old", bare("old")),
            ("cpu", meter("cpu")),
        ] {
            let same = changed(&yaml, &[of_widget(id, was.clone())], None);
            assert_eq!(same, yaml, "{id} ({end})");
            let hidden = EditWidget {
                hide_value: !was.hide_value,
                ..was.clone()
            };
            let text = changed(&yaml, &[of_widget(id, hidden)], None);
            let back = changed(&text, &[of_widget(id, was)], None);
            assert_eq!(read(&back), read(&yaml), "{id} ({end})");
            assert_eq!(comments(&back), comments(&yaml), "{id} ({end})");
            let holder = &read(&text)["pages"][0]["components"];
            let holder = holder
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["id"] == id);
            let hide = &holder.unwrap()["widget"]["hide_value"];
            let wanted = if id == "old" {
                Value::Null
            } else {
                json!(true)
            };
            assert_eq!(*hide, wanted, "{id} ({end})");
        }
    }
}

#[test]
fn another_measure_changes_the_name_only_where_it_is_plinths() {
    let radar = |measure: &str| meter(measure);
    for (end, yaml) in both_ends(METERS) {
        let names = |text: &str, id: &str| {
            ["en", "es", "fr", "ru", "de", "ko"].map(|tag| name_in(text, tag, id))
        };
        // In one language is as in all.
        let text = changed(&yaml, &[of_widget("cpu", radar("memory"))], Some("es"));
        assert_eq!(names(&text, "cpu"), ["RAM"; 6], "{end}");
        let back = changed(&text, &[of_widget("cpu", radar("cpu"))], Some("es"));
        assert_eq!(names(&back, "cpu"), ["CPU"; 6], "{end}");

        // Beside each other, with one that somebody wrote.
        let bar = EditWidget {
            look: Some(word("bar")),
            ..meter("cpu")
        };
        for mine in ["en", "es"] {
            let text = changed(&yaml, &[of_widget("ram", bar.clone())], Some(mine));
            let wanted = ["CPU", "Memoria", "CPU", "CPU", "CPU", "CPU"];
            assert_eq!(names(&text, "ram"), wanted, "{end}, in {mine}");
        }

        // Apart.
        let hidden = EditWidget {
            hide_value: true,
            ..meter("memory")
        };
        let text = changed(&yaml, &[of_widget("old", hidden)], Some("de"));
        let wanted = ["RAM", "RAM", "RAM", "RAM", "Prozessor", "RAM"];
        assert_eq!(names(&text, "old"), wanted, "{end}");

        // One of the user is not touched, nor is that of a button that is not a widget.
        let text = changed(&yaml, &[of_widget("bare", radar("memory"))], None);
        assert_eq!(names(&text, "bare"), ["Mine"; 6], "{end}");
        assert_eq!(names(&text, "map"), ["CPU"; 6], "{end}");
        // Another look is no other measure.
        let gauge = EditWidget {
            look: Some(word("gauge")),
            ..meter("memory")
        };
        let text = changed(&yaml, &[of_widget("ram", gauge)], None);
        assert_eq!(names(&text, "ram"), names(&yaml, "ram"), "{end}");
    }
}

/// The name that goes with the measure is only what there is until the user writes another, also the
/// one it had.
#[test]
fn the_name_the_user_writes_goes_over_that_of_the_measure() {
    for name in ["CPU", "Uso", "RAM"] {
        let named = Change::Label {
            id: "cpu".into(),
            face: None,
            text: Some(name.into()),
            language: None,
        };
        let text = changed(METERS, &[of_widget("cpu", meter("memory")), named], None);
        assert_eq!(name_in(&text, "en", "cpu"), name);
    }
}

// --- From a text to a widget ---

/// A template with `label` in the button that shows `measure`, and one like it beside it that stays.
fn showing(measure: &str, label: &str, more: &str) -> String {
    let source = format!("show: {{ source: system.{measure} }}");
    format!(
        "schema_version: \"1\"\nmetadata: {{ game: \"Game\", version: \"1\", author: \"me\" }}\npages:\n  - id: main\n    components:\n      - id: meter\n        position: {{ row: 0, col: 0 }}\n        {label}\n        {source}\n{more}      - {{ id: other, position: {{ row: 0, col: 1 }}, {label}, {source} }}\nsidebar: {{ default_side: right, components: [] }}\n"
    )
}

#[test]
fn the_value_goes_from_the_name_with_its_unit() {
    let all: Vec<Value> = serde_json::from_str(NAMES).unwrap();
    assert!(all.len() > 30);
    let mut wrong = Vec::new();
    for one in &all {
        let [text, measure, becomes] =
            ["text", "measure", "becomes"].map(|field| one[field].as_str().unwrap());
        let quoted = json!(text);
        let beside = format!("label: {{ en: \"Mine\", es: {quoted} }}");
        let apart = format!("        languages: {{ es: {{ label: {quoted} }} }}\n");
        for (how, yaml) in [
            ("alone", showing(measure, &format!("label: {quoted}"), "")),
            ("beside another", showing(measure, &beside, "")),
            ("apart", showing(measure, "label: \"Mine\"", &apart)),
        ] {
            let text = changed(&yaml, &[to_widget("meter", meter(measure))], Some("en"));
            let name = name_in(&text, "es", "meter");
            if name != becomes {
                wrong.push(format!("{how}: {one} became {name:?}"));
            }
            if how != "alone" {
                assert_eq!(name_in(&text, "en", "meter"), "Mine", "{how}: {one}");
            }
            assert_eq!(name_in(&text, "es", "other"), name_in(&yaml, "es", "other"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Each language by itself: in the one where nothing is left it has the name of Plinth.
#[test]
fn each_language_loses_its_own_value() {
    let label = "label: { en: \"Load {value}%\", es: \"{value} %\", fr: \"Charge : {value}\u{a0}%\", de: \"CPU\", ko: \"{value}%\", zh-Hans: \"占用 {value}%\" }";
    let yaml = showing(
        "cpu",
        label,
        "        sublabel: { en: \"{value}% now\", es: \"ahora\" }\n",
    );
    for mine in ["en", "es", "ko", "pl"] {
        let text = changed(&yaml, &[to_widget("meter", meter("cpu"))], Some(mine));
        let root = read(&text);
        let button = &root["pages"][0]["components"][0];
        assert_eq!(
            button["label"],
            json!({ "en": "Load", "es": "CPU", "fr": "Charge", "de": "CPU", "ko": "CPU", "zh-Hans": "占用" }),
            "{mine}"
        );
        assert_eq!(button.get("sublabel"), None, "{mine}");
    }
}

/// A meter with all a button can have, in lines and with a comment in each thing of it.
const WHOLE: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "CPU {value}%" }   # shows nothing
      # The meter.
      - id: meter
        # Over the others.
        position: { row: 1, col: 2, row_span: 2, col_span: 3 }   # large
        keys: { en: "ctrl+shift+esc", es: 'ctrl+alt+supr' }  # the task manager
        label: { en: "CPU {value}%", es: "Uso {value} %" }   # two languages
        # What it says under it.
        sublabel: { en: "{value}%", es: "{value} %" }
        icon: "lucide:cpu"
        image: 'images/fire.png'   # behind
        tone: warning
        style: { color.button.border: "#80808080", color.button.text.rest: '#FFFFFF' }   # mine
        hide_label: true
        long_press: { steps: { en: [{ keys: "a" }], es: [{ keys: "b", hold_ms: 50 }] } }  # the big one
        double_tap: { action: "app.home" }
        show:
          source: system.cpu
          every_ms: 5000
          states:
            # Hot.
            - when: { above: 80 }
              label: { en: "HOT {value}%", es: "ARDE {value} %" }
              icon: "images/flame.png"
              image: "images/red.png"
              tone: danger
              keys: "f9"
            - { when: { below: 10 }, image: "images/cold.png" }   # cold
      # Another.
      - { id: clock, position: { row: 0, col: 1 }, label: "{value}", show: { source: clock } }
sidebar: { default_side: right, components: [] }
"##;

#[test]
fn converting_keeps_the_tap_the_place_and_the_picture() {
    for (end, yaml) in both_ends(WHOLE) {
        for mine in [None, Some("en"), Some("es"), Some("fr")] {
            let case = format!("{end}, {mine:?}");
            let text = changed(&yaml, &[to_widget("meter", meter("cpu"))], mine);
            let root = read(&text);
            let was = read(&yaml);
            let [was, is] =
                [&was, &root].map(|root| root["pages"][0]["components"][1].as_object().unwrap());
            for kept in [
                "id",
                "position",
                "keys",
                "image",
                "tone",
                "style",
                "hide_label",
                "long_press",
                "double_tap",
            ] {
                assert_eq!(is[kept], was[kept], "{case}: {kept}");
            }
            assert_eq!(is["label"], json!({ "en": "CPU", "es": "Uso" }), "{case}");
            let widget = json!({ "name": "performance-meter", "look": "radar", "params": { "measure": "cpu" } });
            assert_eq!(is["widget"], widget, "{case}");
            for gone in ["show", "sublabel", "icon"] {
                assert!(!is.contains_key(gone), "{case}: {gone}");
            }
            assert_eq!(is.len(), 11, "{case}: {is:?}");
            for gone in [
                "red.png",
                "flame.png",
                "cold.png",
                "lucide:cpu",
                "every_ms",
                "f9",
            ] {
                assert!(!text.contains(gone), "{case}: {gone} is still there");
            }
            // The others are the same, and so is every line of it that is not of what went.
            for other in [0, 2] {
                let of = |root: &Value| root["pages"][0]["components"][other].clone();
                assert_eq!(of(&root), of(&read(&yaml)), "{case}");
            }
            let goes = |line: &str| {
                let line = line.trim_start();
                ["label:", "sublabel:", "icon:", "show:"]
                    .iter()
                    .any(|field| line.starts_with(field))
            };
            let first = yaml
                .lines()
                .position(|line| line.trim() == "show:")
                .unwrap();
            let last = yaml
                .lines()
                .position(|line| line.trim() == "# Another.")
                .unwrap();
            let kept: Vec<&str> = yaml
                .lines()
                .enumerate()
                .filter(|(n, line)| !(first..last).contains(n) && !goes(line))
                .map(|(_, line)| line)
                .collect();
            let mut lines = text.lines();
            for line in kept {
                assert!(
                    lines.any(|one| one == line),
                    "{case}: `{line}` is not there, or not in its place\n{text}"
                );
            }
            assert!(text.contains("# Hot."), "{case}: a comment of a line stays");
            assert!(
                text.contains("# two languages"),
                "{case}: the one of the name stays"
            );
        }
    }
}

/// With its tap in `languages`, and its texts too: only what a widget does not take goes.
#[test]
fn converting_keeps_what_it_does_in_each_language() {
    let yaml = showing(
        "cpu",
        "label: \"CPU {value}%\"",
        "        keys: \"ctrl+a\"\n        sublabel: \"now\"\n        languages:\n          # Spain.\n          es: { keys: \"ctrl+e\", label: \"{value}%\", sublabel: \"ahora\" }\n          de: { sublabel: \"jetzt\" }\n          fr: { action: \"app.home\" }   # home\n",
    );
    for (end, yaml) in both_ends(&yaml) {
        for mine in ["en", "es", "de"] {
            let text = changed(&yaml, &[to_widget("meter", meter("cpu"))], Some(mine));
            let button = read(&text)["pages"][0]["components"][0].clone();
            assert_eq!(button["label"], "CPU", "{end}, {mine}");
            assert_eq!(button["keys"], "ctrl+a", "{end}, {mine}");
            assert_eq!(
                button["languages"],
                json!({ "es": { "keys": "ctrl+e", "label": "CPU" }, "fr": { "action": "app.home" } }),
                "{end}, {mine}"
            );
        }
    }
}

/// The unit it has is the one it is told, and what it did not say it still does not.
#[test]
fn the_memory_in_gigabytes_is_a_widget_in_gigabytes() {
    let yaml = showing("memory", "label: \"RAM {value} GB\"", "")
        .replace("system.memory }", "system.memory, params: { unit: gb } }");
    let text = changed(&yaml, &[to_widget("meter", in_gigabytes())], None);
    let button = read(&text)["pages"][0]["components"][0].clone();
    let params = json!({ "measure": "memory", "unit": "gb" });
    assert_eq!(
        (&button["label"], &button["widget"]["params"]),
        (&json!("RAM"), &params)
    );
    assert_eq!(button.as_object().unwrap().len(), 4, "{button}");
}

/// Only a button with that text can be one.
#[test]
fn what_is_not_there_is_not_a_widget() {
    let languages = EditLanguages::default();
    for change in [
        to_widget("nobody", meter("cpu")),
        of_widget("nobody", meter("cpu")),
        // It has no widget to change.
        of_widget("map", meter("cpu")),
    ] {
        let text = edited(
            &Revision::new(METERS),
            std::slice::from_ref(&change),
            &languages,
        );
        assert_eq!(text, Err(EditError::NotWhatWasAsked), "{change:?}");
    }
}

// --- Opening it, adding it, and the rest of what is done with a button ---

#[test]
fn what_a_button_shows_of_the_computer_is_opened() {
    let yaml = showing("cpu", "label: \"{value}%\"", "");
    let with = |from: &str, to: &str| yaml.replace(from, to);
    use MemoryUnit::{Gb, Percent};
    for (yaml, reads) in [
        (yaml.clone(), Some((WidgetRead::Cpu, Percent))),
        (
            with("system.cpu", "system.memory"),
            Some((WidgetRead::Memory, Percent)),
        ),
        (
            with("system.cpu }", "system.memory, params: { unit: percent } }"),
            Some((WidgetRead::Memory, Percent)),
        ),
        (
            with(
                "system.cpu }",
                "system.memory, params: { unit: gb }, every_ms: 900 }",
            ),
            Some((WidgetRead::Memory, Gb)),
        ),
        (with("system.cpu", "clock"), None),
        (with("system.cpu", "self.toggle"), None),
    ] {
        let template = opened_in(&yaml, "es");
        assert_eq!(template.buttons[0].reads, reads, "{yaml}");
        assert_eq!(template.buttons[0].widget, None);
        assert!(template.buttons[0].shows);
    }
}

/// A widget is read every two seconds: what makes one of a text says so if that is another pace.
#[test]
fn a_text_with_a_pace_of_its_own_is_opened_so() {
    let yaml = showing("cpu", "label: \"{value}%\"", "");
    for (source, own_pace) in [
        ("system.cpu", false),
        ("system.cpu, every_ms: 2000", false),
        ("system.cpu, every_ms: 10000", true),
        ("system.memory, every_ms: 500", true),
        // No widget shows it, so nobody asks.
        ("clock, every_ms: 10000", false),
    ] {
        let template = opened_in(&yaml.replacen("system.cpu", source, 1), "es");
        assert_eq!(template.buttons[0].own_pace, own_pace, "{source}");
        assert!(!template.buttons[1].own_pace, "{source}: the other");
    }
}

#[test]
fn a_widget_is_opened_as_it_is_written() {
    let template = opened_in(METERS, "es");
    let of = |id: &str| {
        let button = template.buttons.iter().find(|button| button.id == id);
        let button = button.unwrap();
        assert_eq!(button.reads, None, "{id}");
        button.widget.clone()
    };
    let bare = EditWidget {
        look: None,
        params: BTreeMap::new(),
        ..meter("cpu")
    };
    assert_eq!(of("cpu"), Some(meter("cpu")));
    let bar = EditWidget {
        look: Some(word("bar")),
        ..meter("memory")
    };
    assert_eq!(of("ram"), Some(bar));
    assert_eq!(of("bare"), Some(bare.clone()));
    let hidden = EditWidget {
        hide_value: true,
        ..bare
    };
    assert_eq!(of("old"), Some(hidden));
    assert_eq!(of("map"), None);

    // What this version does not know of it is kept: another widget, with values of each kind.
    let others = METERS.replace(
        "{ name: performance-meter } }",
        "{ name: my-clock, look: round, params: { hours: 24, seconds: false, face: dark } } }",
    );
    let mine = opened_in(&others, "en")
        .buttons
        .into_iter()
        .find(|one| one.id == "bare");
    let params = BTreeMap::from([
        (word("hours"), ParamValue::Number(24)),
        (word("seconds"), ParamValue::Flag(false)),
        (word("face"), choice("dark")),
    ]);
    let wanted = EditWidget {
        name: WidgetName::new("my-clock").unwrap(),
        look: Some(word("round")),
        params,
        hide_value: false,
    };
    assert_eq!(mine.unwrap().widget, Some(wanted));
}

/// A button with a widget, as the window adds it, with `more` over it.
fn added(id: &str, place: Place, at: Cell, widget: EditWidget) -> EditButton {
    EditButton {
        label: plinths_name(measure_of(&widget)).into(),
        tap: None,
        shows: true,
        cell: at,
        widget: Some(widget),
        ..new_button(id, place)
    }
}

#[test]
fn a_new_widget_is_written_and_loads() {
    let wide = Cell {
        row_span: 2,
        col_span: 2,
        ..cell(2, 0)
    };
    let pressed = EditButton {
        long_press: Some(keys("n")),
        look: Look {
            hide_label: true,
            tone: Some("success".into()),
            ..Look::default()
        },
        ..added("second", page(None, "main"), wide, in_gigabytes())
    };
    let first = added("first", page(None, "main"), cell(0, 3), meter("cpu"));
    let all = [Change::Add(first), Change::Add(pressed)];
    for (end, yaml) in both_ends(METERS) {
        let text = changed(&yaml, &all, None);
        let root = read(&text);
        let of = |id: &str| {
            let all = root["pages"][0]["components"].as_array().unwrap();
            all.iter().find(|one| one["id"] == id).unwrap().clone()
        };
        let name = "performance-meter";
        assert_eq!(
            of("first"),
            json!({ "id": "first", "position": { "row": 0, "col": 3 }, "label": "CPU", "widget": { "name": name, "look": "radar", "params": { "measure": "cpu" } } }),
            "{end}"
        );
        assert_eq!(
            of("second"),
            json!({
                "id": "second", "position": { "row": 2, "col": 0, "row_span": 2, "col_span": 2 }, "label": "RAM",
                "hide_label": true, "tone": "success", "long_press": { "keys": "n" },
                "widget": { "name": name, "look": "radar", "params": { "measure": "memory", "unit": "gb" } },
            }),
            "{end}"
        );
        // Nothing of what there was is touched.
        let (gone, _) = other_lines(&yaml, &text);
        assert_eq!(gone, Vec::<String>::new(), "{end}");
        let source = FsTemplateSource::new(ActionCatalog::default()).unwrap();
        let loaded = source.load_package(&TemplatePackage::single_file(text.as_str()));
        assert!(loaded.is_ok(), "{end}: {:?}", loaded.err());
        // And what is opened is what was added.
        let opened = opened_in(&text, "es");
        let first = opened.buttons.iter().find(|one| one.id == "first").unwrap();
        assert_eq!(first.widget, Some(meter("cpu")), "{end}");
    }
}

/// A widget goes where any button does, with all that is its own.
#[test]
fn a_widget_is_copied_moved_resized_and_taken_away_whole() {
    let yaml = METERS.replace("sidebar:\n", "  - id: more\n    components:\n      - { id: last, position: { row: 3, col: 3 }, keys: \"l\", label: \"Last\" }\nsidebar:\n");
    let more = || page(None, "more");
    for (end, yaml) in both_ends(&yaml) {
        let whole = |root: &Value, page: usize, id: &str| {
            let all = root["pages"][page]["components"].as_array().unwrap();
            let one = all.iter().find(|one| one["id"] == id);
            let mut one = one.unwrap_or_else(|| panic!("{end}: no `{id}`")).clone();
            let fields = one.as_object_mut().unwrap();
            fields.remove("id");
            (fields.remove("position").unwrap(), one)
        };
        let (_, ram) = whole(&read(&yaml), 0, "ram");
        assert!(ram["widget"].is_object());

        let text = changed(&yaml, &[copy("ram", "again", more(), cell(1, 1))], None);
        assert_eq!(
            whole(&read(&text), 1, "again"),
            (json!({ "row": 1, "col": 1 }), ram.clone())
        );
        assert_eq!(comments(&text), comments(&yaml), "{end}");
        // The copy is its own from then on.
        let all = [
            copy("ram", "again", more(), cell(1, 1)),
            of_widget("again", meter("cpu")),
        ];
        let root = read(&changed(&yaml, &all, None));
        assert_eq!(
            whole(&root, 1, "again").1["widget"]["params"]["measure"],
            "cpu"
        );
        assert_eq!(whole(&root, 0, "ram").1, ram, "{end}: the first one stays");

        let large = Cell {
            row_span: 2,
            ..cell(0, 2)
        };
        for place in [page(None, "main"), more()] {
            let at = usize::from(place == more());
            let change = Change::Cell {
                id: "ram".into(),
                place,
                cell: large,
            };
            let text = changed(&yaml, &[change], None);
            assert_eq!(whole(&read(&text), at, "ram").1, ram, "{end}");
            assert_eq!(
                sorted(texts(&comments(&text), true)),
                sorted(texts(&comments(&yaml), true))
            );
        }

        let text = changed(&yaml, &[remove("ram")], None);
        assert!(
            !text.contains("id: ram") && !text.contains("'bar'"),
            "{end}"
        );
        assert!(
            text.contains("# Its drawing.") && text.contains("id: bare"),
            "{end}"
        );
    }
}

/// A copy of one that shows a text, made a widget before it is saved: the first one stays.
#[test]
fn a_copy_of_a_text_is_a_widget_and_the_first_one_is_not() {
    for (end, yaml) in both_ends(WHOLE) {
        let all = [
            copy("meter", "again", page(None, "main"), cell(5, 5)),
            to_widget("again", meter("cpu")),
        ];
        let text = changed(&yaml, &all, Some("es"));
        let (was, is) = (read(&yaml), read(&text));
        let components = |root: &Value| root["pages"][0]["components"].as_array().unwrap().clone();
        assert_eq!(components(&is)[..3], components(&was)[..], "{end}");
        let again = &components(&is)[3];
        assert_eq!(again["label"], json!({ "en": "CPU", "es": "Uso" }), "{end}");
        assert_eq!(again["image"], "images/fire.png", "{end}");
        assert!(
            again["widget"].is_object() && again.get("show").is_none(),
            "{end}"
        );
        assert_eq!(comments(&text), comments(&yaml), "{end}");
    }
}

/// What the file says and is as the widget comes is not taken away for being said: only what is asked
/// is another one.
#[test]
fn what_is_said_as_the_widget_comes_stays_said() {
    let said = METERS.replace(
        "params: { measure: cpu } } }  # the radar",
        "params: { measure: cpu }, hide_value: false } }  # the radar",
    );
    assert_ne!(said, METERS);
    let gauge = EditWidget {
        look: Some(word("gauge")),
        ..meter("cpu")
    };
    for (end, yaml) in both_ends(&said) {
        let text = changed(&yaml, &[of_widget("cpu", gauge.clone())], None);
        let wanted = yaml.replace("look: radar,", "look: \"gauge\",");
        assert_eq!(text, wanted, "{end}");
    }
}
