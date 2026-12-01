//! Following the displays while Plinth runs. When the system says they
//! changed, the panel makes the startup decision again with what is saved
//! and the displays connected now ([`follow_displays`]): its display gone,
//! it becomes the 900×300 window on the primary one; back, it returns to its
//! saved mode and template. Nothing is saved.

use std::sync::Mutex;

use plinth_application::DisplayWatcher;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::{system_monitors, AppPanel, PANEL_CHANGED_EVENT};
use crate::templates::{follow_displays, TemplateFolders};
use crate::tray::rebuild_templates_menu;
use crate::window::apply_placement;

/// The display watcher of the running platform. Only Windows has a real
/// one; elsewhere the panel does not follow the displays.
#[cfg(target_os = "windows")]
pub type DisplayWatcherImpl = plinth_infra::display_watch::WindowsDisplayWatcher;
#[cfg(not(target_os = "windows"))]
pub type DisplayWatcherImpl = plinth_infra::display_watch::NoopDisplayWatcher;

#[cfg(target_os = "windows")]
pub fn platform_display_watcher() -> DisplayWatcherImpl {
    plinth_infra::display_watch::WindowsDisplayWatcher::new()
}

#[cfg(not(target_os = "windows"))]
pub fn platform_display_watcher() -> DisplayWatcherImpl {
    plinth_infra::display_watch::NoopDisplayWatcher::new()
}

/// Makes the panel follow the displays connected now: its size, its
/// template and its window, then the templates menu and the UI. If the
/// template it gives does not fit, nothing moves: the template on screen
/// always fits the panel's size.
///
/// The displays are read and the window is moved without the panel's lock,
/// as `commands::set_display_settings` does: both wait for the main thread,
/// which may itself be waiting for that lock.
pub(crate) fn on_displays_changed<R: Runtime>(app: &AppHandle<R>) {
    let monitors = match system_monitors(app) {
        Ok(monitors) => monitors,
        Err(e) => {
            eprintln!("plinth: could not read the displays: {e}");
            return;
        }
    };
    let target = {
        let state = app.state::<Mutex<AppPanel>>();
        let mut panel = match state.lock() {
            Ok(panel) => panel,
            Err(e) => {
                eprintln!("plinth: could not follow the displays: {e}");
                return;
            }
        };
        let follow = follow_displays(
            panel.display(),
            &monitors,
            &app.state::<TemplateFolders>(),
            panel.last_template(),
            panel.key_size(),
        );
        if let Err(e) = panel.show_for_display(
            follow.size,
            follow.template.name.as_deref(),
            &follow.template.package,
        ) {
            eprintln!("plinth: could not follow the displays: {e}");
            return;
        }
        rebuild_templates_menu(app, &panel);
        follow.placement
    };
    let Some(window) = app.get_webview_window("main") else {
        eprintln!("plinth: the panel window is gone");
        return;
    };
    if let Err(e) = apply_placement(&window, &target) {
        eprintln!("plinth: could not place the panel: {e}");
    }
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
}

/// Starts watching the displays. Each change runs [`on_displays_changed`]
/// on a thread of its own, so the watcher is answered at once. If watching
/// does not start, Plinth goes on without following the displays.
pub(crate) fn watch_displays<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let on_change = Box::new(move || {
        let app = handle.clone();
        std::thread::spawn(move || on_displays_changed(&app));
    });
    if let Err(e) = platform_display_watcher().watch(on_change) {
        eprintln!("plinth: the panel will not follow the displays: {e}");
    }
}
