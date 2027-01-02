//! What every button of the bundled templates and of the reference templates sends, recorded:
//! its keys, its batches and its waits, in the order they happen. Each press is made on a panel of
//! its own, with the demo keybinds, and compared with `tests/key-timeline.json`. The pages
//! of the folders are recorded too, each folder opened straight from the root. A button with a
//! long press has another entry after its tap's, with `"gesture": "long_press"`, and one with a
//! double tap another after those, with `"gesture": "double_tap"`. A button that repeats has
//! another after its tap's, with `"gesture": "down"`, the pointer going down on it. A gesture that
//! starts a loop or a repeat sends nothing itself: its entry holds what one round of it sends,
//! and `"every_ms"`. A button that shows `self.toggle` has another entry right after its tap's, with
//! `"press": 2`: a second tap on the same panel, in the state the first one switched it to. After a
//! template's entries, for each language its keys have, each gesture
//! that changes in that language has one more entry, with `"language"`: what it sends on a panel
//! with its texts and its keys in that language.
//!
//! The file is only rewritten with `PLINTH_UPDATE_FIXTURES=1`; any other run compares and never
//! writes.

mod stilled;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plinth_application::ports::{
    DisplayPrefs, GameKeybindProvider, KeySize, Layout, Motion, MovingPictures,
};
use std::sync::{Arc, OnceLock};

use plinth_application::plan::send_plan;
use plinth_application::testing::{
    Entry, InMemoryConfigStore, RecordingBackground, ShowAllLaunchers, Timeline,
};
use plinth_application::{Background, HubSender, InputSender, KeyHub, KeyValue, PanelId, Prefs};
use plinth_domain::{ComponentId, Gesture, ImageKind, LanguageTag, SidebarSide, Source, Template};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;
use plinth_tauri_lib::panel::{ComponentDto, NavIntentDto, Panel, PANEL_SIZE};
use serde_json::{json, Value};
use stilled::{stilled, Stilled};

/// The recorded timelines, relative to this crate.
const FIXTURE: &str = "tests/key-timeline.json";

/// Set it to rewrite [`FIXTURE`] with what the code sends now.
const UPDATE_VAR: &str = "PLINTH_UPDATE_FIXTURES";

/// The key size saved for every template. None is refused for it.
const KEY_SIZE: KeySize = KeySize::Medium;

/// Every template recorded, in order: its prefix in the file, its folder in this crate and its
/// name in that folder.
const TEMPLATES: [(&str, &str, &str); 18] = [
    ("bundled", "bundled-templates", "contraband/"),
    ("bundled", "bundled-templates", "desktop/"),
    ("bundled", "bundled-templates", "features.yaml"),
    ("bundled", "bundled-templates", "v-rising/"),
    ("fixtures", "tests/fixtures/templates", "folders.yaml"),
    ("fixtures", "tests/fixtures/templates", "keys.yaml"),
    ("reference", "tests/reference", "desktop-simple.yaml"),
    ("reference", "tests/reference", "full/"),
    ("reference", "tests/reference", "minimal.yaml"),
    ("reference", "tests/reference", "niebla/"),
    ("reference", "tests/reference", "theme-arte/"),
    ("reference", "tests/reference", "theme-continuo/"),
    ("reference", "tests/reference", "theme-cristal/"),
    ("reference", "tests/reference", "theme-cristal-motion/"),
    ("reference", "tests/reference", "theme-mosaico/"),
    ("reference", "tests/reference", "theme-neon/"),
    ("embedded", "templates", "desktop-fallback.yaml"),
    ("fixtures", "tests/fixtures/templates", "old-languages.yaml"),
];

type TestPanel<I> = Panel<I, StaticKeybindProvider, Timeline, InMemoryConfigStore>;

/// What a panel sends through, down to a timeline: straight to it, or as the application does,
/// through a [`KeyHub`].
trait Sends: InputSender + Clone {
    fn to(timeline: &Timeline) -> Self;
}

impl Sends for Timeline {
    fn to(timeline: &Timeline) -> Self {
        timeline.clone()
    }
}

impl Sends for HubSender<Timeline> {
    fn to(timeline: &Timeline) -> Self {
        KeyHub::new(timeline.clone()).sender(PanelId::Screen)
    }
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn config() -> InMemoryConfigStore {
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
    })
}

/// A new panel on `package`, with both its `sender` and its clock writing to `timeline`, and
/// every launcher shown. A press that opens one sends nothing: its timeline is empty.
fn panel<I: Sends>(
    package: &TemplatePackage,
    sender: I,
    timeline: &Timeline,
) -> Result<TestPanel<I>, String> {
    let mut panel = Panel::new(
        package,
        StaticKeybindProvider::demo(),
        sender,
        timeline.clone(),
        config(),
        PANEL_SIZE,
    )
    .map_err(|e| e.to_string())?;
    panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
    Ok(panel)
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
            Entry::RestoreCursor => {
                unreachable!(
                    "the key timeline presses with the mouse: it never restores the cursor"
                )
            }
        })
        .collect();
    Value::Array(entries)
}

/// Moves a panel on the root's first page to page `page` of `deck`: opens the folder `deck`
/// unless it is `None`, the root, then swipes forward `page` times.
fn go_to<I: InputSender>(name: &str, panel: &mut TestPanel<I>, deck: Option<&str>, page: usize) {
    if let Some(folder) = deck {
        let intent = NavIntentDto::OpenFolder {
            folder: folder.to_string(),
        };
        panel
            .answer_navigate(&intent)
            .unwrap_or_else(|e| panic!("{name}: opening `{folder}`: {e}"));
    }
    for _ in 0..page {
        panel
            .answer_navigate(&NavIntentDto::NextPage)
            .unwrap_or_else(|e| panic!("{name}: a swipe: {e}"));
    }
    let seen = panel.render().view;
    assert_eq!(
        (seen.location.deck.as_str(), seen.location.page_index),
        (deck.unwrap_or("root"), page),
        "{name}: moved to page {page} of {deck:?}"
    );
}

/// `presses` presses of `component` by `gesture`, one after the other on a new panel that
/// speaks `speaks`, on page `page` of `deck` (`None`, the root): what the last one sent and waited,
/// and for a loop or a repeat it started, what one round of it sent and waited, and how often a
/// round starts, in milliseconds.
#[allow(clippy::too_many_arguments)]
fn press<I: Sends>(
    name: &str,
    package: &TemplatePackage,
    (texts, keys): Speaks,
    deck: Option<&str>,
    page: usize,
    component: &str,
    gesture: Gesture,
    presses: usize,
) -> (Value, Option<u64>) {
    let timeline = Timeline::new();
    let background = Arc::new(RecordingBackground::new());
    let sender = I::to(&timeline);
    let mut panel = panel(package, sender.clone(), &timeline)
        .unwrap_or_else(|e| panic!("{name} does not load: {e}"));
    panel.set_languages(texts.to_vec(), keys.cloned());
    panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
    go_to(name, &mut panel, deck, page);
    for _ in 0..presses {
        let seen = panel.render().view;
        timeline.clear();
        panel
            .answer_press(component, &seen.key, false, gesture)
            .unwrap_or_else(|e| panic!("{name}: `{component}` {gesture} on page {page}: {e}"));
    }
    let mut every = None;
    for (_, job) in background.started() {
        send_plan(&job.plan, &sender, &timeline)
            .unwrap_or_else(|e| panic!("{name}: the loop of `{component}`: {e}"));
        every = Some(u64::try_from(job.every.as_millis()).unwrap());
    }
    (timeline_json(&timeline.entries()), every)
}

/// The template of `package`, as the panel loads it.
fn load(package: &TemplatePackage) -> Template {
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    source.load_package(package).unwrap()
}

/// The template `name` of `folder`, which loads as it is, with its moving pictures stopped.
fn read(folder: &str, name: &str) -> Stilled {
    let package = TemplateDir::new(manifest_dir().join(folder))
        .read(name)
        .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e));
    stilled(&package, &load(&package))
}

/// What a panel speaks: the languages of its texts, the first one preferred, and the one of its
/// keys.
type Speaks<'a> = (&'a [LanguageTag], Option<&'a LanguageTag>);

/// Neither texts nor keys in any language: the template as it is written.
const AS_WRITTEN: Speaks<'static> = (&[], None);

/// A button on screen: the folder of its deck (`None`, the root), its page's position in the
/// deck, the key of its view (`sidebar` for the sidebar), its id, its gestures and whether it
/// shows `self.toggle`.
struct Button {
    deck: Option<String>,
    page: usize,
    view: String,
    id: String,
    gestures: Vec<Gesture>,
    toggles: bool,
}

/// Whether the button `id` of `template` shows `self.toggle`.
fn toggles(template: &Template, id: &str) -> bool {
    template
        .find_component(&ComponentId::new(id))
        .and_then(|component| component.show.as_ref())
        .is_some_and(|show| show.source == Source::SelfToggle)
}

/// Every button of `package` on a panel that speaks `speaks`: the root's pages in order with their
/// components in the template's order, then each folder's pages the same way, then its sidebar
/// once, on the root's page 0.
fn buttons(label: &str, package: &TemplatePackage, (texts, keys): Speaks) -> Vec<Button> {
    let mut buttons = Vec::new();
    let template = load(package);
    let folders: Vec<String> = template
        .folders()
        .iter()
        .map(|folder| folder.id().as_str().to_string())
        .collect();
    let decks = std::iter::once(None).chain(folders.into_iter().map(Some));
    for deck in decks {
        let mut probe = panel(package, Timeline::new(), &Timeline::new()).unwrap();
        probe.set_languages(texts.to_vec(), keys.cloned());
        go_to(label, &mut probe, deck.as_deref(), 0);
        let page_count = probe.render().view.location.page_count;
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
                buttons.push(Button {
                    deck: deck.clone(),
                    page,
                    view: view.key.clone(),
                    id: component.id.clone(),
                    gestures: gestures(component),
                    toggles: toggles(&template, &component.id),
                });
            }
        }
    }
    let mut probe = panel(package, Timeline::new(), &Timeline::new()).unwrap();
    probe.set_languages(texts.to_vec(), keys.cloned());
    for component in &probe.render().sidebar {
        buttons.push(Button {
            deck: None,
            page: 0,
            view: "sidebar".to_string(),
            id: component.id.clone(),
            gestures: gestures(component),
            toggles: toggles(&template, &component.id),
        });
    }
    buttons
}

/// Every button of one template, as [`buttons`] walks them. A button with a long press or a
/// double tap is pressed again by each, right after its tap: the long press first; a button that
/// repeats, by the pointer going down. A button that shows `self.toggle` is tapped twice on one
/// panel right after its tap, and the second tap is recorded with `"press": 2`. Then, for each language the keys of the template
/// have, in order, every gesture of every button that changes in it, on a panel in that language,
/// with `"language"`.
fn record_template<I: Sends>(prefix: &str, folder: &str, name: &str) -> Vec<Value> {
    let opened = read(folder, name);
    let package = &opened.package;
    let label = format!("{prefix}/{name}");
    let entry = |button: &Button,
                 gesture: Gesture,
                 language: Option<&LanguageTag>,
                 pressed: (Value, Option<u64>)| {
        let (timeline, every) = pressed;
        let mut entry = json!({
            "template": label,
            "page": button.view,
            "component": button.id,
            "timeline": timeline,
        });
        if gesture != Gesture::Tap {
            entry["gesture"] = json!(gesture.to_string());
        }
        if let Some(language) = language {
            entry["language"] = json!(language.as_str());
        }
        if let Some(every) = every {
            entry["every_ms"] = json!(every);
        }
        entry
    };
    let pressed = |button: &Button, gesture: Gesture, speaks: Speaks, presses: usize| {
        press::<I>(
            &label,
            package,
            speaks,
            button.deck.as_deref(),
            button.page,
            &button.id,
            gesture,
            presses,
        )
    };

    let mut entries = Vec::new();
    for button in buttons(&label, package, AS_WRITTEN) {
        for &gesture in &button.gestures {
            entries.push(entry(
                &button,
                gesture,
                None,
                pressed(&button, gesture, AS_WRITTEN, 1),
            ));
            if gesture == Gesture::Tap && button.toggles {
                let mut second = entry(
                    &button,
                    gesture,
                    None,
                    pressed(&button, gesture, AS_WRITTEN, 2),
                );
                second["press"] = json!(2);
                entries.push(second);
            }
        }
    }
    let template = load(package);
    for language in template.key_languages() {
        let in_language = template.in_language(Some(&language), Some(&language));
        let action = |template: &Template, id: &str, gesture: Gesture| {
            template
                .find_component(&ComponentId::new(id))
                .and_then(|component| component.action_for(gesture).cloned())
        };
        let texts = [language.clone()];
        let speaks = (&texts[..], Some(&language));
        for button in buttons(&label, package, speaks) {
            for &gesture in &button.gestures {
                if action(&template, &button.id, gesture)
                    == action(&in_language, &button.id, gesture)
                {
                    continue;
                }
                let timeline = pressed(&button, gesture, speaks, 1);
                entries.push(entry(&button, gesture, Some(&language), timeline));
            }
        }
    }
    entries
}

/// The gestures `component` has, the tap first, and the pointer going down on a button that
/// repeats. None for a button with no tap (`actionKind: "none"`): it only shows, and is not
/// pressed.
fn gestures(component: &ComponentDto) -> Vec<Gesture> {
    if component.action_kind == "none" {
        return Vec::new();
    }
    let mut gestures = vec![Gesture::Tap];
    if component.repeats {
        gestures.push(Gesture::Down);
    }
    if component.long_press.is_some() {
        gestures.push(Gesture::LongPress);
    }
    if component.double_tap.is_some() {
        gestures.push(Gesture::DoubleTap);
    }
    gestures
}

/// Every button of every template, as the file holds them.
fn record<I: Sends>() -> Value {
    let entries: Vec<Value> = TEMPLATES
        .iter()
        .flat_map(|(prefix, folder, name)| record_template::<I>(prefix, folder, name))
        .collect();
    json!({ "templates": entries })
}

/// [`record`], done once for the tests that look at it. None but the one that compares it reads the
/// file: with `PLINTH_UPDATE_FIXTURES=1` that one is writing it meanwhile.
fn recorded() -> &'static Value {
    static RECORDED: OnceLock<Value> = OnceLock::new();
    RECORDED.get_or_init(record::<Timeline>)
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
    if let Err(message) = check_or_update(&fixture(), recorded(), update) {
        panic!("{message}");
    }
}

/// The keyboard every panel shares changes nothing of what one sends alone: its keys, its batches
/// and its waits.
#[test]
fn the_shared_keyboard_keeps_every_timeline() {
    if let Err(message) = check_or_update(&fixture(), &record::<HubSender<Timeline>>(), false) {
        panic!("{message}");
    }
}

/// Each button of `desktop/` sends what it sent before its drawing, as `desktop-simple.yaml` keeps
/// it, and only two things are new: the tap of `cpu` and the long press of `open_browser`. The lock
/// and the mouse button are tapped twice here, as they look otherwise while they are on; neither tap
/// sends anything, as before.
#[test]
fn the_desktop_sends_what_it_sent_before() {
    let sent = |template: &str| -> BTreeMap<String, Value> {
        let mut sent = BTreeMap::new();
        for entry in recorded()["templates"].as_array().unwrap() {
            if entry["template"] != template {
                continue;
            }
            let mut entry = entry.clone();
            entry.as_object_mut().unwrap().remove("template");
            let press = ["page", "component", "gesture", "press", "language"]
                .map(|key| entry[key].to_string())
                .join(" ");
            let twice = sent.insert(press.clone(), entry);
            assert_eq!(twice, None, "{template}: {press} is there twice");
        }
        assert!(!sent.is_empty(), "{template} is not recorded");
        sent
    };
    let before = sent("reference/desktop-simple.yaml");
    let mut now = sent("bundled/desktop/");
    let mut again = Vec::new();
    now.retain(|_, entry| {
        let is_again = entry["press"] == 2 && entry["page"] == "sidebar";
        if is_again {
            again.push((entry["component"].clone(), entry["timeline"].clone()));
        }
        !is_again
    });
    assert_eq!(
        again,
        [(json!("lock"), json!([])), (json!("mouse"), json!([]))]
    );
    let new: Vec<(Value, Value)> = now
        .iter()
        .filter(|(what, _)| !before.contains_key(*what))
        .map(|(_, entry)| (entry["component"].clone(), entry["gesture"].clone()))
        .collect();
    now.retain(|what, _| before.contains_key(what));
    assert_eq!(now, before);
    assert_eq!(
        new,
        [
            (json!("cpu"), Value::Null),
            (json!("open_browser"), json!("long_press")),
        ]
    );
}

/// A template added to one of these folders is recorded too.
#[test]
fn every_template_of_plinth_is_recorded() {
    for folder in ["bundled-templates", "templates", "tests/reference"] {
        let mut here = TemplateDir::new(manifest_dir().join(folder))
            .list()
            .unwrap();
        let mut recorded: Vec<&str> = TEMPLATES
            .iter()
            .filter(|(_, from, _)| *from == folder)
            .map(|(_, _, name)| *name)
            .collect();
        here.sort();
        recorded.sort();
        assert_eq!(recorded, here, "{folder}");
    }
}

/// With Windows in one language and another chosen in Plinth, every button sends what it sends with
/// Windows alone.
#[test]
fn the_language_chosen_does_not_change_what_a_button_sends() {
    let tag = |raw: &str| LanguageTag::parse(raw).unwrap();
    let mut compared = 0;
    for (prefix, folder, name) in TEMPLATES {
        let opened = read(folder, name);
        let package = &opened.package;
        // Any other sends the same whatever it is told.
        if load(package).key_languages().is_empty() {
            continue;
        }
        let label = format!("{prefix}/{name}");
        for (windows, chosen) in [("es-ES", "en"), ("en-US", "es")] {
            let windows = tag(windows);
            let alone = [windows.clone()];
            let with_chosen = [tag(chosen), windows.clone()];
            for button in buttons(&label, package, (&alone, Some(&windows))) {
                for &gesture in &button.gestures {
                    let sent = |texts: &[LanguageTag]| {
                        press::<Timeline>(
                            &label,
                            package,
                            (texts, Some(&windows)),
                            button.deck.as_deref(),
                            button.page,
                            &button.id,
                            gesture,
                            1,
                        )
                    };
                    assert_eq!(
                        sent(&with_chosen),
                        sent(&alone),
                        "{label}: `{}` {gesture}, Windows in {windows} and {chosen} chosen",
                        button.id
                    );
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 0, "no template has keys by language");
}

/// No picture of a template opened here moves, and its template is the one of its folder but for
/// that: the same pictures, of the same size, in the same order.
#[test]
fn the_templates_are_opened_with_their_pictures_stopped() {
    let mut stopped = 0;
    for (_, folder, name) in TEMPLATES {
        let dir = TemplateDir::new(manifest_dir().join(folder));
        let as_it_is = load(&dir.read(name).unwrap());
        let opened = read(folder, name);
        let still = load(&opened.package);
        assert_eq!(opened.package.yaml, dir.read(name).unwrap().yaml, "{name}");
        let pictures = |template: &Template| -> Vec<(String, u32, u32)> {
            let images = template.images().iter();
            images
                .map(|image| (image.origin.to_string(), image.width, image.height))
                .collect()
        };
        assert_eq!(pictures(&still), pictures(&as_it_is), "{name}");
        for (now, before) in still.images().iter().zip(as_it_is.images()) {
            let moves = before.animated && before.kind == ImageKind::Webp;
            if moves {
                assert!(!now.animated, "{name}: {} moves", now.origin);
                stopped += 1;
            } else {
                assert_eq!(now.bytes, before.bytes, "{name}: {}", now.origin);
            }
        }
    }
    assert!(stopped > 0, "no template has a moving picture");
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
    let other = json!({ "templates": [{ "template": "bundled/x.yaml", "page": "root/p0",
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
