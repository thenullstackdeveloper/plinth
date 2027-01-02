//! What `docs/templates.md` says a template can change of a widget: its example is used as it is
//! written, and its table has the parts of the widget Plinth brings, each in its drawings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use plinth_application::testing::{FakeClock, FakeInputSender, FakeReadings, InMemoryConfigStore};
use plinth_application::{PartKind, SettingKind, SystemReadings, WidgetCard, Widgets};
use plinth_domain::{LanguageTag, LocalTime, WidgetName};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::plugins::WasmWidgets;
use plinth_infra::template_dir::TemplateDir;
use plinth_tauri_lib::commands::template_checks_of;
use plinth_tauri_lib::panel::{Panel, PANEL_SIZE};
use serde_json::json;

const SECTION: &str = "### What a template changes of a widget";
const METER: &str = "performance-meter";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What the page says under [`SECTION`].
fn section() -> String {
    let page = std::fs::read_to_string(repo().join("docs/templates.md")).unwrap();
    let page = page.replace("\r\n", "\n");
    let (_, after) = page.split_once(&format!("{SECTION}\n")).expect("it has it");
    let (section, _) = after.split_once("\n### ").expect("and another after it");
    section.to_string()
}

/// Its one example in YAML.
fn example() -> String {
    let section = section();
    let mut blocks = section.split("```yaml\n").skip(1);
    let block = blocks.next().expect("it has an example");
    assert!(blocks.next().is_none(), "only one of them is read here");
    block.split_once("```").unwrap().0.to_string()
}

fn card() -> Arc<WidgetCard> {
    let widgets = WasmWidgets::builtin(&repo());
    widgets.card(&WidgetName::new(METER).unwrap()).unwrap()
}

#[test]
fn the_example_of_the_guide_is_used_as_it_is() {
    let root = std::env::temp_dir().join(format!("plinth-widget-guide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let own = root.join("t/widgets").join(METER);
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("widget.yaml"), example()).unwrap();
    let picture = include_bytes!("../bundled-templates/desktop/images/media.webp");
    let text = example();
    let pictures = text.split('"').filter(|said| said.ends_with(".webp"));
    for name in pictures {
        std::fs::write(own.join(name), picture).unwrap();
    }
    let yaml = r#"schema_version: "1.0"
metadata: { game: "Windows", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: radar, position: { row: 0, col: 0 }, widget: { name: performance-meter } }
      - { id: gauge, position: { row: 0, col: 1 }, widget: { name: performance-meter, look: gauge } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;
    std::fs::write(root.join("t/template.yaml"), yaml).unwrap();
    let mut panel = Panel::new(
        &TemplateDir::new(root.clone()).read("t/").unwrap(),
        StaticKeybindProvider::demo(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::default(),
        PANEL_SIZE,
    )
    .expect("the template loads");
    let _ = std::fs::remove_dir_all(&root);
    panel.set_widgets(Arc::new(WasmWidgets::builtin(&repo())));
    let readings = Arc::new(FakeReadings::at(LocalTime {
        year: 2026,
        month: 12,
        day: 10,
        hour: 13,
        minute: 5,
        second: 9,
    }));
    readings.set_cpu_load(Ok(Some(46)));
    panel.set_readings(readings as Arc<dyn SystemReadings>);
    panel.read_due(Instant::now());

    let checks = serde_json::to_value(template_checks_of(&panel)).unwrap();
    assert_eq!(checks["widgets"], json!([]));
    let view = serde_json::to_value(panel.render()).unwrap();
    let [radar, gauge] = [0, 1].map(|i| view["view"]["page"]["components"][i].clone());
    assert_eq!(radar["widget"]["parts"]["signal"], "#7dffa0");
    assert_eq!(radar["widget"]["parts"]["turn"], "2500ms");
    assert_eq!(radar["widget"]["numbers"]["warn"], 75);
    assert_eq!(radar["widget"]["numbers"]["alarm"], 90);
    assert_eq!(radar.get("imageId"), None);
    assert!(gauge["imageId"].is_string(), "{gauge}");
}

/// What is between backticks in `cell`.
fn named(cell: &str) -> Vec<String> {
    let names = cell.split('`').skip(1).step_by(2);
    names.map(str::to_string).collect()
}

/// The parts of each drawing, as the table of the guide has them.
fn told() -> BTreeMap<String, BTreeSet<String>> {
    let mut told: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let section = section();
    for row in section.lines().filter(|line| line.starts_with("| `")) {
        let cells: Vec<&str> = row.split('|').collect();
        for look in named(cells[2]) {
            told.entry(look).or_default().extend(named(cells[1]));
        }
    }
    told
}

/// C43: the picture of the warning is in the table, in the drawings that have it; where the guide says
/// which picture a level has; and by its name in the page of the buttons.
#[test]
fn the_guide_has_the_picture_of_the_warning() {
    let told = told();
    for (look, has) in [("radar", false), ("gauge", true), ("bar", true)] {
        assert_eq!(told[look].contains("glass_warn"), has, "{look}");
    }
    let section = section();
    let (_, rule) = section.split_once("\n- **`glass` goes").expect("the rule");
    let rule = rule.split("\n\n").next().unwrap();
    for part in ["glass_warn", "glass_alarm"] {
        assert!(rule.contains(&format!("`{part}`")), "{part}: {rule}");
    }

    let page = std::fs::read_to_string(repo().join("docs/using-plinth.md")).unwrap();
    let card = card();
    let parts = card.looks.iter().flat_map(|look| &look.parts);
    for part in parts.filter(|part| part.kind == PartKind::Image) {
        let name = &part.label[&LanguageTag::english()];
        assert!(page.contains(&format!("`{name}`")), "{name}");
    }
}

#[test]
fn the_guide_has_each_part_of_each_drawing() {
    let told = told();
    let card = card();
    let looks = card.looks.iter().map(|look| {
        let parts = look.parts.iter().map(|part| part.id.as_str().to_string());
        (look.id.as_str().to_string(), parts.collect())
    });
    assert_eq!(told, looks.collect());
}

/// The ends of each limit, and those of the time of a turn.
#[test]
fn the_guide_has_the_ranges_of_the_widget() {
    let section = section().replace("\n  ", " ");
    let card = card();
    let range = |id: &str| {
        let setting = card.settings.iter().find(|one| one.id.as_str() == id);
        match setting.expect("it has it").kind {
            SettingKind::Number { min, max, .. } => format!("from {min} to {max}"),
            _ => panic!("`{id}` is a number"),
        }
    };
    for kind in ["warn", "alarm"] {
        let (cpu, memory) = (format!("cpu_{kind}"), format!("memory_{kind}"));
        assert_eq!(range(&cpu), range(&memory));
        let said = format!("`{cpu}` and `{memory}`, {}", range(&cpu));
        assert!(section.contains(&said), "{said}");
    }
    let times = card.looks.iter().flat_map(|look| &look.parts);
    let times = times.filter_map(|part| match part.kind {
        PartKind::Time { min_ms, max_ms, .. } => Some((min_ms / 1000, max_ms / 1000)),
        _ => None,
    });
    for (min, max) in times {
        let said = format!("from {min} to {max} seconds");
        assert!(section.contains(&said), "{said}");
    }
}
