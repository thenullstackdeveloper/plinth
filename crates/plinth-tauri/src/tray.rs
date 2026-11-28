//! The system tray icon. Its `Templates` submenu picks the template the panel
//! shows, and its `Quit` always closes the panel: it is the way out that
//! never depends on the panel window or on the lock.

use std::sync::Mutex;

use plinth_application::{Clock, ConfigStore, GameKeybindProvider, InputSender};
use plinth_infra::template_dir::TemplateDir;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::{AppPanel, TemplateErrorPayload, PANEL_CHANGED_EVENT, TEMPLATE_ERROR_EVENT};
use crate::panel::Panel;
use crate::templates::check_with_wow_catalog;

/// Id of the tray menu's quit item.
pub const TRAY_QUIT_ID: &str = "quit";

/// Prefix of a template item's id; the rest is the template's name in the
/// folder (`x.yaml` or `x/`).
pub const TEMPLATE_ID_PREFIX: &str = "template:";

/// One template in the `Templates` submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateMenuEntry {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub checked: bool,
}

/// A template's label in the menu: its name in the folder without `.yaml`.
fn template_label(name: &str) -> &str {
    name.strip_suffix(".yaml").unwrap_or(name)
}

/// The submenu entries for the templates in the folder. `name_loads` gets a
/// file name and says whether that template reads and loads; one that does
/// not is marked `(invalid)` but stays enabled, so picking it shows why on
/// the panel. The active one is checked.
pub fn template_menu_entries(
    names: &[String],
    name_loads: impl Fn(&str) -> bool,
    active: Option<&str>,
) -> Vec<TemplateMenuEntry> {
    names
        .iter()
        .map(|name| {
            let loads = name_loads(name);
            let stem = template_label(name);
            TemplateMenuEntry {
                id: format!("{TEMPLATE_ID_PREFIX}{name}"),
                label: if loads {
                    stem.to_string()
                } else {
                    format!("{stem} (invalid)")
                },
                enabled: true,
                checked: active == Some(name.as_str()),
            }
        })
        .collect()
}

/// The template file name a menu id points to, if it is a template item.
pub fn template_name_from_menu_id(id: &str) -> Option<&str> {
    id.strip_prefix(TEMPLATE_ID_PREFIX)
}

pub fn build_tray<R: Runtime, M: Manager<R>>(
    manager: &M,
    entries: &[TemplateMenuEntry],
) -> tauri::Result<TrayIcon<R>> {
    let items = entries
        .iter()
        .map(|entry| {
            CheckMenuItem::with_id(
                manager,
                entry.id.as_str(),
                entry.label.as_str(),
                entry.enabled,
                entry.checked,
                None::<&str>,
            )
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let item_refs: Vec<&dyn tauri::menu::IsMenuItem<R>> = items
        .iter()
        .map(|item| item as &dyn tauri::menu::IsMenuItem<R>)
        .collect();
    let templates =
        Submenu::with_id_and_items(manager, "templates", "Templates", true, &item_refs)?;
    let quit = MenuItem::with_id(manager, TRAY_QUIT_ID, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(manager, &[&templates, &quit])?;

    let mut builder = TrayIconBuilder::new().tooltip("Plinth").menu(&menu);
    if let Some(icon) = manager.app_handle().default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            if id == TRAY_QUIT_ID {
                app.exit(0);
            } else if let Some(name) = template_name_from_menu_id(id) {
                choose_template(app, name, &items);
            }
        })
        .build(manager)
}

/// Switches `panel` to the template `name` from `dir` if it reads, loads
/// against the WoW catalog and fits the panel. Otherwise it gives the reason
/// for the error card, named by the template's menu label, and the panel
/// keeps its template.
fn switch_or_explain<I, P, C, S>(
    dir: &TemplateDir,
    panel: &mut Panel<I, P, C, S>,
    name: &str,
) -> Result<(), TemplateErrorPayload>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let explain = |message: String| TemplateErrorPayload {
        name: template_label(name).to_string(),
        message,
    };
    let package = dir.read(name).map_err(|e| explain(e.0))?;
    check_with_wow_catalog(&package).map_err(explain)?;
    panel
        .switch_template(name, &package)
        .map_err(|e| explain(e.to_string()))
}

/// Switches the panel to the template `name` from the folder and tells the
/// UI to redraw, or, if it does not load, to show why. Then it re-checks
/// every item against the active template (a click flips a check item on its
/// own, whatever happened).
fn choose_template<R: Runtime>(app: &AppHandle<R>, name: &str, items: &[CheckMenuItem<R>]) {
    let dir = app.state::<TemplateDir>();
    let panel_state = app.state::<Mutex<AppPanel>>();
    let Ok(mut panel) = panel_state.lock() else {
        eprintln!("plinth: the panel state is poisoned");
        return;
    };
    match switch_or_explain(&dir, &mut panel, name) {
        Ok(()) => {
            if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
                eprintln!("plinth: could not tell the UI the panel changed: {e}");
            }
        }
        Err(payload) => {
            if let Err(e) = app.emit(TEMPLATE_ERROR_EVENT, &payload) {
                eprintln!(
                    "plinth: could not tell the UI why `{name}` did not load ({}): {e}",
                    payload.message
                );
            }
        }
    }
    let active = panel
        .template_name()
        .map(|n| format!("{TEMPLATE_ID_PREFIX}{n}"));
    for item in items {
        let checked = active.as_deref() == Some(item.id().as_ref());
        if let Err(e) = item.set_checked(checked) {
            eprintln!("plinth: could not update the templates menu: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{WOW_DEFAULT_KEYS_TEMPLATE, WOW_DEMO_TEMPLATE};
    use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::template_dir::TemplatePackage;
    use std::path::PathBuf;

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// A panel showing `wow-demo.yaml`.
    fn demo_panel() -> TestPanel {
        Panel::new(
            &TemplatePackage::single_file(WOW_DEMO_TEMPLATE),
            StaticKeybindProvider::wow_defaults(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
        )
        .expect("the demo loads")
        .named(Some("wow-demo.yaml".into()))
    }

    /// A templates folder of its own, with `files` (`(name, yaml)`) in it.
    fn folder(test: &str, files: &[(&str, &str)]) -> (PathBuf, TemplateDir) {
        let root = std::env::temp_dir().join(format!("plinth-tray-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, yaml) in files {
            std::fs::write(root.join(name), yaml).unwrap();
        }
        (root.clone(), TemplateDir::new(root))
    }

    /// Two buttons `a` and `b` in the same cell of the only page.
    const SHARED_CELL: &str = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\npages:\n  - components:\n      - { id: a, position: { row: 0, col: 0 }, keys: \"m\", label: \"A\" }\n      - { id: b, position: { row: 0, col: 0 }, keys: \"m\", label: \"B\" }\nsidebar: { default_side: right, components: [] }\n";

    #[test]
    fn choosing_a_template_that_does_not_load_explains_why_and_keeps_the_active_one() {
        let (root, dir) = folder("does-not-load", &[("broken.yaml", SHARED_CELL)]);
        let mut panel = demo_panel();
        assert_eq!(
            switch_or_explain(&dir, &mut panel, "broken.yaml"),
            Err(TemplateErrorPayload {
                name: "broken".into(),
                message: "components `a` and `b` share a cell on page 0".into(),
            })
        );
        assert_eq!(panel.template_name(), Some("wow-demo.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn choosing_a_template_that_cannot_be_read_explains_why() {
        let (root, dir) = folder("cannot-be-read", &[]);
        let mut panel = demo_panel();
        let read_error = dir.read("gone.yaml").unwrap_err().0;
        assert_eq!(
            switch_or_explain(&dir, &mut panel, "gone.yaml"),
            Err(TemplateErrorPayload {
                name: "gone".into(),
                message: read_error,
            })
        );
        assert_eq!(panel.template_name(), Some("wow-demo.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn choosing_a_template_that_loads_switches_to_it() {
        let (root, dir) = folder("loads", &[("keys.yaml", WOW_DEFAULT_KEYS_TEMPLATE)]);
        let mut panel = demo_panel();
        assert_eq!(switch_or_explain(&dir, &mut panel, "keys.yaml"), Ok(()));
        assert_eq!(panel.template_name(), Some("keys.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn entries_mark_the_active_template() {
        let entries = template_menu_entries(
            &names(&["wow-default-keys.yaml", "wow-demo.yaml"]),
            |_| true,
            Some("wow-demo.yaml"),
        );
        let checked: Vec<bool> = entries.iter().map(|e| e.checked).collect();
        assert_eq!(checked, vec![false, true]);
        assert_eq!(entries[1].id, "template:wow-demo.yaml");
        assert!(entries.iter().all(|e| e.enabled));
    }

    #[test]
    fn invalid_entries_are_enabled_and_marked() {
        let entries = template_menu_entries(
            &names(&["broken.yaml", "wow-demo.yaml"]),
            |name| name != "broken.yaml",
            None,
        );
        assert_eq!(
            entries[0],
            TemplateMenuEntry {
                id: "template:broken.yaml".into(),
                label: "broken (invalid)".into(),
                enabled: true,
                checked: false,
            }
        );
        assert_eq!(entries[1].label, "wow-demo");
        assert!(entries[1].enabled);
    }

    #[test]
    fn entries_label_drops_the_extension() {
        let entries = template_menu_entries(&names(&["wow-default-keys.yaml"]), |_| true, None);
        assert_eq!(entries[0].label, "wow-default-keys");
    }

    #[test]
    fn menu_id_roundtrips_to_the_template_name() {
        assert_eq!(
            template_name_from_menu_id("template:wow-demo.yaml"),
            Some("wow-demo.yaml")
        );
        assert_eq!(template_name_from_menu_id(TRAY_QUIT_ID), None);
        assert_eq!(template_name_from_menu_id("templates"), None);
    }
}
