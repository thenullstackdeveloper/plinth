//! `plinth-tauri` — composition root. Wires the concrete adapters into the
//! panel, manages it as Tauri state and opens the panel window.

use std::sync::Mutex;

use plinth_application::ConfigStore;
use plinth_infra::clock::SystemClock;
use plinth_infra::config_fs::FsConfigStore;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::TemplateDir;
use tauri::Manager;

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
            app.manage(Mutex::new(panel));
            app.manage(folders);
            window::build_panel_window(app)?;
            tray::build_tray(app, menu)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::render_state,
            commands::template_images,
            commands::press,
            commands::navigate
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Plinth panel");
}
