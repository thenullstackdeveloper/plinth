//! Night Shift and Contraband with their two meters, and the page of meters of `features.yaml`: the
//! templates Plinth brings, as they are installed, with the card, the drawings and the brain of its
//! widget. Only what is read of the system is made up.
//!
//! `tests/fixtures/night-shift-text/` is Night Shift as it was, with its two readings as texts.
//! It has only what was another: the rest of its pictures are those of the template there is.
//! `ui/scripts/measure-radars.mjs` measures both, so it is no template of Plinth and is not
//! installed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use plinth_application::testing::{FakeClock, FakeInputSender, FakeReadings, InMemoryConfigStore};
use plinth_application::{KeyEvent, SystemReadings};
use plinth_domain::{Gesture, LocalTime, MemoryUse, ScanCode};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::plugins::WasmWidgets;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_tauri_lib::commands::template_checks_of;
use plinth_tauri_lib::panel::{NavIntentDto, Panel, PANEL_SIZE};
use serde_json::{json, Value};

const EVERY: Duration = Duration::from_millis(2000);

/// The templates with the two meters in their home.
const NIGHT_SHIFT: &str = "desktop/";
const CONTRABAND: &str = "contraband/";

/// What the page is given of the two keys of each, for its e2e, `ui/e2e/desktop.e2e.ts` or
/// `ui/e2e/contraband.e2e.ts`, and the stories.
const LEVELS: &str = "../../ui/src/testing/fixtures/bundled/desktop-levels.json";
const CONTRABAND_LEVELS: &str = "../../ui/src/testing/fixtures/bundled/contraband-levels.json";

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn text(path: &str) -> String {
    std::fs::read_to_string(here(path)).unwrap_or_else(|why| panic!("{path}: {why}"))
}

/// Every file under `folder`, by its path from there, with what is in it.
fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn add(root: &Path, folder: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
        let entries = std::fs::read_dir(folder);
        for entry in entries.unwrap_or_else(|why| panic!("{}: {why}", folder.display())) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add(root, &path, found);
                continue;
            }
            let name = path.strip_prefix(root).unwrap().to_string_lossy();
            found.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
        }
    }
    let mut found = BTreeMap::new();
    add(folder, folder, &mut found);
    found
}

/// A template Plinth brings.
fn brought(name: &str) -> TemplatePackage {
    let dir = TemplateDir::new(here("bundled-templates"));
    dir.read(name).unwrap_or_else(|why| panic!("{name}: {why}"))
}

/// Night Shift with the texts it had, in a folder of the test, which goes away with it.
struct WithTexts {
    root: PathBuf,
    package: TemplatePackage,
}

impl WithTexts {
    fn new(test: &str) -> Self {
        let name = format!("plinth-night-shift-{}-{test}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        let mut all = files(&here("bundled-templates/desktop"));
        all.retain(|path, _| path.starts_with("images/"));
        all.extend(files(&here("tests/fixtures/night-shift-text")));
        for (path, bytes) in all {
            let file = root.join("night").join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        let package = TemplateDir::new(root.clone()).read("night/").unwrap();
        Self { root, package }
    }
}

impl Drop for WithTexts {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

/// A panel with a template and the widgets of Plinth, and what it reads, which the test changes.
struct Desk {
    panel: TestPanel,
    readings: Arc<FakeReadings>,
    start: Instant,
    rounds: u32,
}

impl Desk {
    fn on(package: &TemplatePackage) -> Self {
        let mut panel = Panel::new(
            package,
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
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
        panel.set_widgets(Arc::new(WasmWidgets::builtin(&here("../.."))));
        Self {
            panel,
            readings,
            start: Instant::now(),
            rounds: 0,
        }
    }

    /// One more round of readings, with the processor at `cpu` and the memory at `memory`.
    fn read(&mut self, cpu: u8, memory: u8) {
        const GIB: u64 = 1024 * 1024 * 1024;
        self.readings.set_cpu_load(Ok(Some(cpu)));
        self.readings.set_memory(Some(MemoryUse {
            total_bytes: 100 * GIB,
            available_bytes: (100 - u64::from(memory)) * GIB,
        }));
        self.panel.read_due(self.start + EVERY * self.rounds);
        self.rounds += 1;
    }

    fn view(&self) -> Value {
        serde_json::to_value(self.panel.render()).unwrap()
    }

    /// The button `id` of the page on screen, as the page is sent it.
    fn button(&self, id: &str) -> Value {
        let view = self.view();
        let all = view["view"]["page"]["components"].as_array().unwrap();
        let found = all.iter().find(|one| one["id"] == id);
        found.unwrap_or_else(|| panic!("no `{id}`")).clone()
    }

    /// The bytes, as they are sent, of the picture of `button`.
    fn picture(&self, button: &Value) -> Option<String> {
        let id = button.get("imageId")?.as_str().unwrap();
        let mut images = self.panel.template_images();
        Some(images.remove(id).unwrap_or_else(|| panic!("no `{id}`")))
    }

    /// What a tap on `id` sends.
    fn sends(&mut self, id: &str) -> Vec<KeyEvent> {
        let before = self.panel.input().recorded().len();
        let seen = self.panel.render().view.key;
        // One with nothing to do may be refused: what counts is what is sent.
        let _ = self.panel.press(id, &seen, false, Gesture::Tap);
        self.panel.input().recorded().split_off(before)
    }
}

/// The picture at `path` of this crate, as the page is sent it.
fn glass(path: &str) -> String {
    let bytes = std::fs::read(here(path)).unwrap_or_else(|why| panic!("{path}: {why}"));
    format!(
        "data:image/webp;base64,{}",
        plinth_tauri_lib::data_uri::base64(&bytes)
    )
}

/// The colour `part` of the key of `button`, which it says itself.
fn colour(button: &Value, part: &str) -> String {
    let own = &button["style"][format!("--plinth-color-button-{part}")];
    own.as_str().unwrap_or("none of its own").to_string()
}

// --- C38: the two radars ---

/// The levels of the sheet they were agreed on: the processor warns at 70 and its alarm is at
/// 80; the memory, at 85 and 95.
const AGREED: [(&str, [u8; 2], [&str; 2]); 7] = [
    ("calm", [46, 82], ["ok", "ok"]),
    ("under both warnings", [69, 84], ["ok", "ok"]),
    ("at both warnings", [70, 85], ["warn", "warn"]),
    ("warning", [74, 88], ["warn", "warn"]),
    ("under both alarms", [79, 94], ["warn", "warn"]),
    ("at both alarms", [80, 95], ["alarm", "alarm"]),
    ("alarm", [91, 96], ["alarm", "alarm"]),
];

/// What a key is in one of its levels: some of its colours, each by its part, and the picture under
/// its drawing, by its path in this crate.
struct Key {
    colours: &'static [(&'static str, &'static str)],
    picture: &'static str,
}

/// The two keys of `template` in every level of [`AGREED`]: what they say, the drawing `look` with
/// the colours `parts`, and the key with the colours and the picture `key` has for that level.
fn are_in_their_levels(
    template: &str,
    look: &str,
    parts: &[(&str, &str)],
    key: impl Fn(&str) -> Key,
) {
    let mut desk = Desk::on(&brought(template));
    for (name, loads, levels) in AGREED {
        desk.read(loads[0], loads[1]);
        for (at, (id, label)) in [("cpu", "CPU"), ("memory", "RAM")].into_iter().enumerate() {
            let what = format!("{id}, {name}");
            let button = desk.button(id);
            let widget = &button["widget"];
            assert_eq!(button["label"], label, "{what}");
            let drawing = format!("performance-meter/{look}");
            assert_eq!(widget["look"], drawing, "{what}");
            assert_eq!(widget["level"], levels[at], "{what}");
            assert_eq!(
                widget["value"],
                json!({ "text": loads[at].to_string(), "unit": "percent" }),
                "{what}"
            );
            for (part, expected) in parts {
                assert_eq!(widget["parts"][part], *expected, "{what}: {part}");
            }

            let Key { colours, picture } = key(levels[at]);
            for (part, expected) in colours {
                assert_eq!(colour(&button, part), *expected, "{what}: {part}");
            }
            let is_it = desk.picture(&button) == Some(glass(picture));
            assert!(is_it, "{what}: its glass is not {picture}");
        }
    }
}

/// In its three levels: the number, the colours of the drawing, those of the key and the glass
/// under it. Calm and in the warning the key is the one there was, and only the alarm is red.
#[test]
fn its_radars_are_green_and_all_of_them_is_red_in_the_alarm() {
    let parts = [
        ("signal", "#7dffa0"),
        ("signal_alarm", "#ff7a5c"),
        ("mark", "#ff5a3c"),
        // As it comes: one turn every four seconds.
        ("turn", "4000ms"),
    ];
    are_in_their_levels(NIGHT_SHIFT, "radar", &parts, |level| match level {
        "alarm" => Key {
            colours: &[
                ("background-rest", "#5e1409"),
                ("text-rest", "#fff1dc"),
                ("border", "#ff9a7a"),
            ],
            picture: "tests/fixtures/night-shift-text/images/red.webp",
        },
        _ => Key {
            colours: &[
                ("background-rest", "#0a2415"),
                ("text-rest", "#d8ffe2"),
                ("border", "#cdb88c"),
            ],
            picture: "tests/fixtures/night-shift-text/images/green.webp",
        },
    });
}

/// Those of Contraband are bars on the screen of an old tube, cyan, and it is still there in the
/// warning, amber, and in the alarm, red. Its keys have no edge, so its colour is not looked at.
#[test]
fn the_bars_of_contraband_are_on_a_screen_in_every_level() {
    let parts = [
        ("fill", "#7fe3e0"),
        ("fill_warn", "#f3c94b"),
        ("fill_alarm", "#ffb0bd"),
    ];
    are_in_their_levels(CONTRABAND, "bar", &parts, |level| match level {
        "alarm" => Key {
            colours: &[("background-rest", "#541422"), ("text-rest", "#fff1ee")],
            picture: "bundled-templates/contraband/widgets/performance-meter/red.webp",
        },
        "warn" => Key {
            colours: &[("background-rest", "#2c2206"), ("text-rest", "#ffeebb")],
            picture: "bundled-templates/contraband/widgets/performance-meter/amber.webp",
        },
        _ => Key {
            colours: &[("background-rest", "#0a2027"), ("text-rest", "#eef6f2")],
            picture: "bundled-templates/contraband/widgets/performance-meter/cyan.webp",
        },
    });
}

/// Where they were, and with the colours they had at rest and under the finger: nothing of the
/// key is another but what it shows.
#[test]
fn its_radars_are_the_keys_there_were() {
    let was = WithTexts::new("keys");
    let (mut was, mut now) = (Desk::on(&was.package), Desk::on(&brought("desktop/")));
    was.read(46, 82);
    now.read(46, 82);
    for (id, said) in [("cpu", "CPU 46%"), ("memory", "RAM 82%")] {
        let (before, after) = (was.button(id), now.button(id));
        // Its copy is the one there was, which is still a template as any other.
        assert_eq!(before["label"], said);
        assert_eq!(before.get("widget"), None);
        for what in [
            "row",
            "col",
            "rowSpan",
            "colSpan",
            "style",
            "actionKind",
            "appAction",
        ] {
            assert_eq!(after.get(what), before.get(what), "{id}: {what}");
        }
        assert!(after["widget"].is_object(), "{id} is no widget");
    }
    // And the others, whole.
    let others = |desk: &Desk| -> Vec<Value> {
        let view = desk.view();
        let all = view["view"]["page"]["components"].as_array().unwrap();
        let other = |one: &&Value| one["id"] != "cpu" && one["id"] != "memory";
        let mut others: Vec<Value> = all.iter().filter(other).cloned().collect();
        for one in &mut others {
            let uri = desk.picture(one);
            one["imageId"] = json!(uri);
            one.as_object_mut().unwrap().remove("iconId");
        }
        others
    };
    assert!(others(&now) == others(&was), "another key changed");
}

/// The processor of `package` opens the Task Manager in every level, and with the panel locked as any
/// key does; the memory does nothing. Both are widgets, or the texts they were.
fn a_tap_opens_the_task_manager(name: &str, package: &TemplatePackage, are_widgets: bool) {
    let task_manager = vec![
        KeyEvent::down(ScanCode(29)),
        KeyEvent::down(ScanCode(42)),
        KeyEvent::down(ScanCode(1)),
        KeyEvent::up(ScanCode(1)),
        KeyEvent::up(ScanCode(42)),
        KeyEvent::up(ScanCode(29)),
    ];
    let mut desk = Desk::on(package);
    for is_locked in [false, true] {
        if is_locked {
            desk.sends("lock");
            assert_eq!(desk.view()["locked"], true);
        }
        for (level, loads, _) in AGREED {
            desk.read(loads[0], loads[1]);
            let what = format!("{name}, {level}, locked: {is_locked}");
            assert_eq!(desk.button("cpu")["enabled"], true, "{what}");
            assert_eq!(desk.sends("cpu"), task_manager, "{what}");
            assert_eq!(desk.button("memory")["actionKind"], "none", "{what}");
            assert_eq!(desk.sends("memory"), [], "{what}");
        }
    }
    let shows = desk.button("cpu").get("widget").is_some();
    assert_eq!(shows, are_widgets, "{name}: it is the other one");
}

/// Those of Night Shift, as they did.
#[test]
fn a_tap_on_its_radars_does_what_it_did() {
    let was = WithTexts::new("taps");
    a_tap_opens_the_task_manager("as it was", &was.package, false);
    a_tap_opens_the_task_manager("now", &brought(NIGHT_SHIFT), true);
}

#[test]
fn a_tap_on_the_processor_of_contraband_opens_the_task_manager() {
    a_tap_opens_the_task_manager("Contraband", &brought(CONTRABAND), true);
}

/// With nothing read there is a dash, and the key still does what it does.
#[test]
fn without_a_reading_the_meters_have_a_dash_and_their_tap() {
    for template in [NIGHT_SHIFT, CONTRABAND] {
        let mut desk = Desk::on(&brought(template));
        desk.readings.set_cpu_load(Ok(None));
        desk.readings.set_memory(None);
        desk.panel.read_due(desk.start);
        for id in ["cpu", "memory"] {
            let what = format!("{template}, {id}");
            let widget = desk.button(id)["widget"].clone();
            assert!(widget.is_object(), "{what} is no widget");
            assert_eq!(widget["value"], Value::Null, "{what}");
            assert_eq!(widget["level"], "ok", "{what}");
            assert_eq!(widget["numbers"]["points"], 0, "{what}");
        }
        assert_eq!(desk.sends("cpu").len(), 6, "{template}");
    }
}

/// The review of a template finds nothing wrong in what it changes of the drawing `look`. Over a
/// picture the contrast cannot be measured, and that is all it says.
fn nothing_is_wrong_with(template: &str, look: &str) {
    let desk = Desk::on(&brought(template));
    let checks = serde_json::to_value(template_checks_of(&desk.panel)).unwrap();
    assert_eq!(
        checks["widgets"],
        json!([{ "widget": "performance-meter", "kind": "overImage", "look": look }]),
        "{template}"
    );
}

#[test]
fn nothing_is_wrong_with_what_it_changes_of_its_radars() {
    nothing_is_wrong_with(NIGHT_SHIFT, "radar");
}

#[test]
fn nothing_is_wrong_with_what_contraband_changes_of_its_bars() {
    nothing_is_wrong_with(CONTRABAND, "bar");
}

// --- C40: what does not change ---

/// The lines of the page `id` of a template with its pages at two spaces, as it is written.
fn page_of<'a>(yaml: &'a str, id: &str) -> Option<&'a str> {
    let start = yaml.find(&format!("  - id: {id}\n"))?;
    let after = &yaml[start + 1..];
    let next = [after.find("\n  - id: "), after.find("\nfolders:")];
    let end = next.into_iter().flatten().min()?;
    Some(&yaml[start..start + 1 + end + 1])
}

/// The files of `all`, each with the number of its bytes, and a number that changes with any.
fn fingerprint(all: &BTreeMap<String, Vec<u8>>) -> (usize, usize, u64) {
    // FNV-1a: it is to see that nothing changed, and not against anybody.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (path, bytes) in all {
        for byte in path.as_bytes().iter().chain([&0]).chain(bytes) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    (all.len(), all.values().map(Vec::len).sum(), hash)
}

/// Byte by byte, as they were before the meters: the template of V Rising, the one Plinth opens
/// when it can open no other, what there was of `features.yaml`, and the pictures of Night Shift
/// but for the two of its meters.
#[test]
fn no_other_template_changes() {
    let only = |path: &str, bytes: Vec<u8>| BTreeMap::from([(path.to_string(), bytes)]);
    let features = text("bundled-templates/features.yaml");
    let features = match page_of(&features, "meters") {
        Some(page) => features.replacen(page, "", 1),
        None => features,
    };
    let mut pictures = files(&here("bundled-templates/desktop/images"));
    pictures.retain(|name, _| name != "green.webp" && name != "red.webp");
    let fallback = text("templates/desktop-fallback.yaml").into_bytes();
    let now = [
        (
            "v-rising/",
            fingerprint(&files(&here("bundled-templates/v-rising"))),
        ),
        (
            "desktop-fallback.yaml",
            fingerprint(&only("desktop-fallback.yaml", fallback)),
        ),
        (
            "features.yaml, without its new page",
            fingerprint(&only("features.yaml", features.into_bytes())),
        ),
        (
            "the other pictures of desktop/, without the two",
            fingerprint(&pictures),
        ),
    ];
    assert_eq!(now, WERE);
}

/// What [`no_other_template_changes`] has to find.
const WERE: [(&str, (usize, usize, u64)); 4] = [
    ("v-rising/", (1, 15_423, 2_388_238_660_123_573_230)),
    (
        "desktop-fallback.yaml",
        (1, 15_911, 13_726_869_284_540_249_912),
    ),
    (
        "features.yaml, without its new page",
        (1, 12_147, 8_315_152_433_406_677_948),
    ),
    (
        "the other pictures of desktop/, without the two",
        (22, 2_895_064, 10_861_485_740_257_027_086),
    ),
];

/// Of Night Shift, only its two readings: all the rest of its file is the one there was.
#[test]
fn only_its_readings_are_written_in_another_way() {
    let without = |yaml: &str| -> (String, String) {
        // What is said at the top of the file of how it is kept may be another.
        let yaml = &yaml[yaml.find("schema_version:").unwrap()..];
        let start = yaml.find("      - { id: cpu,").expect("it has `cpu`");
        let end = yaml
            .find("      - { id: volume_down,")
            .expect("and then the volume");
        let rest = format!("{}{}", &yaml[..start], &yaml[end..]);
        (rest, yaml[start..end].to_string())
    };
    let (rest, its) = without(&text("bundled-templates/desktop/template.yaml"));
    let (was, before) = without(&text("tests/fixtures/night-shift-text/template.yaml"));
    assert_eq!(rest, was);
    assert!(before.contains("show:") && !before.contains("widget:"));
    assert!(its.contains("widget:") && !its.contains("show:"), "{its}");
}

/// The two pictures are the ones there were, and they are in the template once, where its
/// widget has them.
#[test]
fn its_two_glasses_are_the_ones_there_were() {
    let all = files(&here("bundled-templates/desktop"));
    let was = files(&here("tests/fixtures/night-shift-text/images"));
    assert_eq!(was.keys().collect::<Vec<_>>(), ["green.webp", "red.webp"]);
    for (name, bytes) in &was {
        let same = all.iter().filter(|(_, other)| *other == bytes);
        let places: Vec<&str> = same.map(|(path, _)| path.as_str()).collect();
        assert_eq!(places.len(), 1, "{name}: {places:?}");
        assert!(
            places[0].starts_with("widgets/performance-meter/"),
            "{name} is in {places:?}"
        );
    }
}

/// The template with the texts is for the tests: nobody gets it with Plinth.
#[test]
fn the_one_with_the_texts_is_not_installed() {
    let conf: Value = serde_json::from_str(&text("tauri.conf.json")).unwrap();
    let resources = conf["bundle"]["resources"].as_object().unwrap();
    let sample = here("tests/fixtures/night-shift-text");
    for from in resources.keys() {
        let from = here(from);
        assert!(!sample.starts_with(&from), "{} takes it", from.display());
    }
    // Nor is there another copy of it where they are taken from.
    let was = std::fs::read(sample.join("template.yaml")).unwrap();
    let brought = files(&here("bundled-templates"));
    let copies = brought.iter().filter(|(_, bytes)| **bytes == was);
    let copies: Vec<&str> = copies.map(|(path, _)| path.as_str()).collect();
    assert_eq!(copies, [""; 0]);
}

// --- C40: the page of meters of `features.yaml` ---

/// It has the three drawings, of the processor and of the memory, one of them in gigabytes, and
/// one that does something harmless: it writes a letter, as the keys of the page `keys` do.
#[test]
fn the_features_have_a_page_with_the_three_drawings() {
    let mut desk = Desk::on(&brought("features.yaml"));
    desk.panel
        .set_languages(vec![plinth_domain::LanguageTag::parse("es").unwrap()], None);
    let count = desk.view()["view"]["location"]["pageCount"]
        .as_u64()
        .unwrap();
    let mut names = Vec::new();
    for page in 1..=count {
        let view = desk.view();
        names.push(view["view"]["location"]["pageName"].clone());
        if view["view"]["key"] == "root/meters" {
            break;
        }
        assert!(page < count, "no page `meters`: {names:?}");
        desk.panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
    }
    assert_eq!(names.last(), Some(&json!("Medidores")));

    desk.read(46, 61);
    let view = desk.view();
    let all = view["view"]["page"]["components"].as_array().unwrap();
    let mut shown = Vec::new();
    let mut taps = Vec::new();
    for button in all {
        let id = button["id"].as_str().unwrap();
        let widget = &button["widget"];
        assert!(widget.is_object(), "{id} is no widget");
        let label = button["label"].as_str().unwrap_or_default();
        assert!(!label.is_empty(), "{id} has no name");
        assert_eq!(widget["level"], "ok", "{id}");
        let value = &widget["value"];
        shown.push((
            widget["look"].as_str().unwrap().to_string(),
            value["text"].as_str().unwrap().to_string(),
            value["unit"].as_str().unwrap().to_string(),
        ));
        let sent = desk.sends(id);
        if !sent.is_empty() {
            taps.push((id.to_string(), sent));
        }
    }
    for look in ["radar", "gauge", "bar"] {
        let look = format!("performance-meter/{look}");
        assert!(shown.iter().any(|(one, ..)| *one == look), "no {look}");
    }
    for (number, unit) in [("46", "percent"), ("61", "percent"), ("61,0", "gb")] {
        let is_there = |(_, text, its): &&(String, String, String)| text == number && its == unit;
        assert!(
            shown.iter().any(|one| is_there(&one)),
            "no {number} {unit}: {shown:?}"
        );
    }
    let [(id, sent)] = &taps[..] else {
        panic!("one of them does something, and only one: {taps:?}");
    };
    // The scan codes of the letters.
    let [down, up] = sent[..] else {
        panic!("{id} sends {sent:?}");
    };
    let letters = (16..=25).chain(30..=38).chain(44..=50).map(ScanCode);
    let writes = letters
        .map(|code| [KeyEvent::down(code), KeyEvent::up(code)])
        .any(|letter| letter == [down, up]);
    assert!(writes, "{id} writes no letter: {sent:?}");
}

// --- What the page is given to paint ---

/// What is in `file`: the two keys of `template` in each level, the calm, the warning and the alarm
/// of `loads`, and with nothing read, as the page is sent them, and their pictures. Like those of
/// `tests/generated.rs`, it is written only with `PLINTH_UPDATE_FIXTURES=1`.
fn is_what_the_page_paints(template: &str, file: &str, loads: [[u8; 2]; 3]) {
    let mut desk = Desk::on(&brought(template));
    let mut images = BTreeMap::new();
    let mut levels = serde_json::Map::new();
    let mut add = |name: &str, desk: &Desk| {
        let keys = ["cpu", "memory"].map(|id| desk.button(id));
        for key in &keys {
            let id = key["imageId"].as_str().expect("each has its glass");
            images.insert(id.to_string(), desk.picture(key).unwrap());
        }
        levels.insert(name.to_string(), json!(keys));
    };
    add("unread", &desk);
    for (name, [cpu, memory]) in ["ok", "warn", "alarm"].into_iter().zip(loads) {
        desk.read(cpu, memory);
        assert_eq!(desk.button("cpu")["widget"]["level"], name, "{template}");
        add(name, &desk);
    }
    let now = json!({ "levels": levels, "images": images });
    let now = format!("{}\n", serde_json::to_string_pretty(&now).unwrap());
    let file = here(file);
    if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
        std::fs::write(&file, &now).unwrap();
    }
    let there = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(
        there.replace("\r\n", "\n") == now,
        "the page paints another thing: run PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test night_shift"
    );
}

#[test]
fn the_page_paints_its_radars_as_they_are() {
    is_what_the_page_paints(NIGHT_SHIFT, LEVELS, [[46, 82], [74, 88], [91, 96]]);
}

#[test]
fn the_page_paints_the_bars_of_contraband_as_they_are() {
    let loads = [[46, 46], [74, 88], [88, 97]];
    is_what_the_page_paints(CONTRABAND, CONTRABAND_LEVELS, loads);
}
