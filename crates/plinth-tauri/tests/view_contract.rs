//! What the panel commands answer the UI, recorded. Each sequence calls the same functions the
//! `render_state`, `press` and `navigate` commands call, on the template of this contract
//! (`tests/fixtures/view-contract.yaml`, not a bundled one) with `Medium` keys, and the answers
//! are compared with `ui/src/testing/fixtures/view-contract.json`. A unit test of
//! the UI replays that file against the e2e fake backend, so the fake answers as Rust does.
//!
//! The file is only rewritten with `PLINTH_UPDATE_FIXTURES=1`; any other run compares and never
//! writes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion, MovingPictures};
use plinth_application::testing::{
    FakeClock, FakeInputSender, InMemoryConfigStore, ShowAllLaunchers,
};
use plinth_application::Prefs;
use plinth_domain::{Gesture, SidebarSide};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::TemplatePackage;
use plinth_tauri_lib::commands::key_size_name;
use plinth_tauri_lib::panel::{NavIntentDto, Panel, PANEL_SIZE};
use serde_json::{json, Value};

/// The recorded answers, relative to this crate.
const FIXTURE: &str = "../../ui/src/testing/fixtures/view-contract.json";

/// The template every sequence runs on, a copy of the demo the e2e fake mirrors by hand.
const CONTRACT_TEMPLATE: &str = include_str!("fixtures/view-contract.yaml");

/// Set it to rewrite [`FIXTURE`] with what the code answers now.
const UPDATE_VAR: &str = "PLINTH_UPDATE_FIXTURES";

/// The key size saved in every sequence. The layout is `Fill`, so the grid is the one of `Small`
/// keys, as the fake's.
const KEY_SIZE: KeySize = KeySize::Medium;

/// One step of a sequence: a command the UI calls, or the tray changing the template.
enum Step {
    RenderState,
    /// A press on a component, seen on the view on screen (its key).
    Press(&'static str, &'static str),
    /// A press on a component, seen on a view that is no longer on screen.
    PressStale(&'static str, &'static str),
    /// A change of view: the intent as the UI sends it, its `kind` and any id it names.
    Navigate(Value),
    TemplateChanged,
}

struct Sequence {
    name: &'static str,
    template: &'static str,
    steps: Vec<Step>,
}

/// The sidebar of the demo ends with this button; `page-buttons` adds its two before it.
const DEMO_QUIT: &str =
    "    - { id: quit, position: { row: 2, col: 0 }, action: \"app.quit\", label: \"Quit\" }\n";

/// The demo with a Prev and a Next button in the sidebar, in rows 3 and 4.
fn page_buttons_template() -> String {
    let yaml = CONTRACT_TEMPLATE.replace(
        DEMO_QUIT,
        &format!(
            "{}{}{DEMO_QUIT}",
            "    - { id: prev_page, position: { row: 3, col: 0 }, action: \"app.prev_page\", label: \"Prev\" }\n",
            "    - { id: next_page, position: { row: 4, col: 0 }, action: \"app.next_page\", label: \"Next\" }\n",
        ),
    );
    assert_ne!(yaml, CONTRACT_TEMPLATE, "the demo's quit button moved");
    yaml
}

/// The last button of the demo's first page; `folders` adds its folder button after it.
const DEMO_CHARACTER: &str = "      - { id: volume_down, position: { row: 0, col: 1 }, action: \"demo.open_map\", label: \"Volume down\", tone: danger }\n";

/// The demo's sidebar starts here; `folders` declares its folders before it.
const DEMO_SIDEBAR: &str = "sidebar:\n";

/// Three folders over the demo: `tools` (`close`), opened from the page `world`, opens `marks`
/// (`home`, two pages) and `bag` (`stay`). Each folder page has its own way back. Only `tools`
/// and its page have a `name`: the trail shows the other folders by their ids.
const FOLDERS: &str = r#"folders:
  - id: tools
    name: "Tools"
    after_press: close
    pages:
      - id: p0
        name: "Calls"
        components:
          - { id: raid_key, position: { row: 0, col: 0 }, keys: "r", label: "Ready" }
          - { id: open_marks, position: { row: 0, col: 1 }, action: "app.open_folder:marks", label: "Marks" }
          - { id: open_bag, position: { row: 0, col: 2 }, action: "app.open_folder:bag", label: "Bag" }
          - { id: raid_back, position: { row: 1, col: 0 }, action: "app.back", label: "Back" }
  - id: marks
    after_press: home
    pages:
      - id: p0
        components:
          - { id: mark_1, position: { row: 0, col: 0 }, keys: "1", label: "Mark 1" }
          - { id: marks_home_0, position: { row: 0, col: 1 }, action: "app.home", label: "Home" }
      - id: p1
        components:
          - { id: mark_2, position: { row: 0, col: 0 }, keys: "2", label: "Mark 2" }
          - { id: marks_home_1, position: { row: 0, col: 1 }, action: "app.home", label: "Home" }
  - id: bag
    after_press: stay
    pages:
      - id: p0
        components:
          - { id: bag_key, position: { row: 0, col: 0 }, keys: "b", label: "Loot" }
          - { id: bag_back, position: { row: 0, col: 1 }, action: "app.back", label: "Back" }
"#;

/// The demo with folders: a `Tools` button on the page `world` and the three [`FOLDERS`].
fn folders_template() -> String {
    let with_button = CONTRACT_TEMPLATE.replace(
        DEMO_CHARACTER,
        &format!(
            "{DEMO_CHARACTER}{}",
            "      - { id: open_tools, position: { row: 0, col: 2 }, action: \"app.open_folder:tools\", label: \"Tools\" }\n",
        ),
    );
    assert_ne!(
        with_button, CONTRACT_TEMPLATE,
        "the demo's volume_down button moved"
    );
    let yaml = with_button.replace(DEMO_SIDEBAR, &format!("{FOLDERS}{DEMO_SIDEBAR}"));
    assert_ne!(yaml, with_button, "the demo's sidebar moved");
    yaml
}

/// The demo's switch-side button; `lock-rules` gives it a rule of its own.
const DEMO_SWITCH_SIDE: &str = "    - { id: switch_side, position: { row: 1, col: 0 }, action: \"app.switch_sidebar\", label: \"Switch side\" }\n";

/// The last button of the demo's page `gear`; `lock-rules` adds its Prev button after it.
const DEMO_SPELLBOOK: &str = "      - { id: apps, position: { row: 0, col: 1 }, action: \"demo.open_bags\", label: \"Apps\" }\n";

/// The demo with lock rules of its own: the swipe goes through the lock, Switch side stops with
/// it, and the sidebar gains a key the lock stops (`Quiet`, row 3) and a Next button it does not
/// (row 4). They are in the sidebar so every page shows them. The page `gear` gains a Prev button
/// that keeps the default rule, so the lock still stops a button's move while the swipe goes
/// through.
fn lock_rules_template() -> String {
    let with_prev = CONTRACT_TEMPLATE.replace(
        DEMO_SPELLBOOK,
        &format!(
            "{DEMO_SPELLBOOK}{}",
            "      - { id: prev, position: { row: 0, col: 2 }, action: \"app.prev_page\", label: \"Prev\" }\n",
        ),
    );
    assert_ne!(with_prev, CONTRACT_TEMPLATE, "the demo's apps button moved");
    let with_side = with_prev.replace(
        DEMO_SWITCH_SIDE,
        &DEMO_SWITCH_SIDE.replace(" }\n", ", disabled_when_locked: true }\n"),
    );
    assert_ne!(with_side, with_prev, "the demo's switch-side button moved");
    let with_buttons = with_side.replace(
        DEMO_QUIT,
        &format!(
            "{DEMO_QUIT}{}{}",
            "    - { id: quiet, position: { row: 3, col: 0 }, keys: \"q\", label: \"Quiet\", disabled_when_locked: true }\n",
            "    - { id: next, position: { row: 4, col: 0 }, action: \"app.next_page\", label: \"Next\", disabled_when_locked: false }\n",
        ),
    );
    assert_ne!(with_buttons, with_side, "the demo's quit button moved");
    let yaml = with_buttons.replace(
        DEMO_SIDEBAR,
        &format!("swipe_disabled_when_locked: false\n{DEMO_SIDEBAR}"),
    );
    assert_ne!(yaml, with_buttons, "the demo's sidebar moved");
    yaml
}

/// The demo with `Autorun`, a button that holds W, after the last button of the page `world`.
fn hold_template() -> String {
    let yaml = CONTRACT_TEMPLATE.replace(
        DEMO_CHARACTER,
        &format!(
            "{DEMO_CHARACTER}{}",
            "      - { id: autorun, position: { row: 0, col: 2 }, hold: \"w\", label: \"Autorun\" }\n",
        ),
    );
    assert_ne!(
        yaml, CONTRACT_TEMPLATE,
        "the demo's volume_down button moved"
    );
    yaml
}

/// The demo with the lock with a tone, and another name, tone and border while it is on; a mouse button on
/// the page with another name and colour then; and one that writes nothing, in the sidebar.
fn toggles_template() -> String {
    const LOCK: &str = r#"action: "app.toggle_lock", label: "Lock" }"#;
    assert_eq!(CONTRACT_TEMPLATE.matches(LOCK).count(), 1);
    let yaml = CONTRACT_TEMPLATE.replace(
        LOCK,
        r##"action: "app.toggle_lock", label: "Lock", tone: danger, show: { source: self.toggle, states: [{ value: on, label: "Locked", tone: success, style: { color.button.border: "#ffffff" } }] } }"##,
    );
    let mouse = r##"      - { id: page_mouse, position: { row: 0, col: 2 }, action: "app.toggle_mouse_guard", label: "Mouse", show: { source: self.toggle, states: [{ value: on, label: "Kept off", style: { color.button.text.rest: "#102030" } }] } }
"##;
    assert_eq!(yaml.matches(DEMO_CHARACTER).count(), 1);
    let yaml = yaml.replace(DEMO_CHARACTER, &format!("{DEMO_CHARACTER}{mouse}"));
    assert!(yaml.ends_with(DEMO_QUIT));
    format!("{yaml}    - {{ id: mouse, position: {{ row: 3, col: 0 }}, action: \"app.toggle_mouse_guard\", label: \"Mouse\", tone: danger }}\n")
}

/// The template of a sequence, by its name in the file.
fn template(name: &str) -> String {
    match name {
        "demo" => CONTRACT_TEMPLATE.to_string(),
        "page-buttons" => page_buttons_template(),
        "folders" => folders_template(),
        "lock-rules" => lock_rules_template(),
        "hold" => hold_template(),
        "toggles" => toggles_template(),
        other => panic!("no template `{other}`"),
    }
}

fn sequences() -> Vec<Sequence> {
    use Step::*;
    vec![
        Sequence {
            name: "swipes",
            template: "demo",
            steps: vec![
                RenderState,
                Navigate(json!({ "kind": "nextPage" })),
                Navigate(json!({ "kind": "nextPage" })),
                Navigate(json!({ "kind": "nextPage" })),
                Navigate(json!({ "kind": "prevPage" })),
                Navigate(json!({ "kind": "prevPage" })),
                Navigate(json!({ "kind": "prevPage" })),
            ],
        },
        Sequence {
            name: "lock",
            template: "demo",
            steps: vec![
                RenderState,
                Press("lock", "root/world"),
                Navigate(json!({ "kind": "nextPage" })),
                Press("quit", "root/world"),
                Press("lock", "root/world"),
                Navigate(json!({ "kind": "nextPage" })),
            ],
        },
        Sequence {
            name: "side",
            template: "demo",
            steps: vec![
                RenderState,
                Press("switch_side", "root/world"),
                Press("switch_side", "root/world"),
            ],
        },
        Sequence {
            name: "game-press",
            template: "demo",
            steps: vec![RenderState, Press("volume_up", "root/world")],
        },
        Sequence {
            name: "template-change",
            template: "demo",
            steps: vec![
                RenderState,
                Navigate(json!({ "kind": "nextPage" })),
                Press("lock", "root/gear"),
                TemplateChanged,
                RenderState,
            ],
        },
        Sequence {
            name: "page-buttons",
            template: "page-buttons",
            steps: vec![
                RenderState,
                Press("prev_page", "root/world"),
                Press("next_page", "root/world"),
                Press("next_page", "root/gear"),
                Press("next_page", "root/progress"),
                Press("prev_page", "root/progress"),
                Press("lock", "root/gear"),
                Press("next_page", "root/gear"),
            ],
        },
        // A press seen on a view that has gone is refused, on the page and in the sidebar, and
        // one on the view on screen only reaches what it shows.
        Sequence {
            name: "stale",
            template: "demo",
            steps: vec![
                RenderState,
                Press("volume_up", "root/world"),
                Navigate(json!({ "kind": "nextPage" })),
                PressStale("volume_up", "root/world"),
                PressStale("lock", "root/world"),
                Press("volume_up", "root/gear"),
                Press("browser", "root/gear"),
            ],
        },
        // Folders open from a button, nest, turn their pages, close by swiping back on their
        // first page and all at once with home.
        Sequence {
            name: "folders",
            template: "folders",
            steps: vec![
                RenderState,
                Press("open_tools", "root/world"),
                Press("open_marks", "tools/p0"),
                Navigate(json!({ "kind": "nextPage" })),
                Navigate(json!({ "kind": "prevPage" })),
                Navigate(json!({ "kind": "prevPage" })),
                Press("open_marks", "tools/p0"),
                Navigate(json!({ "kind": "home" })),
            ],
        },
        // After a key of a folder page: `close` closes the folder, `home` goes back to the root
        // and `stay` keeps it open.
        Sequence {
            name: "after-press",
            template: "folders",
            steps: vec![
                RenderState,
                Press("open_tools", "root/world"),
                Press("raid_key", "tools/p0"),
                Press("open_tools", "root/world"),
                Press("open_marks", "tools/p0"),
                Press("mark_1", "marks/p0"),
                Press("open_tools", "root/world"),
                Press("open_bag", "tools/p0"),
                Press("bag_key", "bag/p0"),
            ],
        },
        // With the lock on, a key of a folder page is sent and the folder stays open.
        Sequence {
            name: "locked-folder",
            template: "folders",
            steps: vec![
                RenderState,
                Press("open_tools", "root/world"),
                Press("lock", "tools/p0"),
                Press("raid_key", "tools/p0"),
            ],
        },
        // With the lock on, the Home button of a folder page is dimmed and refused, and the view
        // stays; unlocked, it is pressable again.
        Sequence {
            name: "locked-home",
            template: "folders",
            steps: vec![
                RenderState,
                Press("open_tools", "root/world"),
                Press("open_marks", "tools/p0"),
                Press("lock", "marks/p0"),
                Press("marks_home_0", "marks/p0"),
                Press("lock", "marks/p0"),
            ],
        },
        // A template with lock rules of its own: with the lock on, its key `quiet` is dimmed and
        // refused, its `next` button and the swipe still move, while `prev`, with the default
        // rule, and `switch_side` are refused. Unlocked, `quiet` is pressable again. It never
        // presses quit, which the fake does not model.
        Sequence {
            name: "lock-rules",
            template: "lock-rules",
            steps: vec![
                RenderState,
                Press("lock", "root/world"),
                Press("quiet", "root/world"),
                Press("next", "root/world"),
                Press("prev", "root/gear"),
                Navigate(json!({ "kind": "nextPage" })),
                Press("switch_side", "root/progress"),
                Press("lock", "root/progress"),
                Press("quiet", "root/progress"),
            ],
        },
        // A button that holds a key: a tap holds it and the next lets it go; it stays held on
        // another page; the lock lets it go; it holds through the lock, and stays held when the
        // lock goes off.
        Sequence {
            name: "hold",
            template: "hold",
            steps: vec![
                RenderState,
                Press("autorun", "root/world"),
                Press("autorun", "root/world"),
                Press("autorun", "root/world"),
                Navigate(json!({ "kind": "nextPage" })),
                Navigate(json!({ "kind": "prevPage" })),
                Press("lock", "root/world"),
                Press("autorun", "root/world"),
                Press("lock", "root/world"),
                Press("autorun", "root/world"),
            ],
        },
        // The lock and the mouse, however they are turned: by any of their buttons, and by another template.
        Sequence {
            name: "toggles",
            template: "toggles",
            steps: vec![
                Step::RenderState,
                Step::Press("lock", "root/world"),
                Step::Press("page_mouse", "root/world"),
                Step::Navigate(json!({ "kind": "nextPage" })),
                Step::Press("mouse", "root/world"),
                Step::Press("lock", "root/world"),
                Step::Press("lock", "root/world"),
                Step::TemplateChanged,
                Step::RenderState,
            ],
        },
    ]
}

type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

/// A panel of `yaml` with every launcher shown.
fn panel(yaml: &str) -> TestPanel {
    let mut panel = Panel::new(
        &TemplatePackage::single_file(yaml),
        StaticKeybindProvider::demo(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::new(Prefs {
            key_size: KEY_SIZE,
            sidebar_side: SidebarSide::Right,
            last_template: None,
            display: DisplayPrefs::default(),
            layout: Layout::default(),
            motion: Motion::default(),
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
        }),
        PANEL_SIZE,
    )
    .expect("the template loads");
    panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
    panel
}

/// A step as the file holds it: the call, its arguments as the UI sends them and the answer, or
/// the event.
fn record_step(panel: &mut TestPanel, yaml: &str, step: &Step) -> Value {
    let (call, args) = match step {
        Step::RenderState => ("render_state", json!({})),
        Step::Press(id, seen) | Step::PressStale(id, seen) => {
            ("press", json!({ "componentId": id, "viewKey": seen }))
        }
        Step::Navigate(intent) => ("navigate", json!({ "intent": intent })),
        Step::TemplateChanged => {
            panel
                .switch_template("view-contract.yaml", &TemplatePackage::single_file(yaml))
                .expect("the same template loads again");
            return json!({ "event": "templateChanged" });
        }
    };
    // The arguments are read with the serde the command reads them with.
    let view = match step {
        Step::RenderState => panel.render(),
        Step::Press(_, seen) | Step::PressStale(_, seen) => {
            // A typo in a key must not record a stale press by mistake, nor the other way round.
            let on_screen = panel.render().view.key;
            if matches!(step, Step::Press(..)) {
                assert_eq!(*seen, on_screen, "a press seen on the view on screen");
            } else {
                assert_ne!(*seen, on_screen, "a press seen on a view that has gone");
            }
            let id: String = serde_json::from_value(args["componentId"].clone()).unwrap();
            let key: String = serde_json::from_value(args["viewKey"].clone()).unwrap();
            let answer = panel
                .answer_press(&id, &key, false, Gesture::Tap)
                .expect("a press the UI can make");
            assert!(!answer.quit, "the UI never sees the answer of a quit");
            answer.view
        }
        Step::Navigate(_) => {
            let intent: NavIntentDto = serde_json::from_value(args["intent"].clone()).unwrap();
            panel.answer_navigate(&intent).expect("a swipe")
        }
        Step::TemplateChanged => unreachable!("answered above"),
    };
    json!({ "call": call, "args": args, "answer": serde_json::to_value(view).unwrap() })
}

/// Every sequence run on a panel of its own, as the file holds it.
fn record() -> Value {
    let sequences: Vec<Value> = sequences()
        .iter()
        .map(|sequence| {
            let yaml = template(sequence.template);
            let mut panel = panel(&yaml);
            let steps: Vec<Value> = sequence
                .steps
                .iter()
                .map(|step| record_step(&mut panel, &yaml, step))
                .collect();
            json!({ "name": sequence.name, "template": sequence.template, "steps": steps })
        })
        .collect();
    json!({ "keySize": key_size_name(KEY_SIZE), "sequences": sequences })
}

/// Where the first difference between two recordings is: the first sequence and step that
/// differ, or the part of the file outside them.
fn first_difference(recorded: &Value, on_file: &Value) -> String {
    if recorded["keySize"] != on_file["keySize"] {
        return "the key size".to_string();
    }
    let empty = Vec::new();
    let ours = recorded["sequences"].as_array().unwrap_or(&empty);
    let theirs = on_file["sequences"].as_array().unwrap_or(&empty);
    for (i, ours) in ours.iter().enumerate() {
        let name = ours["name"].as_str().unwrap_or("?");
        let Some(theirs) = theirs.get(i) else {
            return format!("sequence `{name}` is not in the file");
        };
        if ours["name"] != theirs["name"] || ours["template"] != theirs["template"] {
            return format!(
                "sequence {i} is `{name}` but the file has `{}`",
                theirs["name"]
            );
        }
        let our_steps = ours["steps"].as_array().unwrap_or(&empty);
        let their_steps = theirs["steps"].as_array().unwrap_or(&empty);
        for (j, step) in our_steps.iter().enumerate() {
            if their_steps.get(j) != Some(step) {
                return format!("sequence `{name}`, step {j}");
            }
        }
        if their_steps.len() != our_steps.len() {
            return format!("sequence `{name}`, step {}", our_steps.len());
        }
    }
    format!("sequence {} of the file", ours.len())
}

/// With `update`, writes `recorded` to `path` and gives `Ok`. Without it, compares `recorded`
/// with the file as JSON values and writes nothing: a missing file or a difference is an `Err`
/// naming where it is.
fn check_or_update(path: &Path, recorded: &Value, update: bool) -> Result<(), String> {
    let hint = format!(
        "run `{UPDATE_VAR}=1 cargo test -p plinth-tauri --test view_contract` and review the diff"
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
        "the answers differ from {} at {}; {hint}",
        path.display(),
        first_difference(recorded, &on_file)
    ))
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE)
}

#[test]
fn the_recorded_answers_match_the_fixture() {
    let update = std::env::var_os(UPDATE_VAR).is_some();
    if let Err(message) = check_or_update(&fixture(), &record(), update) {
        panic!("{message}");
    }
}

#[test]
fn the_contract_carries_the_style_of_a_button_with_a_tone() {
    let recorded = record();
    let first = &recorded["sequences"][0]["steps"][0];
    assert_eq!(first["call"], "render_state");
    let components = first["answer"]["view"]["page"]["components"]
        .as_array()
        .expect("the first answer shows a page");
    let volume_down = components
        .iter()
        .find(|c| c["id"] == "volume_down")
        .expect("the demo's first page has `volume_down`");
    // `tone: danger` in the default theme, as Rust resolves it.
    assert_eq!(
        volume_down["style"],
        json!({
            "--plinth-color-button-background-rest": "#491d20",
            "--plinth-color-button-text-rest": "#f7e3e5",
            "--plinth-color-button-border": "#e23645",
            "--plinth-color-button-background-pressed": "#63272c",
            "--plinth-color-button-icon-rest": "#f7e3e5",
            "--plinth-color-button-halo-rest": "#00000000",
            "--plinth-color-button-chip-background-rest": "#00000000",
            // The sublabel follows the tone's text.
            "--plinth-color-button-secondary-text-rest": "#f7e3e5",
        })
    );
}

#[test]
fn the_fixture_is_written_only_when_asked() {
    let path = std::env::temp_dir().join(format!("plinth-view-contract-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let recorded = json!({ "keySize": "medium", "sequences": [] });

    let missing = check_or_update(&path, &recorded, false);
    assert!(missing.is_err(), "{missing:?}");
    assert!(!path.exists(), "a check wrote the file");

    assert_eq!(check_or_update(&path, &recorded, true), Ok(()));
    assert!(path.exists());

    let before = std::fs::read(&path).unwrap();
    let other = json!({ "keySize": "large", "sequences": [] });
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
