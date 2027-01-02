//! How every button of the bundled templates, of the embedded one and of the reference templates
//! looks, recorded before the sidebar and Quit could have a look of their own. It is compared with
//! `tests/look-before.json`, one entry per view: its buttons at rest, and then those that change
//! with the lock on (`locked`) and with the mouse let onto the panel (`mouse_free`).
//!
//! Of each button: the eight colours it is painted with, what a tap does, whether it is `enabled`,
//! its icon and its picture, by the file or the name each has in the template, and its name. Quit's colour while it is pressed is left out: it changed on
//! purpose. So are the colours, the icon and the picture of the sidebar of `desktop/` alone, which is
//! the controls of a ship since then ([`IS_ANOTHER`]): what each does, whether it is `enabled` and its
//! name are still compared, and so is all of the rest of that template. But for two: its processor and
//! its memory are radars now, and no texts ([`METERS`]). Of them the picture and the name are left out,
//! and their colours, calm, are the ones they had. `tests/night_shift.rs` looks at what they show.
//!
//! A page that is new, as that of the meters of `features.yaml`, had no look before ([`NEW`]),
//! nor had a template that is ([`NEW_TEMPLATES`]).
//!
//! The file is only rewritten with `PLINTH_UPDATE_FIXTURES=1`; any other run compares and never
//! writes. A change of colours is not a reason to rewrite it: it is what it is here to stop.

mod stilled;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use plinth_application::ports::{
    DisplayPrefs, GameKeybindProvider, KeySize, Layout, Motion, MovingPictures,
};
use plinth_application::testing::{InMemoryConfigStore, ShowAllLaunchers, Timeline};
use plinth_application::Prefs;
use plinth_domain::{Gesture, ImageAsset, SidebarSide, STYLE_TOKENS};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;
use plinth_tauri_lib::panel::{ComponentDto, NavIntentDto, Panel, RenderView, PANEL_SIZE};
use serde_json::{json, Map, Value};
use stilled::stilled;

/// The recorded looks, relative to this crate.
const FIXTURE: &str = "tests/look-before.json";

/// Set it to rewrite [`FIXTURE`] with how the templates look now.
const UPDATE_VAR: &str = "PLINTH_UPDATE_FIXTURES";

/// Every folder of templates looked at: its name in the file and its path in this crate.
const FOLDERS: [(&str, &str); 3] = [
    ("bundled", "bundled-templates"),
    ("embedded", "templates"),
    ("reference", "tests/reference"),
];

/// The template whose sidebar has another look on purpose: a picture for each of its four buttons,
/// and another one for two of them while they are on.
const IS_ANOTHER: &str = "bundled/desktop/";

/// The two buttons of that template that were a text with a reading and have a widget now.
const METERS: [&str; 2] = ["cpu", "memory"];

/// The pages there were not when this was recorded: their template and their key.
const NEW: [(&str, &str); 1] = [("bundled/features.yaml", "root/meters")];

/// The templates there were not.
const NEW_TEMPLATES: [&str; 2] = ["bundled/contraband/", "reference/contraband-dev/"];

/// The rule of panel.css that painted Quit whatever its theme said, as it was before Quit could
/// have a look of its own. While panel.css has it, it is what is seen; without it, Quit is painted
/// with its `style` alone.
const QUIT_RULE: &str = "\n.plinth-button[data-app-action=\"quit\"] {";

type TestPanel = Panel<Timeline, StaticKeybindProvider, Timeline, InMemoryConfigStore>;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn panel(name: &str, package: &TemplatePackage) -> TestPanel {
    let timeline = Timeline::new();
    let config = InMemoryConfigStore::new(Prefs {
        key_size: KeySize::Medium,
        sidebar_side: SidebarSide::Right,
        last_template: None,
        display: DisplayPrefs::default(),
        layout: Layout::default(),
        motion: Motion::default(),
        moving_pictures: MovingPictures::default(),
        keep_mouse_off: true,
        keep_windows_off: true,
        panel_on_screen: true,
        upright_bar: Default::default(),
        language: None,
    });
    let mut panel = Panel::new(
        package,
        StaticKeybindProvider::demo(),
        timeline.clone(),
        timeline,
        config,
        PANEL_SIZE,
    )
    .unwrap_or_else(|e| panic!("{name} does not load: {e}"));
    panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
    panel
}

/// `package` as it is on page `page` of `deck` (`None`, the root), on a panel of its own.
fn panel_at(name: &str, package: &TemplatePackage, deck: Option<&str>, page: usize) -> TestPanel {
    let mut panel = panel(name, package);
    let folder = deck.map(|folder| NavIntentDto::OpenFolder {
        folder: folder.to_string(),
    });
    for intent in folder
        .into_iter()
        .chain((0..page).map(|_| NavIntentDto::NextPage))
    {
        panel
            .answer_navigate(&intent)
            .unwrap_or_else(|e| panic!("{name}: page {page} of {deck:?}: {e}"));
    }
    panel
}

/// Whether panel.css still paints Quit by itself.
fn css_paints_quit() -> bool {
    let css = manifest_dir().join("../../ui/src/panel.css");
    let css = std::fs::read_to_string(css).expect("panel.css is readable");
    css.replace("\r\n", "\n").contains(QUIT_RULE)
}

/// The variable of a token.
fn variable(token: &str) -> String {
    format!("--plinth-{}", token.replace('.', "-"))
}

/// The colours `button` is painted with, by token without its `color.button.`: the theme's, over them what panel.css gives
/// Quit, and over those the button's own.
fn colours(view: &RenderView, button: &ComponentDto, css_paints_quit: bool) -> Value {
    let quits = button.app_action == Some("quit");
    let theme = |token: &str| view.theme[&variable(token)].clone();
    let by_css = |token: &str| match token {
        "color.button.background.rest" => Some(theme("color.quit.background")),
        "color.button.text.rest" | "color.button.icon.rest" => Some(theme("color.quit.text")),
        "color.button.halo.rest" | "color.button.shadow" | "color.button.chip.background.rest" => {
            Some("#00000000".to_string())
        }
        _ => None,
    };
    let seen = STYLE_TOKENS.iter().filter_map(|&token| {
        if quits && token == "color.button.background.pressed" {
            return None;
        }
        let own = button.style.get(&variable(token)).cloned();
        let of_quit = || (quits && css_paints_quit).then(|| by_css(token)).flatten();
        let colour = own.or_else(of_quit).unwrap_or_else(|| theme(token));
        let name = token.trim_start_matches("color.button.");
        Some((name.to_string(), Value::from(colour)))
    });
    Value::Object(seen.collect())
}

/// How each button of `view`, of the template `of`, looks, by its id: those of the page and then the
/// sidebar's.
///
/// The id of an image counts those of its template, so one more or one less changes that of others:
/// what is compared is which of `images` it is.
fn looks(
    of: &str,
    images: &[ImageAsset],
    view: &RenderView,
    css_paints_quit: bool,
) -> Vec<(String, Value)> {
    let called = |id: &Option<String>| {
        let id = id.as_deref()?;
        let (_, index) = id.rsplit_once('i').expect("t<generation>i<index>");
        let index: usize = index.parse().expect("the index of an image");
        Some(images[index].origin.to_string())
    };
    let page = view.view.page.components.iter().map(|b| ("page", b));
    let sidebar = view.sidebar.iter().map(|b| ("sidebar", b));
    page.chain(sidebar)
        .map(|(place, button)| {
            let mut look = json!({
                "colours": colours(view, button, css_paints_quit),
                "does": button.app_action.unwrap_or(button.action_kind),
                "enabled": button.enabled,
                "icon": called(&button.icon_id),
                "image": called(&button.image_id),
                "name": button.label,
            });
            if of == IS_ANOTHER && place == "sidebar" {
                let look = look.as_object_mut().expect("a look is an object");
                look.retain(|what, _| !["colours", "icon", "image"].contains(&what.as_str()));
            }
            if of == IS_ANOTHER && place == "page" && METERS.contains(&&*button.id) {
                let look = look.as_object_mut().expect("a look is an object");
                look.retain(|what, _| !["image", "name"].contains(&what.as_str()));
            }
            (format!("{place}/{}", button.id), look)
        })
        .collect()
}

/// Those of `now` that are not as `rest` has them.
fn changed(rest: &[(String, Value)], now: Vec<(String, Value)>) -> Value {
    assert_eq!(rest.len(), now.len(), "a button came or went");
    let changed = now
        .into_iter()
        .zip(rest)
        .filter(|(now, rest)| now != *rest)
        .map(|(now, _)| now);
    Value::Object(changed.collect())
}

/// The view with the lock on. `None` where the template has no lock at hand.
fn locked(name: &str, panel: &mut TestPanel) -> Option<RenderView> {
    let view = panel.render();
    let lock = view
        .sidebar
        .iter()
        .chain(&view.view.page.components)
        .find(|button| button.app_action == Some("toggle_lock"))?;
    panel
        .answer_press(&lock.id, &view.view.key, false, Gesture::Tap)
        .unwrap_or_else(|e| panic!("{name}: the lock: {e}"));
    let view = panel.render();
    assert!(view.locked, "{name}: the lock is on");
    Some(view)
}

/// Every view of one template, by its key.
fn views_of(of: &str, folder: &str, name: &str, css_paints_quit: bool) -> Value {
    let package = TemplateDir::new(manifest_dir().join(folder))
        .read(name)
        .unwrap_or_else(|e| panic!("{name} cannot be read: {e}"));
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    let template = source
        .load_package(&package)
        .unwrap_or_else(|e| panic!("{name} does not load: {e}"));
    let opened = stilled(&package, &template);
    let images = template.images();
    let folders = template.folders().iter().map(|f| f.id().as_str());
    let mut views = Map::new();
    for deck in std::iter::once(None).chain(folders.map(Some)) {
        let mut page = 0;
        loop {
            let at = || panel_at(name, &opened.package, deck, page);
            let view = at().render();
            let rest = looks(of, images, &view, css_paints_quit);
            let with_the_lock = locked(name, &mut at()).map_or(Value::Null, |view| {
                changed(&rest, looks(of, images, &view, css_paints_quit))
            });
            let mut free = at();
            free.set_keep_mouse_off(false);
            let free = free.render();
            assert!(!free.mouse_guard, "{name}: the mouse is let on");
            let is_new = NEW.contains(&(of, &view.view.key));
            let seen = (!is_new).then(|| {
                json!({
                    "rest": Value::Object(rest.iter().cloned().collect()),
                    "locked": with_the_lock,
                    "mouse_free": changed(&rest, looks(of, images, &free, css_paints_quit)),
                })
            });
            views.extend(seen.map(|seen| (view.view.key.clone(), seen)));
            page += 1;
            if page == view.view.location.page_count {
                break;
            }
        }
    }
    Value::Object(views)
}

/// Every template, by its folder and its name.
fn record() -> BTreeMap<String, Value> {
    let css_paints_quit = css_paints_quit();
    let mut templates = BTreeMap::new();
    for (prefix, folder) in FOLDERS {
        let names = TemplateDir::new(manifest_dir().join(folder)).list();
        for name in names.expect("the templates are readable") {
            let of = format!("{prefix}/{name}");
            if NEW_TEMPLATES.contains(&&*of) {
                continue;
            }
            let views = views_of(&of, folder, &name, css_paints_quit);
            templates.insert(of, views);
        }
    }
    templates
}

/// [`record`], done once for the two tests that look at it.
fn recorded() -> &'static BTreeMap<String, Value> {
    static RECORDED: OnceLock<BTreeMap<String, Value>> = OnceLock::new();
    RECORDED.get_or_init(record)
}

/// `templates` as the file holds them: one button per line.
fn written(templates: &BTreeMap<String, Value>) -> String {
    fn open(value: &Value, depth: usize, indent: usize) -> String {
        match value {
            Value::Object(entries) if depth > 0 && !entries.is_empty() => {
                let space = " ".repeat(indent + 1);
                let lines: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| {
                        format!(
                            "{space}{}: {}",
                            Value::from(key.as_str()),
                            open(value, depth - 1, indent + 1)
                        )
                    })
                    .collect();
                format!("{{\n{}\n{}}}", lines.join(",\n"), " ".repeat(indent))
            }
            other => other.to_string(),
        }
    }
    open(&json!(templates), 4, 0) + "\n"
}

/// Where `now` and `before` differ, one line each.
fn differences(place: &str, before: &Value, now: &Value, found: &mut Vec<String>) {
    if let (Value::Object(b), Value::Object(n)) = (before, now) {
        let keys: std::collections::BTreeSet<_> = b.keys().chain(n.keys()).collect();
        for key in keys {
            let of = |map: &Map<String, Value>| map.get(key).cloned().unwrap_or(Value::Null);
            differences(&format!("{place} > {key}"), &of(b), &of(n), found);
        }
    } else if before != now {
        found.push(format!("{place}: {before} -> {now}"));
    }
}

#[test]
fn no_template_changes_its_look() {
    let path = manifest_dir().join(FIXTURE);
    let now = recorded();
    if std::env::var_os(UPDATE_VAR).is_some() {
        std::fs::write(&path, written(now)).unwrap();
        return;
    }
    let before = std::fs::read_to_string(&path).expect("the looks are recorded");
    let before: Value = serde_json::from_str(&before).expect("the looks are JSON");
    let mut found = Vec::new();
    differences("", &before, &json!(now), &mut found);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The record looks at something: templates of the three folders, Quit in red, and buttons that the
/// lock dims. The rest of the views are only as good as these.
#[test]
fn the_record_has_what_can_change() {
    let templates = recorded();
    for (prefix, _) in FOLDERS {
        assert!(
            templates.keys().any(|name| name.starts_with(prefix)),
            "{prefix}"
        );
    }
    let quit = &templates["bundled/features.yaml"]["root/keys"]["rest"]["sidebar/quit"];
    assert_eq!(quit["does"], "quit");
    let colours = &quit["colours"];
    assert_eq!(colours["background.rest"], "#b23a48");
    assert_eq!(colours["text.rest"], "#ffffff");
    assert_eq!(colours["halo.rest"], "#00000000");
    let locked = &templates["bundled/features.yaml"]["root/keys"]["locked"];
    assert_eq!(locked["sidebar/quit"]["enabled"], false);

    // Only the look of the sidebar of one template is left out, with what its two meters show, and
    // nothing else of anything.
    let whole = ["colours", "does", "enabled", "icon", "image", "name"];
    for (name, views) in templates {
        for (key, view) in views.as_object().unwrap() {
            for (button, look) in view["rest"].as_object().unwrap() {
                let has: Vec<&str> = look.as_object().unwrap().keys().map(|k| &**k).collect();
                let is_left = name == IS_ANOTHER && button.starts_with("sidebar/");
                let is_meter =
                    name == IS_ANOTHER && METERS.iter().any(|id| *button == format!("page/{id}"));
                let wanted = if is_left {
                    &["does", "enabled", "name"][..]
                } else if is_meter {
                    &["colours", "does", "enabled", "icon"][..]
                } else {
                    &whole
                };
                assert_eq!(has, wanted, "{name}, {key}: {button}");
            }
        }
    }
    let home = &templates[IS_ANOTHER]["root/home"];
    let bar = home["rest"].as_object().unwrap().keys();
    let bar: Vec<&String> = bar.filter(|id| id.starts_with("sidebar/")).collect();
    assert_eq!(
        bar,
        [
            "sidebar/back",
            "sidebar/lock",
            "sidebar/mouse",
            "sidebar/quit"
        ]
    );
}
