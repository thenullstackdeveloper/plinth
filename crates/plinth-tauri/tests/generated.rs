//! What the UI and the template schema take from the token catalog, written from it so both
//! languages share one source:
//!
//! - `ui/src/testing/fixtures/themes/<theme>.json`: every token of the theme as the CSS variables
//!   `render_state` sends (`vars`), and the style each tone gives a button (`tones`);
//! - `ui/src/testing/fixtures/reference/<name>.json`: what the panel draws with each folder
//!   `tests/reference/theme-<name>/`, the reference template of a theme or, as `cristal-motion`,
//!   another of one, as `{ "view": …, "images": … }`: the answers of `render_state` and
//!   `template_images`;
//! - `ui/src/testing/fixtures/reference/niebla.json`: the same for `tests/reference/niebla/`, whose
//!   moving pictures weigh megabytes: `images` leaves them out and `files` says which file of the
//!   folder each one is, as `{ "<id>": "<path>" }`, for the UI to read it from there;
//! - `ui/src/testing/fixtures/bundled/desktop.json`: the same, with its `files`, for
//!   `bundled-templates/desktop/`, the template Plinth opens with, with every launcher shown;
//! - `ui/src/testing/fixtures/bundled/in-languages.json`: every page of every template of
//!   `bundled-templates/`, and of the embedded one, once, and what its buttons say in each language of Plinth, for the UI
//!   to look at whether it fits: `BundledInLanguages` in `ui/e2e/panel.e2e.ts` says its shape;
//! - `ui/src/testing/fixtures/reference/in-languages.json`: the same of the templates of
//!   `tests/reference/` that the Storybook shows as they are: `niebla` and one for each theme;
//! - `ui/src/testing/fixtures/device-fits.json`: the templates `tests/fixtures/templates/fit-*.yaml`
//!   on the screen of some devices, each with how much of its size it is drawn at, its view and
//!   its images; and, of one that does not fit, why, for the stories of `DeviceFrame`;
//! - `ui/src/testing/fixtures/svg-stills.json`: a few animated SVGs, each with the still one Rust
//!   makes of it, as `{ "<name>": { "svg": …, "still": … } }`;
//! - `ui/src/testing/fixtures/host-texts.json`: the words of the tray that the pages say too, in
//!   each language that has its texts, as `{ "<tag>": { "<key>": … } }`: both say the same;
//! - `ui/src/testing/fixtures/decimal-marks.json`: what each language writes between the units and
//!   the tenths of a reading, as `{ "<tag>": "," }`, for the UI to compare with its own;
//! - `ui/src/testing/fixtures/editor.json`: what the settings window gets to edit
//!   `tests/fixtures/templates/editor.yaml`, for the fake backend of the UI;
//! - `ui/src/testing/fixtures/editor-rules.json`: whether a template loads with each action in each
//!   gesture of buttons of several shapes, and of each of their states, as
//!   `[{ button, face, gesture, action, taken }]`, for the UI to offer only what does;
//! - `ui/src/testing/fixtures/editor-says.json`: some of what Rust says of a draft, in each
//!   language, to measure that there is room for it;
//! - `ui/src/testing/fixtures/leaving.json`: what is left of a template without each of its pages
//!   and its folders, once all Rust refuses with them gone goes too, in any language, as
//!   `[{ name, language, template, cases: [{ target, refused, after, links }] }]`, for the UI to
//!   take away the same and to say it before it does;
//! - `ui/src/testing/fixtures/macro-times.json`: how long macros of every kind of step take, as
//!   `[{ steps, ms }]`, for the UI to count it as Rust does;
//! - `ui/src/testing/fixtures/key-names.json`: the name of every key a template can have, for the
//!   UI to know them all;
//! - in `schema/plinth.template.schema.json`, the names of the themes (`theme` as text and its
//!   `base`), the names of the tones (`tone`), and a `properties` entry for each key a template
//!   may write in `theme` and in `style`. Those entries only document the keys for an author's
//!   editor: each has the value schema of the map's `additionalProperties`, and the keys are
//!   still checked by `propertyNames` and by the catalog, so what loads and every message stay
//!   the same.
//!
//! The files are only rewritten with `PLINTH_UPDATE_FIXTURES=1`; any other run compares and
//! never writes.
//!
//! `tests/public_names.txt` keeps the public names of the format: the themes, the tones and the
//! tokens a template may change. A name never leaves it, and a token in it stays one a template
//! may change; a new name is added in the same change.

mod stilled;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use plinth_application::ports::{
    DisplayPrefs, KeySize, Layout, Motion, MovingPictures, StoreError, StoreProblem,
};
use plinth_application::testing::{
    FakeClock, FakeInputSender, InMemoryConfigStore, ShowAllLaunchers,
};
use plinth_application::theme_css::{override_vars, theme_vars};
use plinth_application::{
    changes, ByHand, EditAction, EditButton, EditError, EditGesture, EditStep, GameKeybindProvider,
    Prefs, TemplateError, ThemeVar, UprightBar,
};
use plinth_domain::theme::Tone;
use plinth_domain::{
    decimal_mark, Action, ComponentId, FitArea, ImageKind, ImageOrigin, InvalidCode, LanguageTag,
    Location, PanelSize, SidebarSide, Template, TemplateInvalid, ThemeCatalog, STYLE_TOKENS,
};
use plinth_infra::design_tokens::{embedded_catalog, TOKENS_SRC};
use plinth_infra::image_still::first_instant_svg;
use plinth_infra::key_names::KEY_NAMES;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::launchers::{default_launchers, LaunchTarget, TableLaunchers};
use plinth_infra::plugins::WasmWidgets;
use plinth_infra::strict_yaml;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_edit::{edited, open, Opened};
use plinth_infra::template_fs::FsTemplateSource;
use plinth_infra::template_text::EditLanguages;
use plinth_tauri_lib::device_fit::device_fit;
use plinth_tauri_lib::editor::{
    open_on, EditActionDto, EditApartDto, EditButtonDto, EditGestureDto, EditStepDto,
    EditTemplateDto, OpenedTemplates, PlaceDto,
};
use plinth_tauri_lib::panel::{ComponentDto, NavIntentDto, Panel, RenderView, PANEL_SIZE};
use plinth_tauri_lib::say::{Failure, Label, UiLanguage};
use plinth_tauri_lib::templates::{Refusal, TemplateFolders, TemplateRefusal};
use serde_json::{json, Map, Value};
use stilled::stilled;

/// Set it to rewrite the generated files with what the catalog gives now.
const UPDATE_VAR: &str = "PLINTH_UPDATE_FIXTURES";

/// What a stale run says to do.
const UPDATE_HINT: &str =
    "run PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated";

/// The theme fixtures, relative to this crate.
const THEMES_DIR: &str = "../../ui/src/testing/fixtures/themes";

/// The reference templates, relative to this crate: a theme's is its folder `theme-<theme>/`.
const REFERENCE_DIR: &str = "tests/reference";

/// The reference template with moving pictures too large to be copied into its fixture.
const NIEBLA: &str = "niebla/";

/// Contraband for developers, whose fixture is as that of [`NIEBLA`].
const CONTRABAND_DEV: &str = "contraband-dev/";

/// What the reference templates draw, relative to this crate.
const REFERENCE_FIXTURES_DIR: &str = "../../ui/src/testing/fixtures/reference";

/// What the built-in `desktop/` draws, relative to this crate.
const DESKTOP_FIXTURE: &str = "../../ui/src/testing/fixtures/bundled/desktop.json";

/// What the built-in `contraband/` draws, relative to this crate.
const CONTRABAND_FIXTURE: &str = "../../ui/src/testing/fixtures/bundled/contraband.json";

/// The pages of every built-in template with their texts in each language, relative to this crate.
const BUNDLED_IN_LANGUAGES: &str = "../../ui/src/testing/fixtures/bundled/in-languages.json";

/// The same of the reference templates the Storybook shows, relative to this crate.
const REFERENCE_IN_LANGUAGES: &str = "../../ui/src/testing/fixtures/reference/in-languages.json";

/// The templates on the screen of some devices, relative to this crate.
const DEVICE_FITS: &str = "../../ui/src/testing/fixtures/device-fits.json";

/// The animated SVGs with their first instants, relative to this crate.
const SVG_STILLS: &str = "../../ui/src/testing/fixtures/svg-stills.json";

/// How each language writes a number, relative to this crate.
const DECIMAL_MARKS: &str = "../../ui/src/testing/fixtures/decimal-marks.json";

/// The words the tray and the pages share, relative to this crate.
const HOST_TEXTS: &str = "../../ui/src/testing/fixtures/host-texts.json";

/// A template opened to edit it, relative to this crate.
const EDITOR: &str = "../../ui/src/testing/fixtures/editor.json";

/// What each gesture of a button takes, relative to this crate.
const EDITOR_RULES: &str = "../../ui/src/testing/fixtures/editor-rules.json";

/// What Rust says of a draft in each language, relative to this crate.
const EDITOR_SAYS: &str = "../../ui/src/testing/fixtures/editor-says.json";

/// What goes with each page and folder, relative to this crate.
const LEAVING: &str = "../../ui/src/testing/fixtures/leaving.json";

/// How long some macros take, relative to this crate.
const MACRO_TIMES: &str = "../../ui/src/testing/fixtures/macro-times.json";

/// The names of the keys, relative to this crate.
const KEYS: &str = "../../ui/src/testing/fixtures/key-names.json";

/// The template schema, relative to this crate.
const SCHEMA: &str = "../../schema/plinth.template.schema.json";

/// The snapshot of public names, relative to this crate.
const PUBLIC_NAMES: &str = "tests/public_names.txt";

fn at(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn updating() -> bool {
    std::env::var_os(UPDATE_VAR).is_some()
}

fn catalog() -> ThemeCatalog {
    embedded_catalog().expect("the embedded catalog loads")
}

// --- The theme fixtures ---

fn vars_object(vars: Vec<ThemeVar>) -> Value {
    Value::Object(
        vars.into_iter()
            .map(|var| (var.name, Value::String(var.value)))
            .collect(),
    )
}

/// Each theme of the catalog with its fixture: `{ "vars": {…}, "tones": { "<tone>": {…} }, "quit": {…} }`,
/// the last one the red a button that quits is sent with.
fn theme_fixtures(catalog: &ThemeCatalog) -> Vec<(String, String)> {
    catalog
        .theme_names()
        .into_iter()
        .map(|name| {
            let theme = catalog
                .resolve_with(name, vec![])
                .expect("a theme of the catalog resolves");
            let tones: Map<String, Value> = Tone::ALL
                .into_iter()
                .map(|tone| {
                    let style = vars_object(override_vars(&theme.tone_style(tone)));
                    (tone.as_str().to_string(), style)
                })
                .collect();
            let fixture = json!({
                "vars": vars_object(theme_vars(&theme)),
                "tones": tones,
                "quit": vars_object(override_vars(&theme.quit_style())),
            });
            let text = serde_json::to_string_pretty(&fixture).unwrap();
            (format!("{THEMES_DIR}/{name}.json"), format!("{text}\n"))
        })
        .collect()
}

// --- What the reference templates of the themes draw ---

/// The default preferences with `Medium` keys saved, which `Fill`, the default layout, does not use.
fn reference_prefs() -> Prefs {
    Prefs {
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
        upright_bar: plinth_application::UprightBar::default(),
        language: None,
    }
}

/// Each folder `theme-<theme>/` of the reference templates with its fixture: the panel opened on
/// it, without launchers, as `{ "view": render_state, "images": template_images }`.
fn reference_fixtures() -> Vec<(String, String)> {
    let dir = TemplateDir::new(at(REFERENCE_DIR));
    dir.list()
        .expect("the reference templates are readable")
        .into_iter()
        .filter_map(|name| {
            let theme = name.strip_prefix("theme-")?.strip_suffix('/')?.to_string();
            let panel = reference_panel(&name, &reference_package(&dir, &name));
            let fixture = json!({ "view": panel.render(), "images": panel.template_images() });
            Some(reference_file(&theme, &fixture))
        })
        .collect()
}

/// `niebla/` with its fixture, as `reference_fixtures` gives those of the themes, but for its
/// moving pictures.
fn niebla_fixture() -> Vec<(String, String)> {
    designed_fixture(NIEBLA)
}

fn contraband_dev_fixture() -> Vec<(String, String)> {
    designed_fixture(CONTRABAND_DEV)
}

fn designed_fixture(name: &str) -> Vec<(String, String)> {
    let package = reference_package(&TemplateDir::new(at(REFERENCE_DIR)), name);
    let mut panel = reference_panel(name, &package);
    panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
    let fixture = without_moving_pictures(name, &package, &panel);
    vec![reference_file(name.trim_end_matches('/'), &fixture)]
}

/// What `panel`, opened on `package`, draws, without copying its moving pictures: `files` has the
/// path of each in the folder, and `images` only its still one.
fn without_moving_pictures(name: &str, package: &TemplatePackage, panel: &ReferencePanel) -> Value {
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    let template = source
        .load_package(package)
        .unwrap_or_else(|e| panic!("{name} does not load: {}", e));

    let mut images = panel.template_images();
    let mut files = BTreeMap::new();
    for (index, image) in template.images().iter().enumerate() {
        let ImageOrigin::File(path) = &image.origin else {
            continue;
        };
        if image.animated && image.kind != ImageKind::Svg {
            let id = format!("t{}i{index}", panel.render().generation);
            images
                .remove(&id)
                .unwrap_or_else(|| panic!("the panel has no image {id}, {}", path.as_str()));
            files.insert(id, path.as_str().to_string());
        }
    }
    json!({ "view": panel.render(), "images": images, "files": files })
}

type ReferencePanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

fn reference_package(dir: &TemplateDir, name: &str) -> TemplatePackage {
    dir.read(name)
        .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e))
}

/// The panel opened on the reference template `name`, without launchers.
fn reference_panel(name: &str, package: &TemplatePackage) -> ReferencePanel {
    let mut panel = Panel::new(
        package,
        StaticKeybindProvider::demo(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::new(reference_prefs()),
        PANEL_SIZE,
    )
    .unwrap_or_else(|e| panic!("{name} does not open: {e}"));
    // Nothing is read: a widget has a dash, and the colours its template gives it.
    panel.set_widgets(Arc::new(WasmWidgets::builtin(&at("../.."))));
    panel
}

/// The templates of the tests of `device_fit.rs` on the screen of some devices, by the name of
/// the story that draws each: the screen, the scale in hundredths, and what the panel answers.
fn device_fits() -> Vec<(String, String)> {
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    let on = |name: &str, (width, height): (u16, u16), bar: UprightBar| {
        let path = at("tests/fixtures/templates").join(format!("fit-{name}.yaml"));
        let yaml = std::fs::read_to_string(path).unwrap();
        let package = TemplatePackage::single_file(yaml);
        let template = source.load_package(&package).unwrap();
        let screen = PanelSize { width, height };
        let size = json!({ "width": width, "height": height });
        let fit = match device_fit(&template, screen) {
            Ok(fit) => fit,
            Err(why) => {
                let why = Refusal::DoesNotFit(Box::new(why));
                let reason = TemplateRefusal {
                    name: name.into(),
                    title: None,
                    why,
                }
                .reason_on_a_device(UiLanguage::English);
                return json!({ "screen": size, "message": reason.message });
            }
        };
        let mut panel = reference_panel("one-button", &one_button());
        panel.show_in(fit, Some(name), &package).unwrap();
        panel.set_upright_bar(bar);
        json!({
            "screen": size,
            "scale": fit.scale,
            "view": panel.render(),
            "images": panel.template_images(),
        })
    };
    let bottom = UprightBar::Bottom;
    let fits = json!({
        "fullSize": on("small", (640, 360), bottom),
        "at80": on("wide", (412, 900), bottom),
        "at75": on("wide", (384, 854), bottom),
        "barOnTop": on("small", (360, 800), UprightBar::Top),
        "doesNotFit": on("wide", (360, 800), bottom),
    });
    let text = serde_json::to_string_pretty(&fits).unwrap();
    vec![(DEVICE_FITS.to_string(), format!("{text}\n"))]
}

/// The template a panel opens with before a device has its own.
fn one_button() -> TemplatePackage {
    let path = at("tests/fixtures/templates/one-button.yaml");
    TemplatePackage::single_file(std::fs::read_to_string(path).unwrap())
}

/// The built-in `name` with its fixture, in the window and with every launcher shown, but for its
/// moving pictures.
fn built_in_fixture(name: &str, file: &str) -> Vec<(String, String)> {
    let package = reference_package(&TemplateDir::new(at("bundled-templates")), name);
    let mut panel = reference_panel(name, &package);
    panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
    let fixture = without_moving_pictures(name, &package, &panel);
    let text = serde_json::to_string_pretty(&fixture).unwrap();
    vec![(file.to_string(), format!("{text}\n"))]
}

fn desktop_fixture() -> Vec<(String, String)> {
    built_in_fixture("desktop/", DESKTOP_FIXTURE)
}

fn contraband_fixture() -> Vec<(String, String)> {
    built_in_fixture("contraband/", CONTRABAND_FIXTURE)
}

/// Every page of `package` as the panel draws it in `language`: the root's, then each folder's.
fn every_view(name: &str, package: &TemplatePackage, language: &LanguageTag) -> Vec<RenderView> {
    let open = || {
        let mut panel = reference_panel(name, package);
        panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
        panel.set_languages(vec![language.clone()], None);
        panel
    };
    let folders: Vec<String> = open()
        .loaded_template()
        .folders()
        .iter()
        .map(|folder| folder.id().as_str().to_string())
        .collect();
    let mut views = Vec::new();
    for folder in std::iter::once(None).chain(folders.into_iter().map(Some)) {
        let mut panel = open();
        let mut seen = match folder {
            None => panel.render(),
            Some(folder) => panel
                .answer_navigate(&NavIntentDto::OpenFolder { folder })
                .unwrap_or_else(|e| panic!("{name}: a folder does not open: {e}")),
        };
        for next in 1..=seen.view.location.page_count {
            views.push(seen);
            if next == views[views.len() - 1].view.location.page_count {
                break;
            }
            seen = panel
                .answer_navigate(&NavIntentDto::NextPage)
                .unwrap_or_else(|e| panic!("{name}: a swipe: {e}"));
            assert_eq!(seen.view.location.page_index, next, "{name}");
        }
    }
    views
}

/// What each of `buttons` says, by its id: its label and its second line, if any, and then those
/// of each state that has its own, as `template`, in the language of the buttons, has them.
fn said(template: &Template, buttons: &[ComponentDto]) -> Value {
    let lines = |label: &Option<String>, sublabel: &Option<String>| {
        // A reading that has not come yet, as the panel draws it.
        let line = |text: &String| text.replace("{value}", "\u{2013}");
        Value::from(
            [label, sublabel]
                .into_iter()
                .flatten()
                .map(line)
                .collect::<Vec<_>>(),
        )
    };
    let said = buttons.iter().map(|button| {
        let component = template
            .find_component(&ComponentId::new(&button.id))
            .expect("a button on screen is one of the template");
        let states = component.show.iter().flat_map(|show| &show.faces);
        let states = states
            .filter(|face| face.label.is_some() || face.sublabel.is_some())
            .map(|face| {
                lines(
                    &face.label.clone().or_else(|| button.label.clone()),
                    &face.sublabel.clone().or_else(|| button.sublabel.clone()),
                )
            });
        let all: Vec<Value> = std::iter::once(lines(&button.label, &button.sublabel))
            .chain(states)
            .collect();
        (button.id.clone(), Value::from(all))
    });
    Value::Object(said.collect())
}

/// `value` with its objects open down to `depth`, one entry per line, and the rest on one line.
fn outline(value: &Value, depth: usize, indent: usize) -> String {
    match value {
        Value::Object(entries) if depth > 0 && !entries.is_empty() => {
            let space = " ".repeat(indent + 2);
            let entries: Vec<String> = entries
                .iter()
                .map(|(key, value)| {
                    let value = outline(value, depth - 1, indent + 2);
                    format!("{space}{}: {value}", Value::from(key.as_str()))
                })
                .collect();
            format!("{{\n{}\n{}}}", entries.join(",\n"), " ".repeat(indent))
        }
        other => inline(other),
    }
}

fn bundled_in_languages() -> Vec<(String, String)> {
    // With the one embedded in Plinth, which it opens if the others are not there.
    in_languages(
        &["bundled-templates", "templates"],
        |_| true,
        BUNDLED_IN_LANGUAGES,
    )
}

fn reference_in_languages() -> Vec<(String, String)> {
    let shown = |name: &str| name.starts_with("theme-") || [NIEBLA, CONTRABAND_DEV].contains(&name);
    in_languages(&["tests/reference"], shown, REFERENCE_IN_LANGUAGES)
}

/// Every template of `folders` that `shown` lets through, with each of its pages once, in English,
/// and the texts of each of them in every language of Plinth, as the file `written`.
fn in_languages(
    folders: &[&str],
    shown: impl Fn(&str) -> bool,
    written: &str,
) -> Vec<(String, String)> {
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    let catalog = catalog();
    let default_theme = catalog
        .theme_names()
        .into_iter()
        .find(|name| name.as_str() == "default")
        .and_then(|name| catalog.resolve_with(name, vec![]).ok())
        .expect("the default theme resolves");
    let default_theme = vars_object(theme_vars(&default_theme));
    let mut templates = Map::new();
    let mut named = Vec::new();
    for folder in folders {
        let names = TemplateDir::new(at(folder)).list();
        let names = names.expect("the templates are readable");
        named.extend(names.into_iter().map(|name| (*folder, name)));
    }
    for (folder, name) in named.into_iter().filter(|(_, name)| shown(name)) {
        let dir = TemplateDir::new(at(folder));
        let package = reference_package(&dir, &name);
        let template = source
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} does not load: {e}"));
        // It is opened once for each folder in each language, and only what it says is looked at.
        let opened = stilled(&package, &template);
        let mut pages = Map::new();
        let mut sidebar = Value::Null;
        let mut theme = Value::Null;
        let mut texts = Map::new();
        for language in UiLanguage::ALL {
            let tag = language.language();
            let spoken = template.in_language(Some(&tag), None);
            let views = every_view(&name, &opened.package, &tag);
            let mut said_on = Map::new();
            for seen in &views {
                let location = &seen.view.location;
                let folder = location.trail.last().map(|crumb| crumb.name.clone());
                said_on.insert(
                    seen.view.key.clone(),
                    json!({
                        "folder": folder,
                        "name": location.page_name,
                        "buttons": said(&spoken, &seen.view.page.components),
                    }),
                );
                if language == UiLanguage::English {
                    pages.insert(seen.view.key.clone(), json!(seen.view.page));
                    sidebar = json!(seen.sidebar);
                    theme = json!(seen.theme);
                }
            }
            texts.insert(
                tag.to_string(),
                json!({
                    "language": views[0].language,
                    "sidebar": said(&spoken, &views[0].sidebar),
                    "pages": said_on,
                }),
            );
        }
        let mut entry = json!({ "pages": pages, "sidebar": sidebar, "texts": texts });
        // Only for a template that is not drawn with the default theme.
        if theme != default_theme {
            entry["theme"] = theme;
        }
        templates.insert(name, entry);
    }
    let text = outline(&Value::Object(templates), 5, 0);
    vec![(written.to_string(), format!("{text}\n"))]
}

/// The file `<name>.json` of the reference fixtures, with its contents.
fn reference_file(name: &str, fixture: &Value) -> (String, String) {
    let text = serde_json::to_string_pretty(fixture).unwrap();
    (
        format!("{REFERENCE_FIXTURES_DIR}/{name}.json"),
        format!("{text}\n"),
    )
}

// --- The first instants of animated SVGs ---

/// The animated SVGs of the UI's tests, by name: most of them, a red bar that crosses a blue
/// square in four seconds, over and over.
const ANIMATED_SVGS: [(&str, &str); 8] = [
    (
        "smil",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#2850c8"/><rect width="10" height="40" fill="#c82828"><animate attributeName="x" from="0" to="30" dur="4s" repeatCount="indefinite"/></rect></svg>"##,
    ),
    (
        "css",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><style>@keyframes cross{from{transform:translateX(0)}to{transform:translateX(30px)}}.bar{animation:cross 4s linear infinite}</style><rect width="40" height="40" fill="#2850c8"/><rect class="bar" width="10" height="40" fill="#c82828"/></svg>"##,
    ),
    // No size of its own and no ratio kept: it takes the shape of its key.
    (
        "stretched",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" preserveAspectRatio="none"><rect width="40" height="40" fill="#2850c8"/><circle cx="10" cy="20" r="10" fill="#c82828"><animate attributeName="cx" from="10" to="30" dur="4s" repeatCount="indefinite"/></circle></svg>"##,
    ),
    // Already a quarter of the way when it loads.
    (
        "negative-begin",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#2850c8"/><rect width="10" height="40" fill="#c82828"><animate attributeName="x" from="0" to="30" begin="-1s" dur="4s" repeatCount="indefinite"/></rect></svg>"##,
    ),
    // Not seen at its first instant: it fades in.
    (
        "fade-in",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#c82828"><animate attributeName="opacity" values="0;1" dur="1s" repeatCount="indefinite"/></rect></svg>"##,
    ),
    // Its bar takes its colour by position: one more element before it, and the other is painted.
    (
        "nth-child",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#2850c8"/><rect width="10" height="40"><animate attributeName="x" from="0" to="30" dur="4s" repeatCount="indefinite"/></rect><style>rect:nth-child(2){fill:#c82828}</style></svg>"##,
    ),
    // Its bar moves a little, and just before that ends it covers most of the square.
    (
        "chained",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#2850c8"/><rect width="10" height="40" fill="#c82828"><animate id="first" attributeName="x" from="0" to="5" dur="0.2s"/><animate attributeName="width" from="30" to="35" begin="first.end-0.1s" dur="4s" repeatCount="indefinite"/></rect></svg>"##,
    ),
    // As large as a panel, with a dozen shapes on the move: costly to paint.
    (
        "busy",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="760"><rect width="1200" height="760" fill="#2850c8"/><circle cx="100" cy="50" r="60" fill="#c82828"><animate attributeName="cx" from="100" to="1100" dur="3s" repeatCount="indefinite"/></circle><circle cx="150" cy="110" r="80" fill="#28c850"><animate attributeName="cx" from="150" to="1050" dur="4s" repeatCount="indefinite"/></circle><circle cx="200" cy="170" r="100" fill="#c8c828"><animate attributeName="cx" from="200" to="1000" dur="5s" repeatCount="indefinite"/></circle><circle cx="250" cy="230" r="60" fill="#c828c8"><animate attributeName="cx" from="250" to="950" dur="6s" repeatCount="indefinite"/></circle><circle cx="100" cy="290" r="80" fill="#c82828"><animate attributeName="cx" from="100" to="1100" dur="7s" repeatCount="indefinite"/></circle><circle cx="150" cy="350" r="100" fill="#28c850"><animate attributeName="cx" from="150" to="1050" dur="3s" repeatCount="indefinite"/></circle><circle cx="200" cy="410" r="60" fill="#c8c828"><animate attributeName="cx" from="200" to="1000" dur="4s" repeatCount="indefinite"/></circle><circle cx="250" cy="470" r="80" fill="#c828c8"><animate attributeName="cx" from="250" to="950" dur="5s" repeatCount="indefinite"/></circle><circle cx="100" cy="530" r="100" fill="#c82828"><animate attributeName="cx" from="100" to="1100" dur="6s" repeatCount="indefinite"/></circle><circle cx="150" cy="590" r="60" fill="#28c850"><animate attributeName="cx" from="150" to="1050" dur="7s" repeatCount="indefinite"/></circle><circle cx="200" cy="650" r="80" fill="#c8c828"><animate attributeName="cx" from="200" to="1000" dur="3s" repeatCount="indefinite"/></circle><circle cx="250" cy="710" r="100" fill="#c828c8"><animate attributeName="cx" from="250" to="950" dur="4s" repeatCount="indefinite"/></circle></svg>"##,
    ),
];

/// Each of `ANIMATED_SVGS` with what `first_instant_svg` makes of it, or itself if it makes none:
/// the UI's tests then see it move.
fn svg_stills() -> Vec<(String, String)> {
    let stills: Map<String, Value> = ANIMATED_SVGS
        .into_iter()
        .map(|(name, svg)| {
            let still = first_instant_svg(svg.as_bytes()).map_or_else(
                || svg.to_string(),
                |still| String::from_utf8(still).expect("a still SVG is UTF-8"),
            );
            (name.to_string(), json!({ "svg": svg, "still": still }))
        })
        .collect();
    let text = serde_json::to_string_pretty(&Value::Object(stills)).unwrap();
    vec![(SVG_STILLS.to_string(), format!("{text}\n"))]
}

// --- The words the pages share with the tray ---

/// The name a template that does not load has in the words of `HOST_TEXTS`.
const ANY_NAME: &str = "‹name›";

/// The words of the tray that the pages say too, by the key the pages have them under, in each
/// language.
fn host_texts() -> Vec<(String, String)> {
    let languages: Map<String, Value> = UiLanguage::ALL
        .into_iter()
        .map(|language| {
            let words = json!({
                "builtIn": language.say(&Label::BuiltIn),
                "myTemplates": language.say(&Label::MyTemplates),
                "none": language.say(&Label::NoTemplates),
                "invalid": language.say(&Label::Invalid { name: ANY_NAME }),
                "locked": language.say(&Label::LockedLine),
                "importProfile": language.say(&Label::ImportItem),
                "reloadTemplates": language.say(&Label::ReloadTemplates),
                "openTemplatesFolder": language.say(&Label::OpenTemplatesFolder),
            });
            (language.tag().to_string(), words)
        })
        .collect();
    let text = serde_json::to_string_pretty(&Value::Object(languages)).unwrap();
    vec![(HOST_TEXTS.to_string(), format!("{text}\n"))]
}

// --- How each language writes a number ---

/// The languages compared with the UI's: the ten of Plinth, others a template may have, and the
/// regions that do not write as their language does, each beside some that do.
const COMPARED: &[&str] = &[
    "en", "en-GB", "en-US", "es", "es-419", "es-AR", "es-CL", "es-CO", "es-CU", "es-DO", "es-ES",
    "es-GT", "es-HN", "es-MX", "es-NI", "es-PA", "es-PE", "es-PR", "es-SV", "es-US", "es-UY",
    "es-VE", "pt", "pt-BR", "pt-PT", "fr", "fr-BE", "fr-CA", "fr-CH", "fr-FR", "de", "de-AT",
    "de-CH", "de-DE", "de-LI", "pl", "pl-PL", "ru", "ru-RU", "zh", "zh-Hans", "zh-Hant", "zh-TW",
    "ja", "ja-JP", "ko", "ko-KR", "it", "it-CH", "it-IT", "nl", "nl-BE", "ca", "eu", "gl", "sv",
    "nb", "no", "da", "fi", "is", "cs", "sk", "sl", "hu", "ro", "bg", "hr", "sr", "sr-Latn", "bs",
    "mk", "sq", "uk", "be", "tr", "el", "et", "lv", "lt", "ka", "hy", "az", "kk", "vi", "id", "he",
    "th", "hi", "ms", "fil",
];

/// Some of what is said of a draft, by a name of its own, in each language: the UI measures that
/// there is room for it.
fn editor_says() -> Vec<(String, String)> {
    let too_slow = TemplateInvalid {
        at: Location::Component(ComponentId::new("map")),
        code: InvalidCode::SequenceTooSlow {
            ms: 3870,
            max: 3000,
        },
    };
    let does_not_fit = InvalidCode::ThemeDoesNotFit {
        area: FitArea::SidebarWidth,
        needed: 44,
        available: 43,
    };
    let by_hand = |why| EditError::WidgetByHand {
        file: "widgets/performance-meter/widget.yaml".into(),
        why,
    };
    let edits = [
        ("tooSlow", EditError::Template(too_slow.into())),
        ("noName", EditError::NoName("button_1".into())),
        ("noFolderName", EditError::NoFolderName("folder_1".into())),
        ("noWayIn", EditError::NoWayIn("Raid".into())),
        ("changed", EditError::Changed),
        (
            "widgetChanged",
            EditError::WidgetChanged("widgets/performance-meter/widget.yaml".into()),
        ),
        (
            "halfSaved",
            EditError::HalfSaved {
                file: "widgets/performance-meter/widget.yaml".into(),
                why: "Access is denied. (os error 5)".into(),
            },
        ),
        ("notReadByHand", by_hand(ByHand::NotRead)),
        ("notYamlByHand", by_hand(ByHand::NotYaml)),
        ("tooLargeByHand", by_hand(ByHand::TooLarge)),
        ("unknownVersionByHand", by_hand(ByHand::UnknownVersion)),
        ("wrongKindByHand", by_hand(ByHand::WrongKind)),
        ("shortcutsByHand", by_hand(ByHand::Shortcuts)),
        ("tooMuchByHand", by_hand(ByHand::TooMuch)),
        ("originalGone", EditError::OriginalGone),
        (
            "doesNotFit",
            EditError::DoesNotFit(Box::new(does_not_fit.into())),
        ),
    ];
    let not_written = StoreError {
        file: "applications.json",
        problem: StoreProblem::NotWritten("Access is denied. (os error 5)".into()),
    };
    let languages: Map<String, Value> = UiLanguage::ALL
        .into_iter()
        .map(|language| {
            let said = |failure: Failure| Value::from(language.reason(&failure).message);
            let name = "editor";
            let mut words: Map<String, Value> = edits
                .iter()
                .map(|(key, error)| (key.to_string(), said(Failure::Edit { name, error })))
                .collect();
            words.insert("notWritten".into(), said(Failure::Store(&not_written)));
            (language.tag().to_string(), Value::Object(words))
        })
        .collect();
    let text = serde_json::to_string_pretty(&Value::Object(languages)).unwrap();
    vec![(EDITOR_SAYS.to_string(), format!("{text}\n"))]
}

fn editor() -> Vec<(String, String)> {
    let folder = at("tests/fixtures/templates");
    let folders = TemplateFolders {
        builtin: TemplateDir::new(folder.clone()),
        user: TemplateDir::new(folder),
    };
    let key = "editor.yaml";
    let mut panel = Panel::new(
        &folders.read(key).unwrap(),
        StaticKeybindProvider::none(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::default(),
        PANEL_SIZE,
    )
    .unwrap()
    .named(Some(key.into()));
    // Those of Plinth, on a computer without the last one that is not a web page.
    let missing = LaunchTarget::parse("razer-synapse:").unwrap();
    panel.set_launchers(Arc::new(TableLaunchers::new(
        default_launchers(),
        Box::new(|_, _| Ok(())),
        Box::new(move |target| *target != missing),
    )));
    let all = OpenedTemplates::default();
    let opened = open_on(&folders, &Mutex::new(panel), &all, UiLanguage::English).unwrap();
    let text = serde_json::to_string_pretty(&opened).unwrap();
    vec![(EDITOR.to_string(), format!("{text}\n"))]
}

/// Buttons of every shape that changes what their gestures take: what each one writes after its place.
const SHAPES: [&str; 35] = [
    r#"keys: "m""#,
    r#"keys: "m", icon: "lucide:map""#,
    r#"keys: "m", long_press: { keys: "n" }"#,
    r#"keys: "m", double_tap: { keys: "n" }"#,
    r#"keys: "m", long_press: { keys: "n" }, double_tap: { keys: "p" }"#,
    r#"keys: "m", long_press: { hold: "w" }"#,
    r#"keys: "m", double_tap: { loop: { keys: "f", every_ms: 500 } }"#,
    r#"steps: [{ keys: "m" }, { wait_ms: 50 }, { keys: "n" }]"#,
    r#"hold: "w""#,
    r#"loop: { keys: "f", every_ms: 500 }"#,
    r#"repeat: { keys: "z", every_ms: 120 }"#,
    r#"action: "app.next_page""#,
    r#"action: "app.toggle_lock""#,
    r#"action: "app.toggle_mouse_guard""#,
    r#"action: "app.quit""#,
    r#"show: { source: system.cpu }"#,
    r#"keys: "m", show: { source: system.cpu }"#,
    r#"keys: "m", show: { source: self.toggle, states: [{ value: on, label: "On" }] }"#,
    r#"keys: "m", show: { source: system.cpu, states: [{ when: { above: 80 }, keys: "n" }] }"#,
    r#"show: { source: system.cpu, states: [{ when: { above: 80 }, label: "Hot" }] }"#,
    // The lock and the mouse, with how they are while they are on, off, or both; and what may be one of them.
    r#"action: "app.toggle_lock", show: { source: self.toggle, states: [{ value: on, label: "On" }] }"#,
    r#"action: "app.toggle_lock", show: { source: self.toggle }"#,
    r#"action: "app.toggle_mouse_guard", show: { source: self.toggle, states: [{ value: off, label: "Off" }] }"#,
    r#"action: "app.toggle_mouse_guard", show: { source: self.toggle, states: [{ value: on, tone: info }, { value: off, label: "Off" }] }"#,
    r#"keys: "m", show: { source: self.toggle, states: [{ value: on, keys: "n" }, { value: off, label: "Off" }] }"#,
    r#"keys: "m", long_press: { keys: "n" }, show: { source: self.toggle, states: [{ value: on, label: "On" }] }"#,
    // One with a widget, which needs no tap for the rest and takes any.
    r#"widget: { name: performance-meter }"#,
    r#"keys: "m", widget: { name: performance-meter }"#,
    r#"keys: "m", long_press: { keys: "n" }, widget: { name: performance-meter }"#,
    r#"long_press: { keys: "n" }, widget: { name: performance-meter }"#,
    r#"double_tap: { hold: "n" }, widget: { name: performance-meter }"#,
    r#"hold: "m", widget: { name: performance-meter }"#,
    r#"repeat: { keys: "m", every_ms: 500 }, widget: { name: performance-meter }"#,
    r#"action: "app.toggle_lock", widget: { name: performance-meter }"#,
    r#"action: "app.quit", widget: { name: performance-meter }"#,
];

/// `doc` with what `gesture` of the state `face` of the button `it` does written as `action` is in a
/// button, or without it for `None`. It is put here by hand: what is asked is whether it loads, and
/// not whether the editor writes it.
fn with_state(
    doc: &Value,
    face: usize,
    gesture: EditGesture,
    action: Option<&Map<String, Value>>,
) -> TemplatePackage {
    let mut doc = doc.clone();
    let state = &mut doc["pages"][0]["components"][0]["show"]["states"][face];
    let state = state.as_object_mut().unwrap();
    let apart = match gesture {
        EditGesture::Tap => None,
        EditGesture::LongPress => Some("long_press"),
        EditGesture::DoubleTap => Some("double_tap"),
    };
    match (apart, action) {
        (None, action) => {
            state.retain(|field, _| !DOES.contains(&field.as_str()));
            state.extend(action.cloned().unwrap_or_default());
        }
        (Some(field), Some(action)) => {
            state.insert(field.to_string(), Value::Object(action.clone()));
        }
        (Some(_), None) => {}
    }
    // What is JSON is YAML too.
    TemplatePackage::single_file(doc.to_string())
}

/// The fields that say what a gesture does.
const DOES: [&str; 6] = ["keys", "action", "steps", "hold", "loop", "repeat"];

/// Every kind of action the settings window can give to a gesture, and none.
fn offered() -> Vec<Option<EditAction>> {
    let key = |key: &str| vec![key.to_string()];
    let step = |keys| EditStep::Keys {
        keys,
        hold_ms: None,
    };
    let apps = [
        "app.next_page",
        "app.back",
        "app.home",
        "app.go_to_page:main",
        "app.open_folder:tools",
        "app.launch:discord",
        "app.switch_sidebar",
        "app.toggle_lock",
        "app.toggle_mouse_guard",
        "app.quit",
    ];
    let mut all = vec![
        None,
        Some(EditAction::Keys(key("x"))),
        Some(EditAction::Steps(vec![
            step(key("x")),
            EditStep::Wait(50),
            step(key("y")),
        ])),
        Some(EditAction::Hold("x".into())),
        Some(EditAction::Repeat {
            keys: key("x"),
            every_ms: 500,
        }),
        Some(EditAction::Loop {
            steps: vec![step(key("x"))],
            as_keys: true,
            every_ms: 500,
        }),
    ];
    let goes = || vec![step(key("x")), EditStep::App("app.next_page".into())];
    all.push(Some(EditAction::Steps(goes())));
    all.push(Some(EditAction::Loop {
        steps: goes(),
        as_keys: false,
        every_ms: 1500,
    }));
    all.extend(apps.map(|app| Some(EditAction::App(app.into()))));
    all
}

/// A template with the button `it`, written as `shape` after its place, and a folder to go to.
fn shaped(shape: &str) -> TemplatePackage {
    TemplatePackage::single_file(format!(
        r#"schema_version: "1"
metadata: {{ game: "Demo", version: "rules", author: "thenullstackdeveloper" }}
pages:
  - id: main
    components:
      - {{ id: it, position: {{ row: 0, col: 0 }}, label: "It", {shape} }}
      - {{ id: tools, position: {{ row: 0, col: 1 }}, label: "Tools", action: "app.open_folder:tools" }}
folders:
  - id: tools
    pages:
      - id: first
        components:
          - {{ id: back, position: {{ row: 0, col: 0 }}, label: "Back", action: "app.back" }}
sidebar: {{ default_side: right, components: [] }}
"#
    ))
}

/// The same of each state of the buttons that have them. Taking away a gesture they do not have is not asked.
fn state_rules(source: &FsTemplateSource) -> Vec<Value> {
    let languages = EditLanguages::default();
    // How each action is written, as the tap of a button.
    let plain = shaped(SHAPES[0]);
    let Opened {
        template, revision, ..
    } = open(&plain, &languages).unwrap();
    let written: Vec<Option<Map<String, Value>>> = offered()
        .iter()
        .map(|action| {
            action.as_ref()?;
            let mut draft = template.clone();
            draft.buttons[0].tap.clone_from(action);
            let yaml = edited(&revision, &changes(&template, &draft), &languages).unwrap();
            let doc = plinth_infra::strict_yaml::from_str(&yaml).unwrap();
            let mut fields = doc["pages"][0]["components"][0]
                .as_object()
                .unwrap()
                .clone();
            fields.retain(|field, _| DOES.contains(&field.as_str()));
            Some(fields)
        })
        .collect();
    let mut rows = Vec::new();
    for shape in SHAPES {
        let package = shaped(shape);
        let doc = plinth_infra::strict_yaml::from_str(&package.yaml).unwrap();
        let template = open(&package, &languages).unwrap().template;
        let buttons = EditTemplateDto::from(template.clone()).buttons;
        for face in 0..template.buttons[0].faces.len() {
            for (gesture, name) in [
                (EditGesture::Tap, "tap"),
                (EditGesture::LongPress, "longPress"),
                (EditGesture::DoubleTap, "doubleTap"),
            ] {
                for (action, written) in offered().into_iter().zip(&written) {
                    if action.is_none() && gesture != EditGesture::Tap {
                        continue;
                    }
                    let package = with_state(&doc, face, gesture, written.as_ref());
                    rows.push(json!({
                        "button": buttons[0],
                        "face": face,
                        "gesture": name,
                        "action": action.map(EditActionDto::from),
                        "taken": source.load_package(&package).is_ok(),
                    }));
                }
            }
        }
    }
    rows
}

/// Takes away how `now` is while it is on if it turned the lock or the mouse guard, as `was`, and no
/// longer does: the window does it with the change of its tap (`withTap` in `ui/src/buttonStates.ts`).
fn without_on(was: &EditButton, now: &mut EditButton) {
    let turns = |button: &EditButton| match &button.tap {
        Some(EditAction::App(action)) => {
            ["app.toggle_lock", "app.toggle_mouse_guard"].contains(&action.as_str())
        }
        _ => false,
    };
    if turns(was) && !turns(now) && now.widget.is_none() {
        now.shows = false;
        now.faces.clear();
    }
}

fn editor_rules() -> Vec<(String, String)> {
    let catalog = StaticKeybindProvider::none().catalog();
    let source = FsTemplateSource::new(catalog).unwrap();
    let languages = EditLanguages::default();
    let mut rows = Vec::new();
    for shape in SHAPES {
        let package = shaped(shape);
        source.load_package(&package).unwrap();
        let Opened {
            template, revision, ..
        } = open(&package, &languages).unwrap();
        let buttons = EditTemplateDto::from(template.clone()).buttons;
        let at = template.buttons.iter().position(|b| b.id == "it").unwrap();
        for gesture in EditGesture::ALL {
            for action in offered() {
                let mut draft = template.clone();
                let button = &mut draft.buttons[at];
                let (name, of) = match gesture {
                    EditGesture::Tap => ("tap", &mut button.tap),
                    EditGesture::LongPress => ("longPress", &mut button.long_press),
                    EditGesture::DoubleTap => ("doubleTap", &mut button.double_tap),
                };
                of.clone_from(&action);
                without_on(&template.buttons[at], button);
                let yaml = edited(&revision, &changes(&template, &draft), &languages).unwrap();
                rows.push(json!({
                    "button": buttons[at],
                    "face": null,
                    "gesture": name,
                    "action": action.map(EditActionDto::from),
                    "taken": source.load_package(&TemplatePackage::single_file(yaml)).is_ok(),
                }));
            }
        }
    }
    rows.extend(state_rules(&source));
    let lines: Vec<String> = rows.iter().map(|row| format!("  {row}")).collect();
    vec![(
        EDITOR_RULES.to_string(),
        format!("[\n{}\n]\n", lines.join(",\n")),
    )]
}

// --- What goes with a page ---

/// The templates whose pages and folders are taken away one by one, each with the language of who
/// has it opened: what a button does in the others is not what it shows.
const LEFT: [(&str, Option<&str>); 7] = [
    ("pages", None),
    ("folders", None),
    ("apart", Some("en")),
    ("apart", Some("es")),
    ("apart", Some("fr")),
    // Without English among its languages, who has it is given what is of nobody.
    ("apart-old", None),
    ("apart-old", Some("es")),
];

/// The fields of a button that say what a gesture does, by the name of the gesture in the UI.
const GESTURES: [(&str, Option<&str>); 3] = [
    ("longPress", Some("long_press")),
    ("doubleTap", Some("double_tap")),
    ("tap", None),
];

/// What a page that is left empty is given for a moment.
const FILLER: &str = "filler";

/// Every list of buttons of `doc`, that of the sidebar at the end.
fn lists_of(doc: &mut Value) -> Vec<&mut Vec<Value>> {
    let Value::Object(root) = doc else {
        panic!("a template is a map");
    };
    let (mut holders, mut sidebar): (Vec<&mut Value>, _) = (Vec::new(), None);
    for (key, value) in root.iter_mut() {
        match key.as_str() {
            "pages" => holders.extend(value.as_array_mut().unwrap()),
            "folders" => {
                for folder in value.as_array_mut().unwrap() {
                    holders.extend(folder["pages"].as_array_mut().unwrap());
                }
            }
            "sidebar" => sidebar = Some(value),
            _ => {}
        }
    }
    let lists = holders.into_iter().chain(sidebar);
    lists
        .map(|holder| holder["components"].as_array_mut().unwrap())
        .collect()
}

/// Takes `action` away from `gesture`, the part of a button that says what it does: true if there is
/// nothing left of it, in one of its languages at least. Of a macro go its steps, and the waits that
/// are its last ones then.
fn without_action(gesture: &mut Value, action: &str) -> bool {
    let languages = gesture.get_mut("languages").and_then(Value::as_object_mut);
    let mut is_empty = false;
    for (_, entry) in languages.into_iter().flatten() {
        is_empty |= without_action(entry, action);
    }
    match gesture.get("action") {
        Some(Value::Object(beside)) => is_empty |= beside.values().any(|one| one == action),
        one => is_empty |= one.is_some_and(|one| one == action),
    }
    match gesture.get_mut("steps") {
        Some(Value::Object(beside)) => {
            for steps in beside.values_mut() {
                is_empty |= without_step(steps, action);
            }
        }
        Some(steps) => is_empty |= without_step(steps, action),
        None => {}
    }
    is_empty
}

/// Takes `action` away from the `steps` of a macro: true if there is none left.
fn without_step(steps: &mut Value, action: &str) -> bool {
    let steps = steps.as_array_mut().unwrap();
    let before = steps.len();
    steps.retain(|step| step["action"] != action);
    if steps.len() == before {
        return false;
    }
    while steps
        .last()
        .is_some_and(|step| step.get("wait_ms").is_some())
    {
        steps.pop();
    }
    steps.is_empty()
}

/// Takes `action`, which Rust refuses, away from every button of `doc`: a gesture goes alone, and with
/// the tap goes the whole button, whose other gestures cannot be without it.
fn without_it(doc: &mut Value, action: &str) {
    for list in lists_of(doc) {
        list.retain_mut(|button| {
            for (_, field) in GESTURES {
                let Some(field) = field else {
                    return !without_action(button, action);
                };
                if button.get(field).is_some() && without_action(&mut button[field], action) {
                    button.as_object_mut().unwrap().remove(field);
                }
            }
            true
        });
    }
}

/// `doc`, which has lost a page or a folder, without what Rust refuses for it, one refusal after
/// another; and why it still refuses it when what is wrong is none of what leads there.
fn left_of(mut doc: Value, source: &FsTemplateSource) -> (Value, Option<&'static str>) {
    let mut why = None;
    loop {
        let package = TemplatePackage::single_file(doc.to_string());
        let error = match source.load_package(&package) {
            Ok(_) => break,
            Err(TemplateError::Invalid(error)) => error,
            // The schema does not let a page be empty: with something in it, the rest is seen.
            Err(error) => {
                why = Some("empty-page");
                let mut lists = lists_of(&mut doc);
                // The last one is the sidebar, which can be.
                lists.pop();
                let empty = lists.into_iter().find(|list| list.is_empty());
                let filler =
                    json!({ "id": FILLER, "position": { "row": 0, "col": 0 }, "keys": "a" });
                empty
                    .unwrap_or_else(|| panic!("nobody expected {error}"))
                    .push(filler);
                continue;
            }
        };
        // What fails in one language alone goes in all of them.
        let code = match &error.code {
            InvalidCode::InLanguage { code, .. } => code,
            code => code,
        };
        match code {
            InvalidCode::InvalidPageReference(id) => {
                without_it(&mut doc, &format!("app.go_to_page:{id}"));
            }
            InvalidCode::InvalidFolderReference(id) => {
                without_it(&mut doc, &format!("app.open_folder:{id}"));
            }
            InvalidCode::FolderUnreachable(id) => {
                without_folder(&mut doc, id.as_str());
            }
            InvalidCode::FolderWithoutExit(_) => {
                why = why.or(Some("no-way-out"));
                break;
            }
            other => panic!("nobody expected {other}"),
        }
    }
    for list in lists_of(&mut doc) {
        list.retain(|button| button["id"] != FILLER);
    }
    (doc, why)
}

fn without_folder(doc: &mut Value, id: &str) {
    let folders = doc["folders"].as_array_mut().unwrap();
    folders.retain(|folder| folder["id"] != id);
    if folders.is_empty() {
        doc.as_object_mut().unwrap().remove("folders");
    }
}

/// The buttons of `after` that are not as in `before`, though their page is still there, and what of
/// each has gone.
fn links_between(before: &EditTemplateDto, after: &EditTemplateDto) -> Vec<Value> {
    let mut links = Vec::new();
    for was in &before.buttons {
        let stays = match &was.place {
            PlaceDto::Sidebar => true,
            place => after.pages.iter().any(|page| page.place == *place),
        };
        if !stays {
            continue;
        }
        let mut say = |what: &str| links.push(json!({ "button": was.id, "what": what }));
        let Some(is) = after.buttons.iter().find(|button| button.id == was.id) else {
            say("all");
            continue;
        };
        let (before, after) = (was, is);
        for (what, gesture, was, is) in [
            ("tap", EditGestureDto::Tap, &was.tap, &is.tap),
            (
                "longPress",
                EditGestureDto::LongPress,
                &was.long_press,
                &is.long_press,
            ),
            (
                "doubleTap",
                EditGestureDto::DoubleTap,
                &was.double_tap,
                &is.double_tap,
            ),
        ] {
            // A step that goes in another language alone is told too.
            let apart = |button: &EditButtonDto| -> Vec<EditApartDto> {
                let its = button.apart.iter().filter(|one| one.gesture == gesture);
                its.cloned().collect()
            };
            match is {
                _ if was == is && apart(before) == apart(after) => {}
                Some(_) => say("step"),
                None => say(what),
            }
        }
    }
    links
}

fn leaving() -> Vec<(String, String)> {
    let catalog = StaticKeybindProvider::none().catalog();
    let source = FsTemplateSource::new(catalog).unwrap();
    let mut templates = Vec::new();
    for (name, language) in LEFT {
        let tag = language.map(|tag| LanguageTag::parse(tag).unwrap());
        let languages = EditLanguages {
            texts: tag.clone(),
            keys: tag,
        };
        let read = |doc: &Value| -> EditTemplateDto {
            let package = TemplatePackage::single_file(doc.to_string());
            open(&package, &languages).unwrap().template.into()
        };
        let yaml = at(&format!("tests/fixtures/templates/{name}.yaml"));
        let yaml = std::fs::read_to_string(yaml).unwrap();
        source
            .load_package(&TemplatePackage::single_file(&yaml))
            .unwrap();
        let doc = strict_yaml::from_str(&yaml).unwrap();
        let before = read(&doc);
        let mut cases = Vec::new();
        for page in &before.pages {
            let PlaceDto::Page { folder, page: id } = &page.place else {
                panic!("the sidebar is no page");
            };
            let mut doc = doc.clone();
            let deck = match folder {
                None => &mut doc["pages"],
                Some(folder) => {
                    let mut folders = doc["folders"].as_array_mut().unwrap().iter_mut();
                    &mut folders.find(|one| one["id"] == **folder).unwrap()["pages"]
                }
            };
            let deck = deck.as_array_mut().unwrap();
            deck.retain(|page| page["id"] != **id);
            let target = json!({ "page": page.place });
            if deck.is_empty() {
                let package = TemplatePackage::single_file(doc.to_string());
                assert!(source.load_package(&package).is_err(), "{id} is alone");
                let why =
                    json!({ "target": target, "refused": "only-page", "after": null, "links": [] });
                cases.push(why);
                continue;
            }
            cases.push(case_of(target, &before, left_of(doc, &source), &read));
        }
        for folder in &before.folders {
            let mut doc = doc.clone();
            without_folder(&mut doc, &folder.id);
            let target = json!({ "folder": folder.id });
            cases.push(case_of(target, &before, left_of(doc, &source), &read));
        }
        templates.push(
            json!({ "name": name, "language": language, "template": before, "cases": cases }),
        );
    }
    // A line for each case: there are many, and each is long.
    let lines: Vec<String> = templates
        .iter()
        .map(|one| {
            let cases = one["cases"].as_array().unwrap().iter();
            let cases: Vec<String> = cases.map(|case| format!("    {case}")).collect();
            format!(
                "  {{\"name\": {}, \"language\": {}, \"template\": {}, \"cases\": [\n{}\n  ]}}",
                one["name"],
                one["language"],
                one["template"],
                cases.join(",\n")
            )
        })
        .collect();
    vec![(
        LEAVING.to_string(),
        format!("[\n{}\n]\n", lines.join(",\n")),
    )]
}

fn case_of(
    target: Value,
    before: &EditTemplateDto,
    (doc, refused): (Value, Option<&str>),
    read: &dyn Fn(&Value) -> EditTemplateDto,
) -> Value {
    let mut after = read(&doc);
    // What goes changes no size: the draft keeps the one each page had.
    for page in &mut after.pages {
        let was = before.pages.iter().find(|was| was.place == page.place);
        page.clone_from(was.unwrap());
    }
    // Nor does the draft say anew, before it is read again, which languages the keys that are left are in.
    for button in &mut after.buttons {
        let was = before.buttons.iter().find(|was| was.id == button.id);
        let was = was.unwrap();
        button.keys_language.clone_from(&was.keys_language);
        button.changes_every_language = was.changes_every_language;
    }
    json!({
        "target": target,
        "refused": refused,
        "links": links_between(before, &after),
        "after": after,
    })
}

/// Macros with each kind of step alone, in twos and in a row, as a template writes their steps.
const MACROS: [&str; 22] = [
    r#"{ keys: "c" }"#,
    r#"{ keys: "shift+m" }"#,
    r#"{ keys: "ctrl+shift+m" }"#,
    r#"{ keys: ["c", "b"] }"#,
    r#"{ keys: ["shift+c", "b", "ctrl+1"] }"#,
    r#"{ keys: "m", hold_ms: 800 }"#,
    r#"{ keys: "shift+m", hold_ms: 800 }"#,
    r#"{ keys: "shift", hold_ms: 100 }"#,
    r#"{ action: "app.next_page" }"#,
    r#"{ keys: "c" }, { keys: "b" }"#,
    r#"{ keys: "c" }, { wait_ms: 200 }, { keys: "b" }"#,
    r#"{ wait_ms: 200 }, { keys: "b" }"#,
    r#"{ wait_ms: 200 }, { wait_ms: 300 }, { keys: "b" }"#,
    r#"{ keys: "c" }, { action: "app.next_page" }, { keys: "b" }"#,
    r#"{ action: "app.next_page" }, { keys: "b" }"#,
    r#"{ keys: "c" }, { wait_ms: 50 }, { action: "app.next_page" }, { keys: "b" }"#,
    r#"{ keys: "c" }, { action: "app.next_page" }, { wait_ms: 50 }, { keys: "b" }"#,
    r#"{ keys: "shift+m", hold_ms: 800 }, { wait_ms: 200 }, { keys: ["c", "b"] }, { action: "app.next_page" }"#,
    r#"{ keys: "alt+tab" }, { keys: "m", hold_ms: 1 }, { keys: "win+d" }"#,
    r#"{ keys: "1" }, { keys: "2" }, { keys: "3" }, { keys: "4" }, { keys: "5" }, { keys: "6" }, { keys: "7" }, { keys: "8" }"#,
    r#"{ wait_ms: 1000 }, { wait_ms: 1000 }, { wait_ms: 1000 }, { keys: "b" }"#,
    r#"{ keys: "m", hold_ms: 2999 }"#,
];

fn macro_times() -> Vec<(String, String)> {
    let source = FsTemplateSource::new(StaticKeybindProvider::none().catalog()).unwrap();
    let rows: Vec<String> = MACROS
        .iter()
        .map(|steps| {
            let package = TemplatePackage::single_file(format!(
                r#"schema_version: "1"
metadata: {{ game: "Demo", version: "macros", author: "thenullstackdeveloper" }}
pages:
  - id: main
    components:
      - {{ id: it, position: {{ row: 0, col: 0 }}, label: "It", steps: [{steps}] }}
sidebar: {{ default_side: right, components: [] }}
"#
            ));
            let loaded = source.load_package(&package).unwrap();
            let button = loaded.find_component(&ComponentId::new("it")).unwrap();
            let Some(Action::Sequence(sequence)) = &button.action else {
                panic!("not a macro: {steps}");
            };
            let ms = sequence.min_duration().as_millis();
            let opened = open(&package, &EditLanguages::default()).unwrap();
            let Some(EditAction::Steps(steps)) = &opened.template.buttons[0].tap else {
                panic!("not a macro to edit: {steps}");
            };
            let steps: Vec<EditStepDto> = steps.iter().cloned().map(EditStepDto::from).collect();
            format!(
                "  {}",
                json!({ "steps": steps, "ms": u64::try_from(ms).unwrap() })
            )
        })
        .collect();
    vec![(
        MACRO_TIMES.to_string(),
        format!("[\n{}\n]\n", rows.join(",\n")),
    )]
}

fn key_names() -> Vec<(String, String)> {
    let text = serde_json::to_string_pretty(KEY_NAMES).unwrap();
    vec![(KEYS.to_string(), format!("{text}\n"))]
}

fn decimal_marks() -> Vec<(String, String)> {
    let marks: Map<String, Value> = COMPARED
        .iter()
        .map(|tag| {
            let language = LanguageTag::parse(tag).unwrap();
            (tag.to_string(), json!(decimal_mark(&language)))
        })
        .collect();
    let text = serde_json::to_string_pretty(&Value::Object(marks)).unwrap();
    vec![(DECIMAL_MARKS.to_string(), format!("{text}\n"))]
}

// --- The generated parts of the schema ---

/// A JSON value on one line, in the schema's style: `{ "a": 1 }` and `["x", "y"]`.
fn inline(value: &Value) -> String {
    match value {
        Value::Object(entries) if entries.is_empty() => "{}".to_string(),
        Value::Object(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(key, value)| format!("{}: {}", Value::from(key.as_str()), inline(value)))
                .collect();
            format!("{{ {} }}", entries.join(", "))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(inline).collect();
            format!("[{}]", items.join(", "))
        }
        other => other.to_string(),
    }
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The one line in `lines[from..to]` that `matches`.
fn find_line(lines: &[String], from: usize, to: usize, matches: impl Fn(&str) -> bool) -> usize {
    let found: Vec<usize> = (from..to).filter(|&i| matches(&lines[i])).collect();
    match found[..] {
        [one] => one,
        _ => panic!("the schema must have one such line in {from}..{to}, found {found:?}"),
    }
}

/// The line that closes the object opened at `lines[open]`: the next `}` at the same indent.
fn block_end(lines: &[String], open: usize) -> usize {
    let indent = indent_of(&lines[open]);
    (open + 1..lines.len())
        .find(|&i| indent_of(&lines[i]) == indent && lines[i].trim_start().starts_with('}'))
        .unwrap_or_else(|| panic!("the object at line {open} of the schema is not closed"))
}

/// `"<key>": { "description": …, <value schema> }` for each key, one line each, the last
/// without a comma.
fn documented_keys(keys: &[(&str, Option<&str>)], value: &Value, indent: usize) -> Vec<String> {
    let value = value
        .as_object()
        .expect("a map's value schema is an object");
    keys.iter()
        .enumerate()
        .map(|(index, (key, description))| {
            let mut entry = Map::new();
            if let Some(description) = description {
                entry.insert("description".into(), Value::from(*description));
            }
            entry.extend(value.clone());
            let comma = if index + 1 < keys.len() { "," } else { "" };
            let key = Value::from(*key);
            format!(
                "{}{key}: {}{comma}",
                " ".repeat(indent),
                inline(&Value::Object(entry))
            )
        })
        .collect()
}

/// The token's `$description` in the tokens file.
fn description(tokens: &Value, path: &str) -> Option<String> {
    let pointer = format!("/{}/$description", path.replace('.', "/"));
    tokens
        .pointer(&pointer)
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// `current` with its generated parts written from the catalog.
fn generated_schema(catalog: &ThemeCatalog, current: &str) -> String {
    let parsed: Value = serde_json::from_str(current).expect("the schema is JSON");
    let tokens: Value = serde_json::from_str(TOKENS_SRC).expect("the tokens file is JSON");
    let themes: Vec<Value> = catalog
        .theme_names()
        .into_iter()
        .map(|name| Value::from(name.as_str()))
        .collect();
    let themes = inline(&Value::Array(themes));
    let tones = inline(&Value::Array(
        Tone::ALL.map(|tone| Value::from(tone.as_str())).to_vec(),
    ));
    let mut lines: Vec<String> = current.lines().map(str::to_string).collect();

    // `theme`: its names, as text and as `base`, and the keys a template may write.
    let theme = find_line(&lines, 0, lines.len(), |l| l == "    \"theme\": {");
    let end = block_end(&lines, theme);
    let then = find_line(&lines, theme, end, |l| l.starts_with("      \"then\": "));
    lines[then] = format!("      \"then\": {{ \"enum\": {themes} }},");
    let properties = find_line(&lines, theme, end, |l| l == "      \"properties\": {");
    let properties_end = block_end(&lines, properties);
    let themeable: Vec<(String, Option<String>)> = catalog
        .specs()
        .iter()
        .filter(|spec| spec.themeable)
        .map(|spec| {
            (
                spec.path.to_string(),
                description(&tokens, spec.path.as_str()),
            )
        })
        .collect();
    let themeable: Vec<(&str, Option<&str>)> = themeable
        .iter()
        .map(|(key, text)| (key.as_str(), text.as_deref()))
        .collect();
    let mut block = vec![
        "      \"properties\": {".to_string(),
        "        \"base\": {".to_string(),
        format!("          \"enum\": {themes},"),
        "          \"description\": \"The theme of the catalog the overrides go over: 'default' when absent.\"".to_string(),
        "        },".to_string(),
    ];
    block.extend(documented_keys(
        &themeable,
        &parsed["properties"]["theme"]["additionalProperties"],
        8,
    ));
    block.push(lines[properties_end].clone());
    lines.splice(properties..=properties_end, block);

    // `style`: the keys a button may write.
    let style = find_line(&lines, 0, lines.len(), |l| l == "        \"style\": {");
    let end = block_end(&lines, style);
    let keys: Vec<(String, Option<String>)> = STYLE_TOKENS
        .iter()
        .map(|key| (key.to_string(), description(&tokens, key)))
        .collect();
    let keys: Vec<(&str, Option<&str>)> = keys
        .iter()
        .map(|(key, text)| (key.as_str(), text.as_deref()))
        .collect();
    let mut block = vec!["          \"properties\": {".to_string()];
    block.extend(documented_keys(
        &keys,
        &parsed["$defs"]["component"]["properties"]["style"]["additionalProperties"],
        12,
    ));
    block.push("          },".to_string());
    let existing = (style..end).find(|&i| lines[i] == "          \"properties\": {");
    match existing {
        Some(open) => {
            let close = block_end(&lines, open);
            lines.splice(open..=close, block);
        }
        None => {
            let before = find_line(&lines, style, end, |l| {
                l == "          \"additionalProperties\": {"
            });
            lines.splice(before..before, block);
        }
    }

    // `tone`: its names.
    let tone = find_line(&lines, 0, lines.len(), |l| l == "        \"tone\": {");
    let end = block_end(&lines, tone);
    let names = find_line(&lines, tone, end, |l| l.starts_with("          \"enum\": "));
    lines[names] = format!("          \"enum\": {tones},");

    let mut text = lines.join("\n");
    text.push('\n');
    serde_json::from_str::<Value>(&text).expect("the generated schema is JSON");
    text
}

/// A set of generated files, each its path relative to this crate and its contents.
type GeneratedFiles = fn() -> Vec<(String, String)>;

/// The files written from the catalog, by their path relative to this crate, with their contents.
fn catalog_files() -> Vec<(String, String)> {
    let catalog = catalog();
    let mut files = theme_fixtures(&catalog);
    let schema = std::fs::read_to_string(at(SCHEMA)).expect("the schema is readable");
    files.push((SCHEMA.to_string(), generated_schema(&catalog, &schema)));
    files
}

#[test]
fn generated_files_are_up_to_date() {
    let mut stale = Vec::new();
    // The reference fixtures go last: their templates load with the schema the build embeds, so
    // with a new theme the update writes the schema first and only a second run, built with it,
    // writes what its template draws.
    let groups: [GeneratedFiles; 18] = [
        catalog_files,
        svg_stills,
        host_texts,
        decimal_marks,
        editor,
        editor_rules,
        editor_says,
        leaving,
        macro_times,
        key_names,
        reference_fixtures,
        niebla_fixture,
        contraband_dev_fixture,
        desktop_fixture,
        contraband_fixture,
        device_fits,
        bundled_in_languages,
        reference_in_languages,
    ];
    for group in groups {
        for (path, expected) in group() {
            let file = at(&path);
            if updating() {
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(&file, &expected).unwrap();
                continue;
            }
            if std::fs::read_to_string(&file).ok().as_deref() != Some(expected.as_str()) {
                stale.push(path);
            }
        }
    }
    assert!(stale.is_empty(), "out of date: {stale:?}; {UPDATE_HINT}");
}

/// The two animated pictures of `niebla`, over five megabytes, are in the repository once: its
/// fixture names their files instead of holding them, and keeps the still PNG of each.
#[test]
fn the_moving_pictures_of_niebla_are_not_copied() {
    if updating() {
        // `generated_files_are_up_to_date` may be writing it.
        return;
    }
    let path = format!("{REFERENCE_FIXTURES_DIR}/niebla.json");
    let text = std::fs::read_to_string(at(&path))
        .unwrap_or_else(|e| panic!("{path} cannot be read: {e}; {UPDATE_HINT}"));
    let fixture: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        fixture["files"],
        json!({ "t1i0": "images/mist.webp", "t1i1": "images/bonfire.webp" })
    );

    let images = fixture["images"].as_object().expect("no `images`");
    for id in ["t1i0", "t1i1"] {
        assert!(!images.contains_key(id), "`{id}` is copied in {path}");
        let still = images
            .get(&format!("{id}-still"))
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("no still image of `{id}`"));
        assert!(
            still.starts_with("data:image/png;base64,"),
            "the still image of `{id}` is not a PNG"
        );
    }
    let copied: Vec<&String> = images
        .iter()
        .filter(|(_, uri)| uri.as_str().unwrap().starts_with("data:image/webp"))
        .map(|(id, _)| id)
        .collect();
    assert!(copied.is_empty(), "WebPs copied in {path}: {copied:?}");
    assert!(text.len() < 1_500_000, "{path} weighs {} bytes", text.len());
}

/// The fixture of a built-in template, in `path`, has the moving pictures `names` of its folder in
/// `files` and not in `images`, where each has only its still PNG, and weighs less than `under`.
/// `shown` says which of them are on the page it opens on, by the button each is on; `None` is
/// behind the panel.
fn moving_pictures_are_not_copied(
    path: &str,
    names: &[&str],
    shown: &[(Option<&str>, &str)],
    under: usize,
) {
    let text = std::fs::read_to_string(at(path))
        .unwrap_or_else(|e| panic!("{path} cannot be read: {e}; {UPDATE_HINT}"));
    let fixture: Value = serde_json::from_str(&text).unwrap();
    let files: BTreeMap<String, String> = serde_json::from_value(fixture["files"].clone()).unwrap();
    let file_of = |name: &str| format!("images/{name}.webp");

    let mut named: Vec<&String> = files.values().collect();
    named.sort();
    let mut expected: Vec<String> = names.iter().map(|name| file_of(name)).collect();
    expected.sort();
    assert_eq!(named, expected.iter().collect::<Vec<_>>(), "{path}");

    let view = &fixture["view"];
    let keys = view["view"]["page"]["components"].as_array().unwrap();
    for (button, name) in shown {
        let id = match button {
            None => &view["panelBackgroundId"],
            Some(button) => {
                let key = keys.iter().find(|key| key["id"] == **button);
                &key.unwrap_or_else(|| panic!("no key `{button}`"))["imageId"]
            }
        };
        let id = id.as_str().unwrap_or_else(|| panic!("no {name}"));
        assert_eq!(files.get(id), Some(&file_of(name)), "{path}: {id}");
    }

    let images = fixture["images"].as_object().expect("no `images`");
    for (id, file) in &files {
        assert!(!images.contains_key(id), "{file} is copied");
        let still = images
            .get(&format!("{id}-still"))
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("no still image of {file}"));
        assert!(
            still.starts_with("data:image/png;base64,"),
            "the still image of {file} is not a PNG"
        );
    }
    assert!(text.len() < under, "{path} weighs {} bytes", text.len());
}

/// The five moving pictures of the built-in `desktop/`, over two megabytes, are in the repository
/// once, as those of `niebla`: the one behind the panel and those of four of its folders.
#[test]
fn the_moving_pictures_of_the_desktop_are_not_copied() {
    if updating() {
        // `generated_files_are_up_to_date` may be writing it.
        return;
    }
    moving_pictures_are_not_copied(
        DESKTOP_FIXTURE,
        &["cabin", "scope", "games", "windows", "media"],
        &[
            (None, "cabin"),
            (Some("open_browser"), "scope"),
            (Some("open_games"), "games"),
            (Some("open_windows"), "windows"),
            (Some("open_media"), "media"),
        ],
        // The PNGs of five drawings and the pictures that never move: far less than one that does.
        2_500_000,
    );
}

/// The same of the six of the built-in `contraband/`, over four megabytes: the one behind the panel,
/// those of three of its folders, and the two that are only inside one.
#[test]
fn the_moving_pictures_of_contraband_are_not_copied() {
    if updating() {
        // `generated_files_are_up_to_date` may be writing it.
        return;
    }
    moving_pictures_are_not_copied(
        CONTRABAND_FIXTURE,
        &[
            "city",
            "planet",
            "case",
            "case-tall",
            "stereo",
            "stereo-tall",
        ],
        &[
            (None, "city"),
            (Some("open_browser"), "planet"),
            (Some("open_apps"), "case"),
            (Some("open_media"), "stereo"),
        ],
        // The city alone is over four, as text.
        3_000_000,
    );
}

/// The same of the four of Contraband for developers, which is not installed: the roof, behind the
/// panel, and those of three of its folders. That of the spaces is still, and its fixture has it.
#[test]
fn the_moving_pictures_of_contraband_dev_are_not_copied() {
    if updating() {
        // `generated_files_are_up_to_date` may be writing it.
        return;
    }
    moving_pictures_are_not_copied(
        &format!("{REFERENCE_FIXTURES_DIR}/contraband-dev.json"),
        &["roof", "agents", "tabs", "panes"],
        &[
            (None, "roof"),
            (Some("open_agents"), "agents"),
            (Some("open_tabs"), "tabs"),
            (Some("open_panes"), "panes"),
        ],
        // As that of Contraband: the roof alone would be over it, as text.
        3_000_000,
    );
}

// --- The public names ---

/// The public names now, one per line as the snapshot writes them: `theme <name>`,
/// `tone <name>` and `token <path>` for each token a template may change.
fn public_names(catalog: &ThemeCatalog) -> Vec<String> {
    let themes = catalog
        .theme_names()
        .into_iter()
        .map(|name| format!("theme {name}"));
    let tones = Tone::ALL.into_iter().map(|tone| format!("tone {tone}"));
    let tokens = catalog
        .specs()
        .iter()
        .filter(|spec| spec.themeable)
        .map(|spec| format!("token {}", spec.path));
    themes.chain(tones).chain(tokens).collect()
}

const PUBLIC_NAMES_HEADER: &str = "\
# The public names of the template format: its themes, its tones and the tokens a template may
# change. None leaves this list, and a token here stays one a template may change; a new name is
# added in the same change (PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated).
";

/// What `catalog` lacks of `snapshot`: each name gone, or a token no longer one a template may
/// change, said so.
fn lost_names(catalog: &ThemeCatalog, snapshot: &[String]) -> Vec<String> {
    let now: BTreeSet<String> = public_names(catalog).into_iter().collect();
    snapshot
        .iter()
        .filter(|name| !now.contains(*name))
        .map(|name| match name.strip_prefix("token ") {
            Some(path) if catalog.spec(path).is_some() => {
                format!("`{name}` is no longer one a template may change")
            }
            _ => format!("`{name}` is gone"),
        })
        .collect()
}

#[test]
fn no_public_name_disappears() {
    let catalog = catalog();
    let text = std::fs::read_to_string(at(PUBLIC_NAMES)).unwrap_or_default();
    let snapshot: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect();
    let lost = lost_names(&catalog, &snapshot);
    assert!(lost.is_empty(), "public names must stay: {lost:#?}");

    let now = public_names(&catalog);
    if updating() {
        std::fs::write(
            at(PUBLIC_NAMES),
            format!("{PUBLIC_NAMES_HEADER}{}\n", now.join("\n")),
        )
        .unwrap();
        return;
    }
    let new: Vec<&String> = now.iter().filter(|name| !snapshot.contains(name)).collect();
    assert!(
        new.is_empty(),
        "new public names, not in {PUBLIC_NAMES}: {new:?}; {UPDATE_HINT}"
    );
}
