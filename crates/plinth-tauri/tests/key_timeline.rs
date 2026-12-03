//! What every button of the bundled templates and of the 1.0 reference templates sends, recorded:
//! its keys, its batches and its waits, in the order they happen. Each press is made on a panel of
//! its own, with the WoW default keybinds, and compared with `tests/key-timeline.json`.
//!
//! The file is only rewritten with `PLINTH_UPDATE_FIXTURES=1`; any other run compares and never
//! writes.

use std::path::{Path, PathBuf};

use plinth_application::ports::{DisplayPrefs, KeySize, Layout};
use plinth_application::testing::{Entry, InMemoryConfigStore, Timeline};
use plinth_application::{KeyValue, Prefs};
use plinth_domain::SidebarSide;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_tauri_lib::commands::key_size_name;
use plinth_tauri_lib::panel::{NavIntentDto, Panel, PANEL_SIZE};
use serde_json::{json, Value};

/// The recorded timelines, relative to this crate.
const FIXTURE: &str = "tests/key-timeline.json";

/// Set it to rewrite [`FIXTURE`] with what the code sends now.
const UPDATE_VAR: &str = "PLINTH_UPDATE_FIXTURES";

/// The key size of every template that fits it.
const KEY_SIZE: KeySize = KeySize::Medium;

/// The key size of a template that does not fit [`KEY_SIZE`].
const FALLBACK_KEY_SIZE: KeySize = KeySize::Small;

/// Every template recorded, in order: its prefix in the file, its folder in this crate and its
/// name in that folder.
const TEMPLATES: [(&str, &str, &str); 7] = [
    ("bundled", "bundled-templates", "desktop/"),
    ("bundled", "bundled-templates", "wow-demo.yaml"),
    ("bundled", "bundled-templates", "wow-default-keys.yaml"),
    ("templates-v1", "tests/templates-v1", "full/"),
    ("templates-v1", "tests/templates-v1", "minimal.yaml"),
    (
        "templates-v1",
        "tests/templates-v1",
        "wow-default-keys.yaml",
    ),
    ("templates-v1", "tests/templates-v1", "wow-demo.yaml"),
];

type TestPanel = Panel<Timeline, StaticKeybindProvider, Timeline, InMemoryConfigStore>;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn config(key_size: KeySize) -> InMemoryConfigStore {
    InMemoryConfigStore::new(Prefs {
        key_size,
        sidebar_side: SidebarSide::Right,
        last_template: None,
        display: DisplayPrefs::default(),
        layout: Layout::default(),
    })
}

/// A new panel on `package`, with both its sender and its clock writing to `timeline`.
fn panel(
    package: &TemplatePackage,
    key_size: KeySize,
    timeline: &Timeline,
) -> Result<TestPanel, String> {
    Panel::new(
        package,
        StaticKeybindProvider::wow_defaults(),
        timeline.clone(),
        timeline.clone(),
        config(key_size),
        PANEL_SIZE,
    )
    .map_err(|e| e.to_string())
}

/// The key size the template is recorded with: [`KEY_SIZE`] if it fits, else
/// [`FALLBACK_KEY_SIZE`].
fn key_size_for(name: &str, package: &TemplatePackage) -> KeySize {
    if panel(package, KEY_SIZE, &Timeline::new()).is_ok() {
        return KEY_SIZE;
    }
    panel(package, FALLBACK_KEY_SIZE, &Timeline::new())
        .unwrap_or_else(|e| panic!("{name} does not load: {e}"));
    FALLBACK_KEY_SIZE
}

/// A timeline as the file holds it.
fn timeline_json(entries: &[Entry]) -> Value {
    let entries: Vec<Value> = entries
        .iter()
        .map(|entry| match entry {
            Entry::Emit(events) => {
                let events: Vec<Value> = events
                    .iter()
                    .map(|event| {
                        let value = match event.value {
                            KeyValue::Down => "down",
                            KeyValue::Up => "up",
                        };
                        json!([event.code.0, value])
                    })
                    .collect();
                json!({ "emit": events })
            }
            Entry::Sleep(duration) => {
                assert_eq!(
                    duration.subsec_nanos() % 1_000_000,
                    0,
                    "a wait of {duration:?} is not whole milliseconds"
                );
                json!({ "sleep_ms": duration.as_millis() as u64 })
            }
        })
        .collect();
    Value::Array(entries)
}

/// One press of `component` on a new panel, after `page` swipes forward: what it sent and waited.
fn press(
    name: &str,
    package: &TemplatePackage,
    key_size: KeySize,
    page: usize,
    component: &str,
) -> Value {
    let timeline = Timeline::new();
    let mut panel =
        panel(package, key_size, &timeline).unwrap_or_else(|e| panic!("{name} does not load: {e}"));
    for _ in 0..page {
        panel
            .answer_navigate(&NavIntentDto::NextPage)
            .unwrap_or_else(|e| panic!("{name}: a swipe: {e}"));
    }
    let seen = panel.render().view;
    assert_eq!(
        seen.location.page_index, page,
        "{name}: swiped to page {page}"
    );
    timeline.clear();
    panel
        .answer_press(component, &seen.key)
        .unwrap_or_else(|e| panic!("{name}: `{component}` on page {page}: {e}"));
    timeline_json(&timeline.entries())
}

/// Every button of one template: its pages in order with their components in the template's
/// order, then its sidebar once, pressed on page 0.
fn record_template(prefix: &str, folder: &str, name: &str) -> Vec<Value> {
    let package = TemplateDir::new(manifest_dir().join(folder))
        .read(name)
        .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e.0));
    let label = format!("{prefix}/{name}");
    let key_size = key_size_for(&label, &package);
    let entry = |page: String, component: &str, timeline: Value| {
        let mut entry = json!({
            "template": label,
            "page": page,
            "component": component,
            "timeline": timeline,
        });
        if key_size != KEY_SIZE {
            entry["keySize"] = json!(key_size_name(key_size));
        }
        entry
    };

    let mut probe = panel(&package, key_size, &Timeline::new()).unwrap();
    let page_count = probe.render().view.location.page_count;
    let mut entries = Vec::new();
    for page in 0..page_count {
        if page > 0 {
            probe.answer_navigate(&NavIntentDto::NextPage).unwrap();
        }
        let view = probe.render().view;
        assert_eq!(
            view.location.page_index, page,
            "{label}: swiped to page {page}"
        );
        for component in &view.page.components {
            let timeline = press(&label, &package, key_size, page, &component.id);
            entries.push(entry(view.key.clone(), &component.id, timeline));
        }
    }
    let sidebar = panel(&package, key_size, &Timeline::new())
        .unwrap()
        .render()
        .sidebar;
    for component in &sidebar {
        let timeline = press(&label, &package, key_size, 0, &component.id);
        entries.push(entry("sidebar".to_string(), &component.id, timeline));
    }
    entries
}

/// Every button of every template, as the file holds them.
fn record() -> Value {
    let entries: Vec<Value> = TEMPLATES
        .iter()
        .flat_map(|(prefix, folder, name)| record_template(prefix, folder, name))
        .collect();
    json!({ "templates": entries })
}

/// The first button whose recording differs from the file's, or the part of the file outside
/// them.
fn first_difference(recorded: &Value, on_file: &Value) -> String {
    let empty = Vec::new();
    let ours = recorded["templates"].as_array().unwrap_or(&empty);
    let theirs = on_file["templates"].as_array().unwrap_or(&empty);
    for (i, ours) in ours.iter().enumerate() {
        if theirs.get(i) != Some(ours) {
            return format!(
                "`{}` on page `{}` of `{}`",
                ours["component"].as_str().unwrap_or("?"),
                ours["page"].as_str().unwrap_or("?"),
                ours["template"].as_str().unwrap_or("?"),
            );
        }
    }
    format!("entry {} of the file", ours.len())
}

/// With `update`, writes `recorded` to `path` and gives `Ok`. Without it, compares `recorded`
/// with the file as JSON values and writes nothing: a missing file or a difference is an `Err`
/// naming the first button that differs.
fn check_or_update(path: &Path, recorded: &Value, update: bool) -> Result<(), String> {
    let hint = format!(
        "run `{UPDATE_VAR}=1 cargo test -p plinth-tauri --test key_timeline` and review the diff"
    );
    if update {
        let text = serde_json::to_string_pretty(recorded).map_err(|e| e.to_string())? + "\n";
        return std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("{} cannot be read ({e}); {hint}", path.display()))?;
    let on_file: Value = serde_json::from_str(&text)
        .map_err(|e| format!("{} is not JSON ({e}); {hint}", path.display()))?;
    if &on_file == recorded {
        return Ok(());
    }
    Err(format!(
        "the keys sent differ from {} at {}; {hint}",
        path.display(),
        first_difference(recorded, &on_file)
    ))
}

fn fixture() -> PathBuf {
    manifest_dir().join(FIXTURE)
}

#[test]
fn every_bundled_key_keeps_its_timeline() {
    let update = std::env::var_os(UPDATE_VAR).is_some();
    if let Err(message) = check_or_update(&fixture(), &record(), update) {
        panic!("{message}");
    }
}

#[test]
fn the_timeline_fixture_is_written_only_when_asked() {
    let path = std::env::temp_dir().join(format!("plinth-key-timeline-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let recorded = json!({ "templates": [] });

    let missing = check_or_update(&path, &recorded, false);
    assert!(missing.is_err(), "{missing:?}");
    assert!(!path.exists(), "a check wrote the file");

    assert_eq!(check_or_update(&path, &recorded, true), Ok(()));
    assert!(path.exists());

    let before = std::fs::read(&path).unwrap();
    let other = json!({ "templates": [{ "template": "bundled/x.yaml", "page": "root/#0",
        "component": "a", "timeline": [] }] });
    let differs = check_or_update(&path, &other, false);
    assert!(differs.is_err(), "{differs:?}");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "a check rewrote the file"
    );

    assert_eq!(check_or_update(&path, &recorded, false), Ok(()));
    std::fs::remove_file(&path).unwrap();
}
