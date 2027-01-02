//! What a template changes of a widget in its `widgets/`, from its files to what the page is
//! sent: with the card, the drawings and the brain of the widget Plinth brings. Only what is
//! read of the system is made up.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use plinth_application::ports::MovingPictures;
use plinth_application::testing::{FakeClock, FakeInputSender, FakeReadings, InMemoryConfigStore};
use plinth_application::{ConfigStore, KeyEvent, SystemReadings};
use plinth_domain::{Gesture, LanguageTag, LocalTime, MemoryUse, ScanCode};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::plugins::WasmWidgets;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_tauri_lib::commands::template_checks_of;
use plinth_tauri_lib::panel::{Panel, PANEL_SIZE};
use plinth_tauri_lib::templates::{check_template, pick_startup_template, TemplateFolders};
use serde_json::{json, Value};

const EVERY: Duration = Duration::from_millis(2000);
const LOOKS: [&str; 3] = ["radar", "gauge", "bar"];
const FILE: &str = "widgets/performance-meter/widget.yaml";

/// A picture that is only its colour, which is how the page tells one from another.
fn svg(colour: &str) -> Vec<u8> {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" viewBox="0 0 8 8"><rect width="8" height="8" fill="{colour}"/></svg>"##)
        .into_bytes()
}

const FACE: &str = "#206040";
const GLASS: &str = "#2040c0";
const GLASS_WARN: &str = "#806020";
const GLASS_ALARM: &str = "#604080";

/// A folder of templates, of the test alone, which goes away with it.
struct Folder {
    root: PathBuf,
}

impl Folder {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "plinth-template-widgets-{}-{test}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    /// With the template `t/`, of a page with `buttons`, whose `widget.yaml` says `says`.
    fn with(test: &str, buttons: &[String], says: &str) -> Self {
        let folder = Self::new(test);
        folder.template("t", buttons, says);
        folder
    }

    fn template(&self, name: &str, buttons: &[String], says: &str) {
        let buttons: String = buttons
            .iter()
            .map(|button| format!("      - {{ {button} }}\n"))
            .collect();
        let yaml = format!(
            r#"schema_version: "1.0"
metadata: {{ game: "Windows", version: "1.0", author: "plinth" }}
pages:
  - id: main
    components:
{buttons}sidebar:
  default_side: right
  components:
    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"#
        );
        self.write(&format!("{name}/template.yaml"), yaml.as_bytes());
        self.write(
            &format!("{name}/{FILE}"),
            format!("version: 1\n{says}").as_bytes(),
        );
        self.write(&format!("{name}/face.svg"), &svg(FACE));
        for (_, glass, colour) in PICTURES {
            let glass = format!("{name}/widgets/performance-meter/{glass}");
            self.write(&glass, &svg(colour));
        }
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let file = self.root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }

    fn remove(&self, path: &str) {
        std::fs::remove_file(self.root.join(path)).unwrap();
    }

    /// The template `name`, as it is now in the folder.
    fn read(&self, name: &str) -> TemplatePackage {
        TemplateDir::new(self.root.clone()).read(name).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

/// A panel with the widgets of Plinth, and what it reads, which the test changes.
struct Meters {
    panel: TestPanel,
    readings: Arc<FakeReadings>,
    start: Instant,
    rounds: u32,
}

impl Meters {
    fn on(package: &TemplatePackage) -> Self {
        Self::with_prefs(package, InMemoryConfigStore::default())
    }

    fn with_prefs(package: &TemplatePackage, config: InMemoryConfigStore) -> Self {
        let mut panel = Panel::new(
            package,
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            config,
            PANEL_SIZE,
        )
        .expect("the template loads");
        let readings = Arc::new(FakeReadings::at(LocalTime {
            year: 2026,
            month: 12,
            day: 10,
            hour: 13,
            minute: 5,
            second: 9,
        }));
        panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        panel.set_widgets(Arc::new(WasmWidgets::builtin(&repo)));
        Self {
            panel,
            readings,
            start: Instant::now(),
            rounds: 0,
        }
    }

    /// The buttons of the page once the processor is at `load`, and the memory too.
    fn at(&mut self, load: u8) -> Vec<Value> {
        const GIB: u64 = 1024 * 1024 * 1024;
        self.readings.set_cpu_load(Ok(Some(load)));
        self.readings.set_memory(Some(MemoryUse {
            total_bytes: 100 * GIB,
            available_bytes: (100 - u64::from(load)) * GIB,
        }));
        self.panel.read_due(self.start + EVERY * self.rounds);
        self.rounds += 1;
        self.buttons()
    }

    fn buttons(&self) -> Vec<Value> {
        let view = serde_json::to_value(self.panel.render()).unwrap();
        let buttons = &view["view"]["page"]["components"];
        buttons.as_array().unwrap().clone()
    }

    /// The colour of the picture under `button`, if it has one.
    fn picture(&self, button: &Value) -> Option<String> {
        let id = button.get("imageId")?.as_str().unwrap();
        let images = self.panel.template_images();
        let uri = images.get(id).unwrap_or_else(|| panic!("no image `{id}`"));
        let base64 = uri.strip_prefix("data:image/svg+xml;base64,").unwrap();
        let of = |colour: &&str| plinth_tauri_lib::data_uri::base64(&svg(colour)) == base64;
        let colour = [FACE, GLASS, GLASS_WARN, GLASS_ALARM].into_iter().find(of);
        Some(colour.expect("it is one of these").to_string())
    }

    /// What the review of the template says of its widgets, in an order of its own.
    fn said(&self) -> Vec<Value> {
        let checks = serde_json::to_value(template_checks_of(&self.panel)).unwrap();
        let said = checks["widgets"].as_array();
        let mut said = said.expect("the review speaks of the widgets").clone();
        said.sort_by_key(Value::to_string);
        said
    }
}

/// A button with the meter and `with`, in the column `col`.
fn meter(col: usize, with: &str) -> String {
    format!(
        "id: b{col}, position: {{ row: 0, col: {col} }}, label: \"B{col}\", widget: {{ name: performance-meter{with} }}"
    )
}

/// One of each look.
fn one_of_each() -> Vec<String> {
    let looks = LOOKS.iter().enumerate();
    looks
        .map(|(col, look)| meter(col, &format!(", look: {look}")))
        .collect()
}

/// The colour `part` of the key of `button`.
fn of_key(button: &Value, part: &str) -> String {
    let colour = &button["style"][format!("--plinth-color-button-{part}")];
    colour.as_str().unwrap_or("none of its own").to_string()
}

// --- C17: what it changes ---

/// Every colour of every look, none of them one that Plinth would choose: dark on a dark key,
/// and one that lets the key through.
const COLOURS: &str = r##"looks:
  radar:
    signal: "#2a2e40"
    signal_alarm: "#5f150a"
    mark: "#7DFFA080"
    key_alarm: "#5e1409"
    text_alarm: "#ffe0d0"
    border_alarm: "#ff8800"
  gauge:
    fill: "#101010"
    fill_warn: "#3d3300"
    fill_alarm: "#012345"
    key_warn: "#332b00"
    text_warn: "#fff0a0"
    border_warn: "#c0a000"
    key_alarm: "#300000"
    text_alarm: "#ffd0d0"
    border_alarm: "#ff0000"
  bar:
    fill: "#00d050"
    key_alarm: "#200020"
"##;

/// As they are written, in every button of that look, whatever its own colours are: those of
/// the drawing and, in the level each is for, those of the key.
#[test]
fn the_colours_of_a_template_go_to_all_its_meters() {
    let mut buttons = one_of_each();
    buttons.push(format!(
        "{}, tone: success, style: {{ color.button.background.rest: \"#abcdef\", color.button.icon.rest: \"#fedcba\" }}",
        meter(3, ", params: { measure: memory }")
    ));
    buttons.push(meter(
        4,
        ", look: gauge, params: { measure: memory, unit: gb }",
    ));
    let folder = Folder::with("colours", &buttons, COLOURS);
    let plain = Folder::with("plain", &buttons, "");
    let (mut meters, mut plain) = (
        Meters::on(&folder.read("t/")),
        Meters::on(&plain.read("t/")),
    );
    let key = |button: &Value| {
        [
            "background-rest",
            "background-pressed",
            "text-rest",
            "icon-rest",
            "border",
        ]
        .map(|part| of_key(button, part))
    };
    // The memory warns at 85 and its alarm is at 95.
    for (load, level) in [(46, "ok"), (74, "warn"), (91, "alarm"), (97, "alarm")] {
        let (own, as_built) = (meters.at(load), plain.at(load));
        for (place, (button, before)) in own.iter().zip(&as_built).enumerate() {
            let what = format!("b{place} at {load}");
            let (parts, was) = (&button["widget"]["parts"], &before["widget"]["parts"]);
            let level = match place {
                0..=2 => level,
                _ if load < 85 => "ok",
                _ if load < 95 => "warn",
                _ => "alarm",
            };
            assert_eq!(button["widget"]["level"], level, "{what}");
            let red = |background: &str, text: &str, border: &str| {
                [background, background, text, text, border].map(str::to_string)
            };
            let expected = match place {
                0 | 3 => {
                    assert_eq!(parts["signal"], "#2a2e40", "{what}");
                    assert_eq!(parts["signal_alarm"], "#5f150a", "{what}");
                    assert_eq!(parts["mark"], "#7dffa080", "{what}");
                    assert_eq!(parts["turn"], "4000ms", "{what}");
                    (level == "alarm").then(|| red("#5e1409", "#ffe0d0", "#ff8800"))
                }
                1 | 4 => {
                    assert_eq!(parts["fill"], "#101010", "{what}");
                    assert_eq!(parts["fill_warn"], "#3d3300", "{what}");
                    assert_eq!(parts["fill_alarm"], "#012345", "{what}");
                    match level {
                        "warn" => Some(red("#332b00", "#fff0a0", "#c0a000")),
                        "alarm" => Some(red("#300000", "#ffd0d0", "#ff0000")),
                        _ => None,
                    }
                }
                // What it does not say stays as it comes, one by one.
                _ => {
                    assert_eq!(parts["fill"], "#00d050", "{what}");
                    assert_eq!(parts["fill_warn"], was["fill_warn"], "{what}");
                    let (_, _, text, _, border) = {
                        let [a, b, c, d, e] = key(before);
                        (a, b, c, d, e)
                    };
                    (level == "alarm").then(|| red("#200020", &text, &border))
                }
            };
            assert_eq!(
                key(button),
                expected.unwrap_or_else(|| key(before)),
                "{what}"
            );
            // And nothing else of it is another.
            for part in ["numbers", "value", "look", "shape", "beats"] {
                assert_eq!(button["widget"][part], before["widget"][part], "{what}");
            }
        }
    }
}

/// C17: its own limits, as the brain takes them: the level changes at them, and the drawing
/// has them to paint its lines.
#[test]
fn the_limits_of_the_template_are_taken() {
    let mut buttons = one_of_each();
    buttons.push(meter(3, ", params: { measure: memory }"));
    let folder = Folder::with(
        "limits",
        &buttons,
        "settings: { cpu_warn: 30, cpu_alarm: 40 }\n",
    );
    let mut meters = Meters::on(&folder.read("t/"));
    for (load, level) in [
        (29, "ok"),
        (30, "warn"),
        (39, "warn"),
        (40, "alarm"),
        (79, "alarm"),
        (29, "ok"),
    ] {
        let buttons = meters.at(load);
        for (button, look) in buttons.iter().zip(LOOKS) {
            let widget = &button["widget"];
            assert_eq!(widget["level"], level, "{look} at {load}");
            assert_eq!(widget["numbers"]["warn"], 30, "{look}");
            assert_eq!(widget["numbers"]["alarm"], 40, "{look}");
        }
        // Those of the memory are the ones it comes with.
        let memory = &buttons[3]["widget"];
        assert_eq!(memory["level"], "ok", "{load}");
        assert_eq!(memory["numbers"]["warn"], 85);
        assert_eq!(memory["numbers"]["alarm"], 95);
    }
    assert_eq!(meters.said(), Vec::<Value>::new());
}

/// C17: how fast the radar turns, as the page takes it; out of its range, as it comes.
#[test]
fn the_speed_of_the_template_is_taken() {
    for (turn, ms) in [
        ("1s", "1000ms"),
        ("2.5s", "2500ms"),
        ("2500ms", "2500ms"),
        ("20s", "20000ms"),
        ("0.9s", "4000ms"),
        ("20001ms", "4000ms"),
        ("0s", "4000ms"),
    ] {
        let says = format!("looks: {{ radar: {{ turn: \"{turn}\" }} }}\n");
        let folder = Folder::with("speed", &[meter(0, ""), meter(1, "")], &says);
        let mut meters = Meters::on(&folder.read("t/"));
        for button in meters.at(46) {
            assert_eq!(button["widget"]["parts"]["turn"], ms, "{turn}");
        }
    }
}

/// The pictures a template may have for a look: that of the calm, that of the warning and that of the
/// alarm.
const PICTURES: [(&str, &str, &str); 3] = [
    ("glass", "glass.svg", GLASS),
    ("glass_warn", "amber.svg", GLASS_WARN),
    ("glass_alarm", "alarm.svg", GLASS_ALARM),
];

/// Every way of having some of `PICTURES` and not the others, with a name for it.
fn some_pictures() -> impl Iterator<Item = (String, [bool; 3])> {
    (0..8).map(|n| {
        let has = [n & 1 != 0, n & 2 != 0, n & 4 != 0];
        let named = PICTURES.iter().zip(has).filter(|(_, has)| *has);
        let names: Vec<&str> = named.map(|((part, ..), _)| *part).collect();
        (names.join("+"), has)
    })
}

/// The three meters with the pictures `has` of `PICTURES` in every look, and with one of their own if
/// `with_face`.
fn pictured(test: &str, has: [bool; 3], with_face: bool, settings: &str) -> Folder {
    let parts = PICTURES.iter().zip(has).filter(|(_, has)| *has);
    let parts: Vec<String> = parts
        .map(|((part, file, _), _)| format!("{part}: {file}"))
        .collect();
    let parts = parts.join(", ");
    let looks = LOOKS
        .map(|look| format!("{look}: {{ {parts} }}"))
        .join(", ");
    let image = if with_face {
        ", image: \"face.svg\""
    } else {
        ""
    };
    let buttons: Vec<String> = one_of_each()
        .into_iter()
        .map(|button| format!("{button}{image}"))
        .collect();
    let says = format!("{settings}looks: {{ {looks} }}\n");
    Folder::with(test, &buttons, &says)
}

/// C17 and C43: the picture of the key in each level, in every look. That of the template goes in the
/// place of that of the button, and both give way to the colours of a level that changes the
/// key, which they would hide: there, only the picture of that level, `glass_warn` or `glass_alarm`.
#[test]
fn the_picture_of_the_key_is_that_of_its_level() {
    for with_face in [false, true] {
        for (names, has) in some_pictures() {
            let folder = pictured("pictures", has, with_face, "");
            let mut meters = Meters::on(&folder.read("t/"));
            let [glass, warn, alarm] = has;
            let calm = match (glass, with_face) {
                (true, _) => Some(GLASS),
                (false, true) => Some(FACE),
                (false, false) => None,
            };
            let in_warning = warn.then_some(GLASS_WARN);
            let in_alarm = alarm.then_some(GLASS_ALARM);
            for (load, expected) in [
                (46, [calm, calm, calm]),
                // The warning of the radar does not change its key.
                (74, [calm, in_warning, in_warning]),
                (91, [in_alarm, in_alarm, in_alarm]),
                // And back, one by one.
                (74, [calm, in_warning, in_warning]),
                (46, [calm, calm, calm]),
            ] {
                let buttons = meters.at(load);
                let seen: Vec<Option<String>> =
                    buttons.iter().map(|one| meters.picture(one)).collect();
                let what = format!("`{names}`, with its own: {with_face}, at {load}");
                assert_eq!(seen, expected.map(|one| one.map(str::to_string)), "{what}");
                // C4 and C6: its colours are those of the level, with a picture or not.
                for (place, button) in buttons.iter().enumerate() {
                    let key = (of_key(button, "background-rest"), of_key(button, "border"));
                    let none = "none of its own";
                    let expected = match load {
                        91 => ("#491d20", "#e23645"),
                        74 if place > 0 => ("#49331d", "#e28c36"),
                        _ => (none, none),
                    };
                    assert_eq!((key.0.as_str(), key.1.as_str()), expected, "{what}");
                }
            }
            // The radar has none for its warning, and that is what is said of it.
            let unknown = json!({ "look": "radar", "part": "glass_warn" });
            let said: Vec<Value> = warn
                .then(|| note("unknownPart", unknown))
                .into_iter()
                .collect();
            assert_eq!(meters.said(), said, "`{names}`");
        }
    }
}

/// What is done with every picture of a template is done with these: one that moves has a still
/// one, for who reduces motion, and with Balanced a slowed one.
#[test]
fn a_glass_that_moves_has_its_copies() {
    let tape = include_bytes!("../bundled-templates/desktop/images/media.webp");
    for (look, part, load) in [
        ("radar", "glass", 46),
        ("gauge", "glass_warn", 74),
        ("bar", "glass_warn", 74),
        ("bar", "glass_alarm", 91),
    ] {
        let folder = Folder::with(
            "moving",
            &[meter(0, &format!(", look: {look}"))],
            &format!("looks: {{ {look}: {{ {part}: tape.webp }} }}\n"),
        );
        folder.write("t/widgets/performance-meter/tape.webp", tape);
        for (moving_pictures, copies) in [
            (MovingPictures::Quality, vec!["-still"]),
            (MovingPictures::Balanced, vec!["-balanced", "-still"]),
        ] {
            let what = format!("{look}.{part}, {moving_pictures:?}");
            let mut prefs = InMemoryConfigStore::default().load().unwrap();
            prefs.moving_pictures = moving_pictures;
            let mut meters =
                Meters::with_prefs(&folder.read("t/"), InMemoryConfigStore::new(prefs));
            let button = &meters.at(load)[0];
            let id = button["imageId"].as_str();
            let id = id.unwrap_or_else(|| panic!("{what}: it has its glass"));
            let images: Vec<String> = meters.panel.template_images().into_keys().collect();
            let all: Vec<String> = [""]
                .iter()
                .chain(&copies)
                .map(|copy| format!("{id}{copy}"))
                .collect();
            assert_eq!(images, all, "{what}");
        }
    }
}

// --- C18: whose it is ---

/// One template after the other on one panel, and one without any of it: each has its own.
#[test]
fn another_template_keeps_its_own() {
    let folder = Folder::new("another");
    let buttons = one_of_each();
    folder.template("red", &buttons, "settings: { cpu_warn: 20 }\nlooks: { radar: { signal: '#ff0001', glass: glass.svg }, gauge: { fill: '#ff0002' } }\n");
    folder.template(
        "blue",
        &buttons,
        "looks: { radar: { signal: '#0000ff' } }\n",
    );
    folder.template("plain", &buttons, "");
    folder.remove(&format!("plain/{FILE}"));
    let seen = |meters: &mut Meters| {
        let buttons = meters.at(46);
        (
            buttons[0]["widget"]["parts"]["signal"].clone(),
            buttons[1]["widget"]["parts"]["fill"].clone(),
            buttons[0]["widget"]["level"].clone(),
            meters.picture(&buttons[0]),
        )
    };
    let mut meters = Meters::on(&folder.read("plain/"));
    let plain = seen(&mut meters);
    let red = (
        json!("#ff0001"),
        json!("#ff0002"),
        json!("warn"),
        Some(GLASS.to_string()),
    );
    let blue = (json!("#0000ff"), plain.1.clone(), json!("ok"), None);
    for (name, expected) in [
        ("red/", &red),
        ("blue/", &blue),
        ("red/", &red),
        ("plain/", &plain),
    ] {
        let package = folder.read(name);
        meters.panel.switch_template(name, &package).unwrap();
        assert_eq!(seen(&mut meters), *expected, "{name}");
    }
}

/// Two panels at once, that of this computer and that of a device, each with a template of its
/// own, with the same widgets behind: neither takes anything of the other.
#[test]
fn two_panels_have_each_what_its_template_says() {
    let folder = Folder::new("two");
    let buttons = one_of_each();
    let says = |colour: &str, warn: u8| {
        format!("settings: {{ cpu_warn: {warn} }}\nlooks: {{ radar: {{ signal: '{colour}' }}, gauge: {{ fill: '{colour}' }}, bar: {{ fill: '{colour}' }} }}\n")
    };
    folder.template("a", &buttons, &says("#aa0000", 20));
    folder.template("b", &buttons, &says("#00bb00", 60));
    let (mut a, mut b) = (
        Meters::on(&folder.read("a/")),
        Meters::on(&folder.read("b/")),
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let widgets = Arc::new(WasmWidgets::builtin(&repo));
    a.panel.set_widgets(widgets.clone());
    b.panel.set_widgets(widgets);
    for load in [46, 47, 74] {
        let (of_a, of_b) = (a.at(load), b.at(load));
        for (place, part) in ["signal", "fill", "fill"].into_iter().enumerate() {
            let widget = |buttons: &[Value]| buttons[place]["widget"].clone();
            assert_eq!(widget(&of_a)["parts"][part], "#aa0000", "{load}");
            assert_eq!(widget(&of_b)["parts"][part], "#00bb00", "{load}");
            assert_eq!(widget(&of_a)["level"], "warn", "{load}");
            let of_b = widget(&of_b)["level"].clone();
            assert_eq!(of_b, if load < 60 { "ok" } else { "warn" }, "{load}");
        }
    }
}

/// It is of the template, and not of its language.
#[test]
fn another_language_keeps_what_the_template_changes() {
    let folder = Folder::with("language", &one_of_each(), COLOURS);
    let mut meters = Meters::on(&folder.read("t/"));
    let before = meters.at(91);
    let spanish = LanguageTag::parse("es").unwrap();
    meters
        .panel
        .set_languages(vec![spanish.clone()], Some(spanish));
    assert_eq!(meters.buttons(), before);
    assert_eq!(before[0]["widget"]["parts"]["signal"], "#2a2e40");
}

/// Picked again once its file is another, or saved from Plinth settings, it is as the file says
/// now; and without it, as the widget comes.
#[test]
fn a_template_that_is_read_again_reads_its_widgets_again() {
    type Put = fn(&mut TestPanel, &TemplatePackage);
    let ways: [(&str, Put); 2] = [
        ("picked", |panel, package| {
            panel.switch_template("t/", package).unwrap();
        }),
        ("saved", |panel, package| panel.put_edited(package).unwrap()),
    ];
    for (way, put) in ways {
        let says = |colour: &str| format!("looks: {{ radar: {{ signal: '{colour}' }} }}\n");
        let folder = Folder::with("again", &[meter(0, "")], &says("#aa0000"));
        let mut meters = Meters::on(&folder.read("t/"));
        let signal = |meters: &mut Meters| meters.at(46)[0]["widget"]["parts"]["signal"].clone();
        assert_eq!(signal(&mut meters), "#aa0000", "{way}");

        let changed = format!("version: 1\n{}", says("#00bb00"));
        folder.write(&format!("t/{FILE}"), changed.as_bytes());
        put(&mut meters.panel, &folder.read("t/"));
        assert_eq!(signal(&mut meters), "#00bb00", "{way}");

        folder.remove(&format!("t/{FILE}"));
        put(&mut meters.panel, &folder.read("t/"));
        let plain = Folder::with("again-plain", &[meter(0, "")], "");
        let mut plain = Meters::on(&plain.read("t/"));
        assert_eq!(signal(&mut meters), signal(&mut plain), "{way}");
    }
}

// --- C19: what is wrong ---

/// What is said of Performance Meter: `what`, with its `kind`.
fn note(kind: &str, what: Value) -> Value {
    let mut note = what;
    note["widget"] = "performance-meter".into();
    note["kind"] = kind.into();
    note
}

/// Each thing that is wrong, with what the review says of it. The template loads, that part is
/// as it comes, and what is well in the file is used all the same.
#[test]
fn what_is_wrong_is_said_and_what_is_well_is_used() {
    let at = |at: &str| json!({ "at": at });
    let in_look = |part: &str| json!({ "look": "radar", "part": part });
    let big = |bytes: usize| vec![b'x'; bytes];
    // In `settings`, in `radar`, and in `looks`.
    let cases = [
        (
            "",
            "sinal: '#ffffff'",
            "",
            note("unknownPart", in_look("sinal")),
        ),
        // C43: its warning does not change the key.
        (
            "",
            "glass_warn: amber.svg",
            "",
            note("unknownPart", in_look("glass_warn")),
        ),
        (
            "",
            "",
            "gauge: { glass_warn: '#ffffff' }",
            note("wrongKind", at("gauge.glass_warn")),
        ),
        (
            "",
            "",
            "bar: { glass_warn: gone.svg }",
            note("imageNotRead", at("bar.glass_warn")),
        ),
        (
            "",
            "",
            "sonar: { signal: '#ffffff' }",
            note("unknownLook", json!({ "look": "sonar" })),
        ),
        (
            "cpu_wran: 75",
            "",
            "",
            note("unknownSetting", json!({ "setting": "cpu_wran" })),
        ),
        ("cpu_warn: high", "", "", note("wrongKind", at("cpu_warn"))),
        ("cpu_warn: 7.5", "", "", note("wrongKind", at("cpu_warn"))),
        ("cpu_warn: 101", "", "", note("outOfRange", at("cpu_warn"))),
        ("cpu_warn: 85", "", "", note("crossed", at("cpu_warn"))),
        ("", "signal: red", "", note("wrongKind", at("radar.signal"))),
        (
            "",
            "signal: glass.svg",
            "",
            note("wrongKind", at("radar.signal")),
        ),
        ("", "turn: 4", "", note("wrongKind", at("radar.turn"))),
        ("", "turn: 90s", "", note("outOfRange", at("radar.turn"))),
        (
            "",
            "glass: '#ffffff'",
            "",
            note("wrongKind", at("radar.glass")),
        ),
        (
            "",
            "glass: gone.svg",
            "",
            note("imageNotRead", at("radar.glass")),
        ),
        (
            "",
            "glass: ../../face.svg",
            "",
            note("imageNotRead", at("radar.glass")),
        ),
        (
            "",
            "glass: con.svg",
            "",
            note("imageNotRead", at("radar.glass")),
        ),
        (
            "",
            "glass: big.png",
            "",
            note("imageNotRead", at("radar.glass")),
        ),
        (
            "",
            "glass: words.png",
            "",
            note("imageNotRead", at("radar.glass")),
        ),
    ];
    let button = [meter(0, "")];
    let well = "settings: { memory_warn: 50 }\nlooks: { radar: { mark: '#ffffff' } }\n";
    let well = Folder::with("well", &button, well);
    let mut well = Meters::on(&well.read("t/"));
    assert_eq!(well.said(), Vec::<Value>::new());
    for (setting, in_radar, in_looks, said) in cases {
        let says = format!(
            "settings:\n  memory_warn: 50\n  {setting}\nlooks:\n  radar:\n    mark: '#ffffff'\n    {in_radar}\n  {in_looks}\n"
        );
        let folder = Folder::with("wrong", &button, &says);
        folder.write("t/widgets/performance-meter/big.png", &big(1024 * 1024 + 1));
        folder.write("t/widgets/performance-meter/words.png", b"not a picture");
        let mut meters = Meters::on(&folder.read("t/"));
        assert_eq!(meters.said(), std::slice::from_ref(&said), "{says}");
        let mut seen = meters.at(46);
        if said["kind"] == "crossed" {
            // It is moved under the alarm, and no more.
            assert_eq!(seen[0]["widget"]["numbers"]["warn"].take(), 79);
            seen[0]["widget"]["numbers"]["warn"] = 70.into();
        }
        assert_eq!(seen, well.at(46), "{says}");
    }
}

/// A file that is not read at all: everything is as the widget comes, and it is said once.
#[test]
fn a_widget_file_that_is_not_read_is_said() {
    let button = [meter(0, "")];
    let mut plain = {
        let folder = Folder::with("as-it-comes", &button, "");
        Meters::on(&folder.read("t/"))
    };
    let long = format!(
        "looks: {{ radar: {{ signal: '#ffffff' }} }}\n#{}",
        "x".repeat(64 * 1024)
    );
    for (says, kind) in [
        (
            "looks: { radar: { signal: '#ffffff' }".to_string(),
            "notYaml",
        ),
        (
            "looks: { radar: { signal: '#ffffff' } }\nversion: 1\n".into(),
            "notYaml",
        ),
        (long, "tooLarge"),
    ] {
        let folder = Folder::with("unread", &button, &says);
        let mut meters = Meters::on(&folder.read("t/"));
        assert_eq!(meters.said(), [note(kind, json!({}))], "{kind}");
        assert_eq!(meters.at(46), plain.at(46), "{kind}");
    }
    // One that is not text is no YAML, and one that is no file, or a link, is not read.
    let folder = Folder::with("bytes", &button, "");
    folder.write(&format!("t/{FILE}"), b"version: 1\n\xff\xfe");
    let said = |folder: &Folder| Meters::on(&folder.read("t/")).said();
    assert_eq!(said(&folder), [note("notYaml", json!({}))]);
    folder.remove(&format!("t/{FILE}"));
    std::fs::create_dir(folder.root.join("t").join(FILE)).unwrap();
    assert_eq!(said(&folder), [note("notRead", json!({}))]);
    #[cfg(unix)]
    for linked in ["widgets", "widgets/performance-meter", FILE] {
        let signal = "looks: { radar: { signal: '#ffffff' } }\n";
        let folder = Folder::with("linked", &button, signal);
        let (link, outside) = (
            folder.root.join("t").join(linked),
            folder.root.join("outside"),
        );
        std::fs::rename(&link, &outside).unwrap();
        std::os::unix::fs::symlink(outside, link).unwrap();
        let mut meters = Meters::on(&folder.read("t/"));
        assert_eq!(meters.said(), [note("notRead", json!({}))], "{linked}");
        assert_eq!(meters.at(46), plain.at(46), "{linked}");
    }
    // Without one there is nothing to say: no template has to have it.
    let folder = Folder::with("no-file", &button, "");
    folder.remove(&format!("t/{FILE}"));
    assert_eq!(Meters::on(&folder.read("t/")).said(), Vec::<Value>::new());
}

/// C19: with several wrong, all of them, of the file and of its pictures.
#[test]
fn everything_wrong_is_said_at_once() {
    let folder = Folder::with(
        "all",
        &[meter(0, ""), meter(1, ", look: dial")],
        "settings: { cpu_warn: 90, cpu_alarm: 50, cpu_wran: 3, memory_warn: soon }\nlooks: { radar: { sinal: '#ffffff', turn: 90s, glass: gone.png, glass_alarm: alarm.svg, mark: 3 }, sonar: {} }\n",
    );
    let mut meters = Meters::on(&folder.read("t/"));
    let mut expected = vec![
        note("crossed", json!({ "at": "cpu_warn" })),
        note("unknownSetting", json!({ "setting": "cpu_wran" })),
        note("wrongKind", json!({ "at": "memory_warn" })),
        note("unknownPart", json!({ "look": "radar", "part": "sinal" })),
        note("outOfRange", json!({ "at": "radar.turn" })),
        note("imageNotRead", json!({ "at": "radar.glass" })),
        note("wrongKind", json!({ "at": "radar.mark" })),
        note("unknownLook", json!({ "look": "sonar" })),
        // The one a button asks for.
        note("unknownLook", json!({ "look": "dial" })),
    ];
    expected.sort_by_key(Value::to_string);
    let said = meters.said();
    // Whether its colours are told from a glass is another thing to say.
    let said: Vec<&Value> = said
        .iter()
        .filter(|one| one["kind"] != "overImage")
        .collect();
    assert_eq!(said, expected.iter().collect::<Vec<_>>());
    let alarmed = meters.at(60);
    assert_eq!(alarmed[0]["widget"]["numbers"]["warn"], 49);
    assert_eq!(meters.picture(&alarmed[0]), Some(GLASS_ALARM.to_string()));
}

/// A picture there is no room for, and a widget past the sixteenth: they are left out, and it
/// is said of which one.
#[test]
fn what_there_is_no_room_for_is_said() {
    let mut buttons = vec![meter(0, "")];
    buttons.extend((1..=64).map(|i| {
        format!(
            "id: p{i}, position: {{ row: {}, col: {} }}, keys: \"m\", image: \"p{i}.svg\"",
            1 + (i - 1) / 16,
            (i - 1) % 16
        )
    }));
    let folder = Folder::with(
        "no-room",
        &buttons,
        "looks: { radar: { glass: glass.svg }, gauge: { glass_warn: amber.svg } }\n",
    );
    for i in 1..=64 {
        folder.write(&format!("t/p{i}.svg"), &svg(&format!("#0000{i:02}")));
    }
    let package = folder.read("t/");
    let loaded = plinth_infra::template_fs::FsTemplateSource::new(
        plinth_application::GameKeybindProvider::catalog(&StaticKeybindProvider::demo()),
    )
    .unwrap()
    .load_package(&package)
    .map_err(|e| e.to_string());
    assert!(loaded.is_ok(), "{loaded:?}");
    let large = plinth_domain::PanelSize {
        width: 5120,
        height: 1440,
    };
    let panel = Panel::new(
        &package,
        StaticKeybindProvider::demo(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::default(),
        large,
    );
    let mut panel = panel.unwrap_or_else(|_| panic!("it fits a large display"));
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    panel.set_widgets(Arc::new(WasmWidgets::builtin(&repo)));
    let checks = serde_json::to_value(template_checks_of(&panel)).unwrap();
    let mut said = checks["widgets"].as_array().unwrap().clone();
    said.sort_by_key(Value::to_string);
    let wanted =
        ["gauge.glass_warn", "radar.glass"].map(|at| note("imageNotRead", json!({ "at": at })));
    assert_eq!(said, wanted);

    let names: Vec<String> = (0..17).map(|i| format!("widget-{i:02}")).collect();
    let buttons: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            format!(
                "id: w{i}, position: {{ row: {}, col: {} }}, widget: {{ name: {name} }}",
                i / 9,
                i % 9
            )
        })
        .collect();
    let folder = Folder::with("seventeen", &buttons, "");
    for name in &names {
        folder.write(&format!("t/widgets/{name}/widget.yaml"), b"version: 1\n");
    }
    let said = Meters::on(&folder.read("t/")).said();
    let left_out: Vec<&Value> = said.iter().filter(|one| one["kind"] != "missing").collect();
    let last = json!({ "widget": "widget-16", "kind": "tooMany" });
    assert_eq!(left_out, [&last]);
}

/// What the file has that is none of what it can have, and a version of another Plinth.
#[test]
fn what_has_no_place_in_the_file_is_said() {
    let button = [meter(0, "")];
    let folder = Folder::with("no-place", &button, "colours: { signal: '#ffffff' }\n");
    let said = || Meters::on(&folder.read("t/")).said();
    assert_eq!(said(), [note("unknownKey", json!({ "at": "colours" }))]);
    folder.write(&format!("t/{FILE}"), b"version: 2\n");
    assert_eq!(said(), [note("unknownVersion", json!({}))]);
}

// --- C20: what is not told from its key ---

/// What is said of the contrast of its colours, as `look part level`, and the ratio.
fn contrast(meters: &Meters) -> BTreeMap<String, f64> {
    let said = meters.said().into_iter();
    let said = said.filter(|one| one["kind"] == "contrast").map(|one| {
        let text = |field: &str| one[field].as_str().unwrap().to_string();
        assert_eq!(one["widget"], "performance-meter");
        let needed = if text("part").starts_with("text") {
            4.5
        } else {
            3.0
        };
        assert_eq!(one["required"], needed, "{one}");
        let name = [text("look"), text("part"), text("level")].join(" ");
        (name, one["ratio"].as_f64().unwrap())
    });
    let all: Vec<(String, f64)> = said.collect();
    let by_name: BTreeMap<String, f64> = all.iter().cloned().collect();
    assert_eq!(by_name.len(), all.len(), "each is said once: {all:?}");
    by_name
}

/// The drawing, the part and the level of each colour it writes that is not told from the key
/// it is on then: of its own key, if it writes that too. What Plinth chooses always is.
#[test]
fn colours_that_are_not_told_from_the_key_are_said() {
    let of = |buttons: &[String], says: &str| {
        let folder = Folder::with("contrast", buttons, says);
        contrast(&Meters::on(&folder.read("t/")))
    };
    let names = |said: BTreeMap<String, f64>| said.into_keys().collect::<Vec<_>>();
    let all = one_of_each();
    assert_eq!(names(of(&all, "")), Vec::<String>::new());

    // The colour of the key of the theme, at rest.
    let said = of(&all, "looks: { gauge: { fill: '#262a3b' } }\n");
    assert_eq!(said, BTreeMap::from([("gauge fill ok".to_string(), 1.0)]));
    // In its level, on the key that level leaves.
    let amber = "looks: { bar: { fill_warn: '#403000', key_warn: '#403000' } }\n";
    assert_eq!(
        of(&all, amber),
        BTreeMap::from([("bar fill_warn warn".to_string(), 1.0)])
    );
    let red = "looks: { radar: { signal_alarm: '#5f150a', key_alarm: '#5e1409' } }\n";
    assert_eq!(names(of(&all, red)), ["radar signal_alarm alarm"]);
    // With another key under it, the one Plinth chooses is another.
    assert_eq!(
        names(of(&all, "looks: { radar: { key_alarm: '#000000' } }\n")),
        Vec::<String>::new()
    );
    // What the key says is read, and needs more.
    let text = "looks: { gauge: { key_alarm: '#300000', text_alarm: '#300000' } }\n";
    assert_eq!(
        of(&all, text),
        BTreeMap::from([("gauge text_alarm alarm".to_string(), 1.0)])
    );
    // Well told, nothing.
    let well = "looks: { gauge: { fill: '#ffffff', fill_alarm: '#ffffff', key_alarm: '#300000', text_alarm: '#ffffff' } }\n";
    assert_eq!(names(of(&all, well)), Vec::<String>::new());

    // Said once, whatever the buttons that have it, by the worst of them.
    let toned: Vec<String> = ["", ", tone: success", ", tone: danger"]
        .iter()
        .enumerate()
        .map(|(col, tone)| format!("{}{tone}", meter(col, ", look: gauge")))
        .collect();
    let said = of(&toned, "looks: { gauge: { fill: '#262a3b' } }\n");
    assert_eq!(said, BTreeMap::from([("gauge fill ok".to_string(), 1.0)]));
}

/// The dot of the warning is only there in the warning: nobody sees it on the key of the calm,
/// nor on that of the alarm.
#[test]
fn the_dot_of_the_warning_is_said_only_of_the_warning() {
    let of = |says: &str| {
        let folder = Folder::with("dot", &[meter(0, "")], says);
        contrast(&Meters::on(&folder.read("t/")))
    };
    // That of the key, which the warning of the radar leaves as it is.
    let said = of("looks: { radar: { mark: '#262a3b' } }\n");
    assert_eq!(said, BTreeMap::from([("radar mark warn".to_string(), 1.0)]));
    let as_the_alarm = "looks: { radar: { mark: '#ffffff', key_alarm: '#ffffff', text_alarm: '#000000', signal_alarm: '#000000' } }\n";
    assert_eq!(of(as_the_alarm), BTreeMap::new());
}

/// A key whose tap turns something has other colours while it is on: one the template writes
/// that is not told from those is said, though it is from the key while it is off.
#[test]
fn a_colour_not_told_from_the_key_that_is_on_is_said() {
    // That of the key that is on, in the theme: 5.6:1 from the one that is off.
    let says = "looks: { gauge: { fill: '#e0b05c' }, radar: { signal: '#e0b05c' } }\n";
    let of = |look: &str, tap: &str| {
        let button = format!("{}{tap}", meter(0, &format!(", look: {look}")));
        let folder = Folder::with("on", &[button], says);
        contrast(&Meters::on(&folder.read("t/")))
    };
    for look in ["gauge", "radar"] {
        assert_eq!(of(look, ", keys: \"m\""), BTreeMap::new(), "{look}");
    }
    for action in ["app.toggle_lock", "app.toggle_mouse_guard"] {
        let tap = format!(", action: \"{action}\"");
        let said = |names: &[&str]| -> BTreeMap<String, f64> {
            names.iter().map(|name| (name.to_string(), 1.0)).collect()
        };
        assert_eq!(of("gauge", &tap), said(&["gauge fill ok"]), "{action}");
        // Its key is as it was in the warning too.
        let radar = said(&["radar signal ok", "radar signal warn"]);
        assert_eq!(of("radar", &tap), radar, "{action}");
    }
}

/// It is used all the same: a template has the colours it says.
#[test]
fn a_colour_that_is_said_is_still_the_one_painted() {
    let folder = Folder::with(
        "painted",
        &[meter(0, ", look: gauge")],
        "looks: { gauge: { fill: '#262a3b' } }\n",
    );
    let mut meters = Meters::on(&folder.read("t/"));
    assert_eq!(meters.said().len(), 1);
    assert_eq!(meters.at(46)[0]["widget"]["parts"]["fill"], "#262a3b");
}

/// C20: over a picture there is nothing to measure, and that is what is said, once for a look.
#[test]
fn colours_over_a_picture_are_said_not_to_be_measured() {
    let over = |look: &str| note("overImage", json!({ "look": look }));
    let of = |buttons: &[String], says: &str| {
        let folder = Folder::with("over", buttons, says);
        Meters::on(&folder.read("t/")).said()
    };
    let radars = [meter(0, ""), meter(1, "")];
    // The same colour as the key: it would be told, without the glass.
    let glass = "looks: { radar: { signal: '#262a3b', glass: glass.svg } }\n";
    assert_eq!(of(&radars, glass), [over("radar")]);
    let faced = [format!("{}, image: \"face.svg\"", meter(0, ""))];
    let signal = "looks: { radar: { signal: '#262a3b' } }\n";
    assert_eq!(of(&faced, signal), [over("radar")]);
    // Only in the alarm: the others are measured.
    let alarm =
        "looks: { gauge: { fill: '#262a3b', fill_alarm: '#ffffff', glass_alarm: alarm.svg } }\n";
    let said = of(&[meter(0, ", look: gauge")], alarm);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.contains(&over("gauge")), "{said:?}");
    // C43: and only in the warning. Of the same colour as its key in each level, the other two are said,
    // and that of the warning, which is over its picture, is not.
    for look in ["gauge", "bar"] {
        let buttons = [meter(0, &format!(", look: {look}"))];
        let dim = |glass: &str| {
            format!("looks: {{ {look}: {{ fill: '#262a3b', fill_warn: '#403000', key_warn: '#403000', text_warn: '#403000', fill_alarm: '#300000', key_alarm: '#300000'{glass} }} }}\n")
        };
        let short = |said: &[Value]| -> Vec<(String, String)> {
            let short = said.iter().filter(|one| one["kind"] == "contrast");
            let text = |one: &Value, field: &str| one[field].as_str().unwrap().to_string();
            short
                .map(|one| (text(one, "part"), text(one, "level")))
                .collect()
        };
        let pairs = |all: &[(&str, &str)]| -> Vec<(String, String)> {
            let all = all.iter();
            all.map(|(part, level)| (part.to_string(), level.to_string()))
                .collect()
        };
        let said = of(&buttons, &dim(""));
        assert!(!said.contains(&over(look)), "{look}: {said:?}");
        let mut all = short(&said);
        all.sort();
        let calm_and_alarm = [("fill", "ok"), ("fill_alarm", "alarm")];
        let in_warning = [("fill_warn", "warn"), ("text_warn", "warn")];
        assert_eq!(all, pairs(&[calm_and_alarm, in_warning].concat()), "{look}");

        let said = of(&buttons, &dim(", glass_warn: amber.svg"));
        assert!(said.contains(&over(look)), "{look}: {said:?}");
        let mut all = short(&said);
        all.sort();
        assert_eq!(all, pairs(&calm_and_alarm), "{look}");
        assert_eq!(said.len(), 3, "{look}: {said:?}");
        // Without a colour of the warning there is nothing of it to measure.
        let calm = format!("looks: {{ {look}: {{ fill: '#ffffff', glass_warn: amber.svg }} }}\n");
        assert_eq!(of(&buttons, &calm), Vec::<Value>::new(), "{look}");
    }
    // Where the key changes there is no glass but that of the level: it is measured.
    let calm = "looks: { gauge: { fill: '#ffffff', fill_alarm: '#300000', key_alarm: '#300000', glass: glass.svg } }\n";
    let said = of(&[meter(0, ", look: gauge")], calm);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.contains(&over("gauge")), "{said:?}");
    assert!(
        said.iter()
            .any(|one| one["part"] == "fill_alarm" && one["level"] == "alarm"),
        "{said:?}"
    );
    // A template that writes no colour has nothing to hear of them, with a picture or not.
    assert_eq!(of(&faced, ""), Vec::<Value>::new());
}

// --- C22: a widget nobody has ---

/// The button stays where it is, with its name, its picture and a dash, and its tap does what it
/// says, with one and without: as the template is opened, and after another. It is said of
/// each.
#[test]
fn a_widget_nobody_has_stays_with_its_tap() {
    const WIDGET: &str = "widget: { name: not-here, look: dial, params: { speed: 3 } }";
    let gone = |id: &str, col: u8, with: &str| {
        format!("id: {id}, position: {{ row: 0, col: {col} }}, label: \"{id}\", {with}{WIDGET}")
    };
    let folder = Folder::with(
        "gone",
        &[
            gone("tap", 0, "keys: \"m\", "),
            gone("none", 1, ""),
            gone("face", 2, "image: \"face.svg\", keys: \"m\", "),
            meter(3, ""),
        ],
        "",
    );
    folder.write(
        "t/widgets/not-here/widget.yaml",
        b"version: 1\nlooks: { dial: { hand: '#ffffff', glass: glass.svg } }\n",
    );
    folder.write("t/widgets/not-here/glass.svg", &svg(GLASS));

    // The one Plinth opens with.
    let folders = TemplateFolders {
        builtin: TemplateDir::new(folder.root.join("nothing")),
        user: TemplateDir::new(folder.root.clone()),
    };
    let opened = pick_startup_template(&folders, Some("t/"), |package| {
        check_template(package, PANEL_SIZE)
    });
    assert!(opened.refused.is_none(), "{:?}", opened.refused);
    let mut started = Meters::on(&opened.package);
    let mut switched = Meters::on(&TemplatePackage::single_file(
        std::fs::read_to_string(folder.root.join("t/template.yaml"))
            .unwrap()
            .replace("image: \"face.svg\", ", ""),
    ));
    switched
        .panel
        .switch_template("t/", &folder.read("t/"))
        .unwrap();
    for meters in [&mut started, &mut switched] {
        let buttons = meters.at(46);
        for (col, id) in ["tap", "none", "face"].into_iter().enumerate() {
            let button = &buttons[col];
            assert_eq!(button["id"], id);
            assert_eq!(button["col"], col);
            assert_eq!(button["label"], id);
            assert_eq!(button["widget"]["value"], Value::Null, "{id}");
            assert_eq!(button["widget"]["level"], "ok", "{id}");
            assert_eq!(button["widget"]["parts"], json!({}), "{id}");
            let picture = (id == "face").then(|| FACE.to_string());
            assert_eq!(meters.picture(button), picture, "{id}");
        }
        assert_eq!(buttons[3]["widget"]["value"]["text"], "46");

        let m = vec![KeyEvent::down(ScanCode(50)), KeyEvent::up(ScanCode(50))];
        let seen = meters.panel.render().view.key;
        for (id, sent) in [
            ("none", vec![]),
            ("tap", m.clone()),
            ("face", [m.clone(), m.clone()].concat()),
        ] {
            let _ = meters.panel.press(id, &seen, false, Gesture::Tap);
            assert_eq!(meters.panel.input().recorded(), sent, "{id}");
        }
        let missing = |id: &str| json!({ "widget": "not-here", "kind": "missing", "button": id });
        assert_eq!(
            meters.said(),
            [missing("face"), missing("none"), missing("tap")]
        );
    }
}

// --- What the page is given to paint ---

/// What is in `ui/src/testing/fixtures/template-widgets.json`, which `ui/e2e/widgets-template.e2e.ts`
/// paints: the key of each look in each level, with the colours of a template and with its
/// pictures too; and, for each way of having some of its pictures, which one is behind each key. Like those of `tests/generated.rs`, it is written only with
/// `PLINTH_UPDATE_FIXTURES=1`.
#[test]
fn the_page_paints_what_a_template_changes() {
    let pictures: String = LOOKS
        .iter()
        .map(|look| format!("  {look}: {{ glass: glass.svg, glass_alarm: alarm.svg }}\n"))
        .collect();
    let colours = r##"settings: { cpu_warn: 30, cpu_alarm: 40 }
looks:
  radar: { signal: "#2060ff", signal_alarm: "#ffc000", mark: "#ff00ff", turn: "2.5s", key_alarm: "#5e1409", text_alarm: "#ffe0d0", border_alarm: "#ff8800" }
  gauge: { fill: "#00c0ff", fill_warn: "#ffffff", fill_alarm: "#80ff00", key_warn: "#605000", text_warn: "#ffff00", border_warn: "#c0a000", key_alarm: "#300000", text_alarm: "#ffd0d0", border_alarm: "#ff0000" }
  bar: { fill: "#c000ff", fill_warn: "#00ffc0", fill_alarm: "#ffff00", key_warn: "#004040", text_warn: "#ffffff", border_warn: "#00c0c0", key_alarm: "#200020", text_alarm: "#ffc0ff", border_alarm: "#ff00c0" }
"##;
    let of = |test: &str, says: &str| {
        let folder = Folder::with(test, &one_of_each(), says);
        let mut meters = Meters::on(&folder.read("t/"));
        let levels = [("ok", 29), ("warn", 35), ("alarm", 91)];
        let levels = levels.map(|(level, load)| (level.to_string(), Value::from(meters.at(load))));
        json!({
            "levels": serde_json::Map::from_iter(levels),
            "images": meters.panel.template_images(),
        })
    };
    let limits = "settings: { cpu_warn: 30, cpu_alarm: 40 }\n";
    let mut behind = serde_json::Map::new();
    for with_face in [false, true] {
        for (names, has) in some_pictures() {
            let folder = pictured("behind", has, with_face, limits);
            let mut meters = Meters::on(&folder.read("t/"));
            let levels = [("ok", 29), ("warn", 35), ("alarm", 91)].map(|(level, load)| {
                let buttons = meters.at(load);
                let all = LOOKS.iter().zip(&buttons);
                let all =
                    all.map(|(look, button)| (look.to_string(), json!(meters.picture(button))));
                (level.to_string(), Value::Object(all.collect()))
            });
            let name = if with_face { "face" } else { "none" };
            let levels = Value::Object(levels.into_iter().collect());
            behind.insert(format!("{name}: {names}"), levels);
        }
    }
    let now = json!({
        "behind": behind,
        "colours": of("paint-colours", colours),
        "pictures": of("paint-pictures", &format!("{limits}looks:\n{pictures}")),
    });
    let now = format!("{}\n", serde_json::to_string_pretty(&now).unwrap());
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ui/src/testing/fixtures/template-widgets.json");
    if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
        std::fs::write(&file, &now).unwrap();
    }
    let there = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(
        there.replace("\r\n", "\n") == now,
        "the page paints another thing: run PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test template_widgets"
    );
}

/// A file of somebody else may have thousands of things wrong: the first fifty are told, and how
/// many are left. Those of the colours are all there, since a widget has only a few.
#[test]
fn of_a_long_list_of_what_is_wrong_the_first_are_told() {
    let checked = |test: &str, wrong: usize| {
        let wrong: String = (0..wrong).map(|n| format!("  no_{n}: 1\n")).collect();
        let dim = "looks: { radar: { signal: \"#232633\" } }\n";
        let says = format!("{dim}settings:\n  cpu_warn: 60\n{wrong}");
        let folder = Folder::with(test, &[meter(0, ", look: radar")], &says);
        let meters = Meters::on(&folder.read("t/"));
        let checks = serde_json::to_value(template_checks_of(&meters.panel)).unwrap();
        let (told, colours): (Vec<_>, Vec<_>) = checks["widgets"]
            .as_array()
            .unwrap()
            .iter()
            .partition(|one| one["kind"] == "unknownSetting");
        assert!(!colours.is_empty(), "{test}: {checks}");
        let first = told.first().map(|one| one["setting"].clone());
        (told.len(), first, checks.get("moreWidgets").cloned())
    };
    let first = Some(json!("no_0"));
    assert_eq!(checked("long-50", 50), (50, first.clone(), None));
    assert_eq!(checked("long-51", 51), (50, first.clone(), Some(json!(1))));
    assert_eq!(checked("long-87", 87), (50, first, Some(json!(37))));
}
