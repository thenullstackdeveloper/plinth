//! `plinth-tauri` — composition root. Wires the concrete adapters into the
//! panel, manages it as Tauri state and opens the panel window.

use std::sync::Mutex;

use plinth_application::ports::DisplayPrefs;
use plinth_application::ConfigStore;
use plinth_infra::clock::SystemClock;
use plinth_infra::config_fs::FsConfigStore;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::TemplateDir;
use tauri::{Manager, Runtime};

pub mod commands;
pub mod data_uri;
#[cfg(test)]
mod packaging;
pub mod panel;
pub mod templates;
pub mod tray;
pub mod window;

use panel::Panel;
use templates::{loads_with_wow_catalog, pick_startup_template, TemplateFolders};

/// Puts the panel window where the saved `display` says. A failure only goes
/// to the log: the panel stays where it was built, the window on the primary
/// display.
fn place_panel<R: Runtime>(
    app: &tauri::App<R>,
    window: &tauri::WebviewWindow<R>,
    display: &DisplayPrefs,
) {
    let monitors = match (app.available_monitors(), app.primary_monitor()) {
        (Ok(monitors), Ok(primary)) => window::monitor_infos(&monitors, primary.as_ref()),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("plinth: could not read the displays: {e}");
            return;
        }
    };
    let target = window::placement(display, &monitors);
    if let Err(e) = window::apply_placement(window, &target) {
        eprintln!("plinth: could not place the panel: {e}");
    }
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // The built-in templates are installed next to the executable
            // and renewed with every version; the user's own are never
            // written by Plinth.
            let folders = TemplateFolders {
                builtin: TemplateDir::new(app.path().resource_dir()?.join("templates")),
                user: TemplateDir::at_default_location()?,
            };
            let config = FsConfigStore::at_default_location()?;
            let last = config.load().ok().and_then(|prefs| prefs.last_template);
            let startup = pick_startup_template(&folders, last.as_deref(), loads_with_wow_catalog);
            let panel: commands::AppPanel = Panel::new(
                &startup.package,
                StaticKeybindProvider::wow_defaults(),
                commands::platform_sender(),
                SystemClock::new(),
                config,
            )?
            .named(startup.name);
            let menu = tray::templates_menu_for(&folders, panel.template_name());
            let display = panel.display().clone();
            app.manage(Mutex::new(panel));
            app.manage(folders);
            let main = window::build_panel_window(app)?;
            place_panel(app, &main, &display);
            tray::build_tray(app, menu)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::render_state,
            commands::template_images,
            commands::press,
            commands::navigate,
            commands::list_displays,
            commands::display_settings,
            commands::set_display_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Plinth panel");
}
