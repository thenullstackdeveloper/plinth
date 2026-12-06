//! `plinth-tauri` — composition root. Wires the concrete adapters into the
//! panel, manages it as Tauri state and opens the panel window.

use std::sync::atomic::AtomicIsize;
use std::sync::{Arc, Mutex};

use plinth_application::ports::DisplayPrefs;
use plinth_application::{ConfigStore, CursorKeeper};
use plinth_infra::clock::SystemClock;
use plinth_infra::config_fs::FsConfigStore;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::TemplateDir;
use tauri::{Manager, Runtime};

pub mod commands;
pub mod data_uri;
pub mod displays;
mod instance;
#[cfg(test)]
mod packaging;
pub mod panel;
pub mod press_gate;
pub mod templates;
pub mod tray;
pub mod window;

use panel::Panel;
use press_gate::PressGate;
use templates::{startup_display, TemplateFolders};

/// Puts the panel window where `display` says among `monitors`. A failure
/// only goes to the log: the panel stays where it was built, the window on
/// the primary display.
fn place_panel<R: Runtime>(
    window: &tauri::WebviewWindow<R>,
    display: &DisplayPrefs,
    monitors: &[window::MonitorInfo],
) {
    let target = window::placement(display, monitors);
    if let Err(e) = displays::place_panel_at(window, &target) {
        eprintln!("plinth: could not place the panel: {e}");
    }
}

pub fn run() {
    // A second Plinth ends here, before any window or tray icon exists.
    let _instance = match instance::startup(instance::platform_single_instance().as_ref()) {
        instance::Startup::AlreadyRunning => return,
        instance::Startup::Run(lock) => lock,
    };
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
            let saved = config.load().ok();
            let last = saved.as_ref().and_then(|prefs| prefs.last_template.clone());
            let key_size = saved
                .as_ref()
                .map(|prefs| prefs.key_size)
                .unwrap_or_default();
            let saved_display = saved.map(|prefs| prefs.display).unwrap_or_default();
            // Without the displays the panel is the window on the primary
            // one, where it is built.
            let monitors = commands::system_monitors(app.handle())
                .inspect_err(|e| eprintln!("plinth: could not read the displays: {e}"))
                .ok();
            // The saved display is used only if a template fits it; the
            // panel keeps it saved either way.
            let (display, size, startup) = startup_display(
                &saved_display,
                monitors.as_deref().unwrap_or_default(),
                &folders,
                last.as_deref(),
                key_size,
            );
            // The panel window's handle, filled once the window is built;
            // the keeper remembers nothing until then. Typed as the trait
            // object, the type `touch_ended` reads from the state.
            let panel_window = Arc::new(AtomicIsize::new(0));
            let keeper: Arc<dyn CursorKeeper> =
                displays::platform_cursor_keeper(Arc::clone(&panel_window));
            let mut panel: commands::AppPanel = Panel::new(
                &startup.package,
                StaticKeybindProvider::wow_defaults(),
                commands::platform_sender(),
                SystemClock::new(),
                config,
                size,
            )?
            .named(startup.name);
            panel.set_cursor_keeper(Arc::clone(&keeper));
            let menu = tray::templates_menu_for(
                &folders,
                panel.template_name(),
                panel.size(),
                panel.key_size(),
            );
            app.manage(Mutex::new(panel));
            app.manage(PressGate::new());
            app.manage(keeper);
            app.manage(folders);
            app.manage(Mutex::new(displays::PanelPlace::default()));
            let main = window::build_panel_window(app)?;
            #[cfg(target_os = "windows")]
            if let Some(hwnd) = displays::panel_hwnd(&main) {
                panel_window.store(hwnd, std::sync::atomic::Ordering::Release);
            }
            if let Some(monitors) = &monitors {
                place_panel(&main, &display, monitors);
            }
            tray::build_tray(app, menu)?;
            // Placed and with its tray, the panel follows the displays.
            displays::watch_displays(app.handle());
            Ok(())
        })
        // The panel is only ever moved by Plinth: if the system moves it,
        // it is put back.
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(
                    event,
                    tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)
                )
            {
                displays::on_panel_moved(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::render_state,
            commands::template_images,
            commands::press,
            commands::touch_ended,
            commands::navigate,
            commands::list_displays,
            commands::display_settings,
            commands::set_display_settings,
            commands::set_key_size,
            commands::set_layout,
            commands::set_motion,
            commands::fit_settings_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Plinth panel");
}
