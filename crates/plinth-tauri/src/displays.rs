//! Following the displays while Plinth runs. When the system says they
//! changed, the panel makes the startup decision again with what is saved
//! and the displays connected now ([`follow_displays`]): its display gone,
//! it becomes the 900×300 window on the primary one; back, it returns to its
//! saved mode and template. Nothing is saved.

use std::sync::Mutex;

use plinth_application::{DisplayWatcher, WindowPlacement};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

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

/// The window placement of the running platform, for the panel `window`.
/// On Windows it restores the panel without activating it; if its `HWND`
/// cannot be had, and on the other systems, it does nothing.
#[cfg(target_os = "windows")]
pub fn platform_window_placement<R: Runtime>(
    window: &WebviewWindow<R>,
) -> Box<dyn WindowPlacement> {
    match panel_hwnd(window) {
        Some(hwnd) => Box::new(plinth_infra::window_placement::WindowsWindowPlacement::new(
            hwnd,
        )),
        None => Box::new(plinth_infra::window_placement::LinuxWindowPlacement::new()),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn platform_window_placement<R: Runtime>(
    _window: &WebviewWindow<R>,
) -> Box<dyn WindowPlacement> {
    Box::new(plinth_infra::window_placement::LinuxWindowPlacement::new())
}

/// The panel window's `HWND` as an integer, so that `plinth-infra` needs
/// nothing from Tauri.
#[cfg(target_os = "windows")]
fn panel_hwnd<R: Runtime>(window: &WebviewWindow<R>) -> Option<isize> {
    match window.hwnd() {
        Ok(hwnd) => Some(hwnd.0 as isize),
        Err(e) => {
            eprintln!("plinth: could not get the panel window handle: {e}");
            None
        }
    }
}

/// Held for the whole of [`on_displays_changed`], so the changes are
/// followed one at a time and the last one always wins. The main thread
/// never takes it.
static FOLLOWING: Mutex<()> = Mutex::new(());

/// Runs `work` while holding `gate`: one call at a time. A call that
/// panicked does not stop the next ones.
fn one_at_a_time<T>(gate: &Mutex<()>, work: impl FnOnce() -> T) -> T {
    let _turn = gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work()
}

/// Makes the panel follow the displays connected now: its size, its
/// template and its window, shown again if the system minimized it, then
/// the templates menu and the UI. If the template it gives does not fit,
/// nothing moves: the template on screen always fits the panel's size.
///
/// The displays are read and the window is moved without the panel's lock,
/// as `commands::set_display_settings` does: both wait for the main thread,
/// which may itself be waiting for that lock. Changes are followed one at a
/// time ([`FOLLOWING`]): two in a row cannot end in the older one's place.
pub(crate) fn on_displays_changed<R: Runtime>(app: &AppHandle<R>) {
    one_at_a_time(&FOLLOWING, || follow_now(app));
}

/// [`on_displays_changed`]'s work, with its turn already taken.
fn follow_now<R: Runtime>(app: &AppHandle<R>) {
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
    // The system minimizes the panel when its display is removed: show it
    // again, without the focus, before moving it.
    if let Err(e) = platform_window_placement(&window).show_without_focus() {
        eprintln!("plinth: could not show the panel: {e}");
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn changes_are_followed_one_at_a_time() {
        let gate = Arc::new(Mutex::new(()));
        let inside = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let (gate, inside, most) = (gate.clone(), inside.clone(), most.clone());
                std::thread::spawn(move || {
                    one_at_a_time(&gate, || {
                        let now = inside.fetch_add(1, Ordering::SeqCst) + 1;
                        most.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(30));
                        inside.fetch_sub(1, Ordering::SeqCst);
                    })
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_change_that_panicked_does_not_stop_the_next() {
        let gate = Mutex::new(());
        let panicked = std::panic::catch_unwind(|| one_at_a_time(&gate, || panic!("boom")));
        assert!(panicked.is_err());
        assert_eq!(one_at_a_time(&gate, || 7), 7);
    }
}
