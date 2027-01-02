//! `plinth-tauri` — composition root. Wires the concrete adapters into the
//! panel, manages it as Tauri state and opens the panel window.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicIsize;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use plinth_application::ports::DisplayPrefs;
use plinth_application::{
    AppFollow, ApplicationsStore, Clock, ConfigStore, CursorKeeper, GameKeybindProvider, HubSender,
    InputSender, KeyHub, PanelId, SystemReadings, Widgets,
};
use plinth_domain::{ComponentId, LanguageTag};
use plinth_infra::applications_fs::FsApplicationsStore;
use plinth_infra::clock::SystemClock;
use plinth_infra::config_fs::FsConfigStore;
use plinth_infra::data_dir::DataDir;
use plinth_infra::devices_fs::FsDeviceStore;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::plugins::settings::FsPluginStore;
use plinth_infra::plugins::WasmWidgets;
use plinth_infra::template_dir::TemplateDir;
use plinth_infra::window_guard::{Display, Note, Pause};
use tauri::{Manager, Runtime};

pub mod applications;
pub mod background;
pub mod commands;
pub mod data_uri;
#[cfg(test)]
mod device_desk;
pub mod device_fit;
pub mod displays;
pub mod editor;
pub mod import;
mod instance;
pub mod library;
#[cfg(test)]
mod packaging;
pub mod panel;
pub mod panels;
pub mod plugins;
pub mod press_gate;
pub mod readings;
pub mod say;
pub mod templates;
#[cfg(feature = "test-mode")]
pub mod test_mode;
pub mod tray;
pub mod visibility;
pub mod window;

use background::ThreadBackground;
use commands::{AppPanel, Outputs, Sender};
use panel::{Panel, StartupError};
use panels::{tell_screen, Changed, KeptDevices, Panels};
use plugins::KeptPlugins;
use press_gate::PressGate;
use readings::RoundReadings;
use say::{Language, UiLanguage};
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

/// What Plinth does as it ends: every key a button holds goes up and every
/// loop stops, so nothing stays down in the game. It waits for a press that
/// is running to end, and takes a panel a panicked thread left behind all
/// the same. Then, with the panel let go, it waits for the loops' threads
/// to end, as long as their `Background::stop_all` waits.
pub fn release_on_exit<I, P, C, S>(panel: &Mutex<Panel<I, P, C, S>>)
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let background = {
        let mut panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
        panel.release_all();
        panel.background()
    };
    background.stop_all();
}

/// [`release_on_exit`] of the panel `id`, and then what the system did not let
/// go goes up, or is tried once more: nobody comes after this.
pub fn leave<I, P, C, S>(hub: &KeyHub<I>, id: &PanelId, panel: &Mutex<Panel<HubSender<I>, P, C, S>>)
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    release_on_exit(panel);
    if let Err(e) = hub.gone(id) {
        eprintln!("plinth: a key could not be let go at the end: {e}");
    }
}

/// [`leave`] of the panel of this computer, and then of those of the devices.
fn leave_all(hub: &KeyHub<Sender>, screen: &Mutex<AppPanel>, panels: &Panels) {
    leave(hub, &PanelId::Screen, screen);
    for device in panels.all() {
        leave(hub, &PanelId::Device(device.id.clone()), &device.panel);
    }
}

/// Forgets on the panel every loop of `ids`, which stopped by itself after a
/// send that failed, and once the panel is let go calls `emit` if one was
/// still shown as running, so the view is asked for again. It takes a panel a
/// panicked thread left behind all the same.
fn forget_loops<I, P, C, S>(panel: &Mutex<Panel<I, P, C, S>>, ids: &[ComponentId], emit: impl Fn())
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    if ids.is_empty() {
        return;
    }
    let mut changed = false;
    {
        let mut panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
        // Every one is forgotten, not only up to the first shown.
        for id in ids {
            changed |= panel.loop_failed(id);
        }
    }
    if changed {
        emit();
    }
}

/// How often the keys the buttons hold are read while one is held.
pub const WATCH_EVERY: Duration = Duration::from_millis(50);

/// One look of the thread that watches the held keys: takes the panel,
/// reads the keys it holds ([`Panel::check_held`]) and, once the panel is
/// let go, calls `emit` if a hold was forgotten, so the view is asked for
/// again. Returns whether a key is still held to watch, so the thread looks
/// again in [`WATCH_EVERY`] or sleeps until a press wakes it. It takes a
/// panel a panicked thread left behind all the same.
pub fn watch_once<I, P, C, S>(panel: &Mutex<Panel<I, P, C, S>>, emit: impl Fn()) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let (changed, watching) = {
        let mut panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
        let changed = panel.check_held();
        (changed, panel.watches_held_keys())
    };
    if changed {
        emit();
    }
    watching
}

/// What the thread that watches the held keys is told by the loops of every
/// panel, and what wakes it. Two panels may loop the same button, so what
/// failed is kept by panel.
struct Watching {
    failures: Mutex<BTreeMap<PanelId, Receiver<ComponentId>>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Watching {
    fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            failures: Mutex::default(),
            wake,
        }
    }

    /// What runs the loops of the panel `id`, in place of what it had: they
    /// send as that panel, each through a sender of its own of `hub`.
    fn background<I>(&self, hub: &Arc<KeyHub<I>>, id: PanelId) -> ThreadBackground
    where
        I: InputSender + Send + 'static,
    {
        let failed = self.listen(id.clone());
        let sender = hub.sender(id);
        ThreadBackground::new(move || sender.clone(), failed, Arc::clone(&self.wake))
    }

    /// Where the loops of the panel `id` say that they failed.
    fn listen(&self, id: PanelId) -> mpsc::Sender<ComponentId> {
        let (failed, failures) = mpsc::channel();
        self.failures().insert(id, failures);
        failed
    }

    fn failures(&self) -> std::sync::MutexGuard<'_, BTreeMap<PanelId, Receiver<ComponentId>>> {
        self.failures.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The loops of the panel `id` that failed since it was last asked.
    fn failed(&self, id: &PanelId) -> Vec<ComponentId> {
        let failures = self.failures();
        let failed = failures
            .get(id)
            .map(|failures| failures.try_iter().collect());
        failed.unwrap_or_default()
    }
}

/// One look of that thread at every panel, one after the other: it forgets the
/// loops that failed and then looks at the held keys ([`watch_once`]). Returns
/// whether to look again in [`WATCH_EVERY`]: one has a key to watch, or was
/// left for later because a press has it ([`Panels::is_for_later`]).
fn look_at_all(
    watching: &Watching,
    screen: (&Mutex<AppPanel>, &dyn Fn(Changed)),
    panels: &Panels,
) -> bool {
    let look = |id: PanelId, panel: &Mutex<AppPanel>, changed: &dyn Fn(Changed)| {
        if panels.is_for_later(panel) {
            return true;
        }
        let stopped = || changed(Changed::Stopped);
        forget_loops(panel, &watching.failed(&id), stopped);
        watch_once(panel, stopped)
    };
    let mut again = look(PanelId::Screen, screen.0, screen.1);
    for device in panels.all() {
        let id = PanelId::Device(device.id.clone());
        again |= look(id, &device.panel, device.changed.as_ref());
    }
    again
}

/// Starts the thread that watches the held keys and the loops of every panel,
/// and gives the one of this computer its [`ThreadBackground`]
/// ([`Watching::background`]). The thread sleeps
/// until a press leaves a key held to watch or a loop fails, then forgets
/// the loops that failed and looks at the held keys every [`WATCH_EVERY`]
/// while one is held, and tells the UI when something stopped by itself.
/// The panel wakes it through its held waker, and a failed loop through
/// the background's.
fn start_watching(app: &tauri::AppHandle, hub: &Arc<KeyHub<Sender>>) -> std::io::Result<()> {
    let watcher: Arc<OnceLock<std::thread::Thread>> = Arc::new(OnceLock::new());
    let wake: Arc<dyn Fn() + Send + Sync> = {
        let watcher = Arc::clone(&watcher);
        Arc::new(move || {
            if let Some(thread) = watcher.get() {
                thread.unpark();
            }
        })
    };
    let watching = Watching::new(Arc::clone(&wake));
    let background = watching.background(hub, PanelId::Screen);
    app.manage(watching);
    let handle = app.clone();
    let thread = std::thread::Builder::new()
        .name("plinth-held-keys".into())
        .spawn(move || {
            let panel = handle.state::<Mutex<AppPanel>>();
            let panels = handle.state::<Panels>();
            let watching = handle.state::<Watching>();
            let tell = |what| tell_screen(&handle, what);
            loop {
                if look_at_all(&watching, (&panel, &tell), &panels) {
                    std::thread::sleep(WATCH_EVERY);
                } else {
                    // A press that holds a key and a loop that fails unpark
                    // it; a wake-up without one only looks once more.
                    std::thread::park();
                }
            }
        })?
        .thread()
        .clone();
    let _ = watcher.set(thread);
    let mut panel = app
        .state::<Mutex<AppPanel>>()
        .inner()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    panel.set_background(Arc::new(background));
    panel.set_held_waker(wake);
    Ok(())
}

/// What reads the system the buttons show on the running platform. Only
/// Windows is read; elsewhere every value shows as not read.
#[cfg(target_os = "windows")]
fn platform_readings() -> Arc<dyn SystemReadings> {
    Arc::new(plinth_infra::readings::WindowsReadings::new())
}

#[cfg(not(target_os = "windows"))]
fn platform_readings() -> Arc<dyn SystemReadings> {
    Arc::new(plinth_application::NoReadings)
}

/// Why Plinth does not start on a system without a config folder.
const NO_CONFIG_DIR: &str = "could not determine the config directory";

/// The languages of the system's user interface, the one the user prefers
/// first. They are read once: a change is seen the next time Plinth opens.
fn system_languages() -> Vec<LanguageTag> {
    plinth_infra::language::ui_languages()
        .iter()
        .filter_map(|name| LanguageTag::from_system(name))
        .collect()
}

/// The languages Plinth starts with: those of the system.
#[cfg(not(feature = "test-mode"))]
fn languages() -> Vec<LanguageTag> {
    system_languages()
}

/// Those of a test build: what the test says, or else the same.
#[cfg(feature = "test-mode")]
fn languages() -> Vec<LanguageTag> {
    let value = std::env::var(test_mode::LANGUAGE_VARIABLE).ok();
    test_mode::system_languages(value.as_deref()).unwrap_or_else(system_languages)
}

/// The displays the window guard takes for those of the computer: none, so it
/// asks for the real ones.
#[cfg(not(feature = "test-mode"))]
fn made_up_displays() -> Option<Vec<Display>> {
    None
}

/// Those of a test build: what the test says, if it does.
#[cfg(feature = "test-mode")]
fn made_up_displays() -> Option<Vec<Display>> {
    test_mode::displays_or_exit()
}

/// Where the window guard notes what it hears and does: nowhere.
#[cfg(not(feature = "test-mode"))]
fn guard_note(_data: &DataDir) -> Note {
    None
}

/// That of a test build: a file in its folder.
#[cfg(feature = "test-mode")]
fn guard_note(data: &DataDir) -> Note {
    test_mode::guard_note(data)
}

/// The folder this Plinth keeps its data in, the user's if the system has a
/// place for it, and where what it does goes.
#[cfg(not(feature = "test-mode"))]
fn setup() -> (Option<DataDir>, Outputs) {
    (DataDir::user(), Outputs::default())
}

/// Those of a test build: what the test says, or the process ends.
#[cfg(feature = "test-mode")]
fn setup() -> (Option<DataDir>, Outputs) {
    let (data, outputs) = test_mode::setup_or_exit();
    (Some(data), outputs)
}

/// What the windows are made with.
#[cfg(not(feature = "test-mode"))]
fn builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
}

/// The same for a test build, with the script of the test in its pages.
#[cfg(feature = "test-mode")]
fn builder() -> tauri::Builder<tauri::Wry> {
    test_mode::with_page_script(tauri::Builder::default())
}

pub fn run() {
    let (data, outputs) = setup();
    // A second Plinth ends here, before any window or tray icon exists.
    let instance = instance::platform_single_instance(data.as_ref());
    let _instance = match instance::startup(instance.as_ref()) {
        instance::Startup::AlreadyRunning => return,
        instance::Startup::Run(lock) => lock,
    };
    builder()
        .setup(move |app| {
            let data = data.ok_or(NO_CONFIG_DIR)?;
            // The built-in templates are installed next to the executable
            // and renewed with every version; Plinth writes in the user's
            // own only what they ask for: a profile they import there, a
            // template they make, change or delete.
            let folders = TemplateFolders {
                builtin: TemplateDir::new(app.path().resource_dir()?.join("templates")),
                user: TemplateDir::user_in(&data),
            };
            let config = FsConfigStore::in_dir(&data);
            let saved = config.load().ok();
            let last = saved.as_ref().and_then(|prefs| prefs.last_template.clone());
            // Before anything that has something to say.
            let language = Language {
                system: languages(),
                chosen: saved.as_ref().and_then(|prefs| prefs.language.clone()),
                offered: UiLanguage::OFFERED.to_vec(),
            };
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
            );
            // The panel window's handle, filled once the window is built;
            // the keeper remembers nothing until then. Typed as the trait
            // object, the type `touch_ended` reads from the state.
            let panel_window = Arc::new(AtomicIsize::new(0));
            let keeper: Arc<dyn CursorKeeper> =
                displays::platform_cursor_keeper(Arc::clone(&panel_window));
            let hub = KeyHub::new(outputs.sender());
            let readings = Arc::new(RoundReadings::new(platform_readings()));
            let mut panel: AppPanel = Panel::new(
                &startup.package,
                StaticKeybindProvider::none(),
                hub.sender(PanelId::Screen),
                SystemClock::new(),
                Box::new(config) as _,
                size,
            )?
            .named(startup.name);
            panel.follow_monitor(monitors.as_deref().unwrap_or_default());
            panel.set_cursor_keeper(Arc::clone(&keeper));
            panel.set_key_state(outputs.key_state());
            panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);
            // Prepared once, here. One that cannot be used is only told in the
            // log, and its buttons show a dash.
            let widgets: Arc<dyn Widgets> =
                Arc::new(WasmWidgets::builtin(&app.path().resource_dir()?));
            panel.set_widgets(Arc::clone(&widgets));
            // Read before the first round, so that one that is off is never asked.
            let plugins = KeptPlugins::new(Arc::new(FsPluginStore::in_dir(&data)), widgets);
            panel.set_plugin_prefs(&plugins.prefs());
            app.manage(plugins);
            // Every template is shown in the language it takes for these.
            panel.set_languages(language.texts(), language.system.first().cloned());
            let ui = language.ui();
            panel.set_own_language(ui.language());
            app.manage(Mutex::new(language));
            // The user's launchers: Plinth's defaults without
            // `launchers.json`, and none if it is not valid.
            let loaded =
                tray::user_launchers(Some(&plinth_infra::launchers::launchers_path(&data)));
            panel.set_launchers(outputs.launchers(loaded.launchers));
            // What did not load is told when the UI asks (`startup_errors`),
            // since it is not listening yet: first the template, which is
            // what the user sees changed.
            if let Some(refused) = &startup.refused {
                eprintln!("{}", say::log_line(refused));
            }
            let template = startup.refused.into_iter().map(StartupError::Template);
            let launchers = loaded.error.into_iter().map(StartupError::Launchers);
            panel.set_startup_errors(template.chain(launchers).collect());
            let on_screen = panel.is_on_screen();
            let menu =
                tray::templates_menu_for(&folders, panel.template_name(), panel.size(), false, ui);
            // Starts with the saved switch; it reads nothing of the panel
            // until the window exists.
            let mouse_guard = displays::platform_mouse_guard(
                Arc::clone(&panel_window),
                panel.mouse_guard_switch(),
            );
            // Told when the displays change and when nobody can see them.
            let pause = Arc::new(Pause::default());
            let window_guard = displays::platform_window_guard(
                Arc::clone(&panel_window),
                panel.window_guard_switch(),
                made_up_displays(),
                Arc::clone(&pause),
                guard_note(&data),
            );
            let applications: Arc<dyn ApplicationsStore> =
                Arc::new(FsApplicationsStore::in_dir(&data));
            app.manage(Mutex::new(AppFollow::new(applications::associations_of(
                applications.as_ref(),
            ))));
            app.manage(applications);
            let bin = library::platform_bin(&data);
            #[cfg(feature = "test-mode")]
            let bin = test_mode::holding(bin, &data);
            app.manage(bin);
            let devices = KeptDevices::new(Arc::new(FsDeviceStore::in_dir(&data)));
            app.manage(data);
            app.manage(Arc::clone(&hub));
            app.manage(Panels::default());
            app.manage(devices);
            app.manage(Mutex::new(panel));
            app.manage(mouse_guard);
            app.manage(window_guard);
            app.manage(pause);
            start_watching(app.handle(), &hub)?;
            app.manage(outputs);
            readings::start_reading(app.handle(), readings)?;
            app.manage(PressGate::new());
            app.manage(keeper);
            app.manage(folders);
            app.manage(Mutex::new(displays::PanelPlace::default()));
            app.manage(import::ImportState::default());
            app.manage(editor::OpenedTemplates::default());
            app.manage(editor::Unsaved::default());
            app.manage(editor::NewPictures::default());
            app.manage(visibility::PanelVisibility::default());
            app.manage(window::SettingsWindowSize::default());
            let main = window::build_panel_window(app, on_screen)?;
            #[cfg(target_os = "windows")]
            if let Some(hwnd) = displays::panel_hwnd(&main) {
                panel_window.store(hwnd, std::sync::atomic::Ordering::Release);
            }
            if let Some(monitors) = &monitors {
                place_panel(&main, &display, monitors);
            }
            if !on_screen {
                visibility::on_change(app.handle(), visibility::Unseen::TurnedOff, true);
            }
            tray::build_tray(app, menu)?;
            // Placed and with its tray, the panel follows the displays.
            displays::watch_displays(app.handle());
            // And the application in front.
            applications::start_following(app.handle())?;
            // And it is not drawn while nobody can see it.
            let handle = app.handle().clone();
            visibility::watch_screens(&visibility::ScreenWatcherImpl::new(), move |why, on| {
                visibility::on_change(&handle, why, on);
            });
            #[cfg(feature = "test-mode")]
            {
                test_mode::follow_stdin(app.handle().clone())?;
                if test_mode::wants_settings(std::env::var_os(test_mode::SETTINGS_VARIABLE)) {
                    tray::open_settings_window(app.handle());
                }
            }
            Ok(())
        })
        // The panel is only ever moved by Plinth: if the system moves it,
        // it is put back. Minimized, which comes as a move, it is not drawn;
        // without an answer, it is. The import window, however it is closed, lets its
        // import go.
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(
                    event,
                    tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)
                )
            {
                displays::on_panel_moved(window.app_handle());
                visibility::on_change(
                    window.app_handle(),
                    visibility::Unseen::Minimized,
                    window.is_minimized().unwrap_or(false),
                );
            }
            if window.label() == window::SETTINGS_WINDOW_LABEL {
                let app = window.app_handle();
                match event {
                    // Changes that are not saved: the page asks first.
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        if editor::asks_first(app, editor::AfterClose::Close) {
                            api.prevent_close();
                        }
                    }
                    // They went with it, however it was closed.
                    tauri::WindowEvent::Destroyed => {
                        app.state::<editor::Unsaved>().set(false);
                        app.state::<editor::NewPictures>().forget();
                        plugins::settings_closed(app);
                    }
                    _ => {}
                }
                window::on_settings_event(window, event);
            }
            if window.label() == window::IMPORT_WINDOW_LABEL
                && matches!(event, tauri::WindowEvent::Destroyed)
            {
                import::discard_pending(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::render_state,
            commands::template_images,
            commands::widget_looks,
            commands::press,
            commands::release_press,
            commands::touch_ended,
            commands::startup_errors,
            commands::navigate,
            commands::list_displays,
            commands::display_settings,
            commands::set_display_settings,
            commands::set_key_size,
            commands::set_layout,
            commands::set_motion,
            commands::set_moving_pictures,
            commands::set_keep_mouse_off,
            commands::set_keep_windows_off,
            commands::set_panel_on_screen,
            commands::set_sidebar_side,
            commands::language_settings,
            commands::set_language,
            commands::fit_settings_window,
            commands::list_templates,
            commands::set_template,
            commands::template_checks,
            plugins::list_plugins,
            plugins::take_plugin_stops,
            plugins::set_plugin_on,
            plugins::set_plugin_setting,
            library::duplicate_template,
            library::create_template,
            library::delete_template,
            library::rename_template,
            library::import_profile,
            library::reload_library,
            library::open_library_folder,
            editor::open_editor,
            editor::copy_name,
            editor::find_icons,
            editor::look_edit,
            editor::slowed_pictures,
            editor::still_pictures,
            editor::pick_picture,
            editor::key_labels,
            editor::check_edit,
            editor::save_edit,
            editor::editor_unsaved,
            editor::close_settings,
            applications::list_applications,
            applications::open_applications,
            applications::choose_application_file,
            applications::set_application,
            applications::remove_application,
            applications::template_question,
            applications::answer_template_question,
            commands::default_theme,
            commands::import_summary,
            commands::import_accept,
            commands::import_save_report,
            commands::import_cancel
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Plinth panel")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // A panel that never got built has nothing held.
                if let Some(panel) = app.try_state::<Mutex<AppPanel>>() {
                    let hub = app.state::<Arc<KeyHub<Sender>>>();
                    leave_all(&hub, &panel, &app.state::<Panels>());
                    plugins::leaving(app);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::ports::{KeyStateReader, LoopJob};
    use plinth_application::testing::{
        FakeClock, FakeInputSender, FakeKeyState, FakeKeyboard, InMemoryConfigStore,
        RecordingBackground,
    };
    use plinth_application::{Background, DeviceId, InputError, KeyEvent, Op, Plan, TimedOp};
    use plinth_domain::{Gesture, ScanCode};
    use plinth_infra::template_dir::TemplatePackage;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// `run` holds W.
    const HOLD_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "w", label: "Run" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    #[test]
    fn watch_once_emits_only_when_something_changed() {
        let keys = Arc::new(FakeKeyState::new());
        let mut panel = Panel::new(
            &TemplatePackage::single_file(HOLD_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            panel::PANEL_SIZE,
        )
        .expect("the template loads");
        panel.set_key_state(Arc::clone(&keys) as Arc<dyn KeyStateReader>);
        let panel = Mutex::new(panel);
        let emitted = std::cell::Cell::new(0);
        let watch = || watch_once(&panel, || emitted.set(emitted.get() + 1));
        let w = ScanCode(17);

        // Nothing held: nothing to watch, nothing read.
        assert!(!watch());
        assert_eq!((emitted.get(), keys.reads()), (0, 0));

        {
            let mut panel = panel.lock().unwrap();
            let seen = panel.render().view.key;
            panel.press("run", &seen, false, Gesture::Tap).unwrap();
        }
        // Held and down: it keeps watching, and the view did not change.
        assert!(watch());
        assert!(watch());
        assert_eq!((emitted.get(), keys.reads()), (0, 2));

        // Let go on the keyboard: one reading is not enough…
        keys.release(w);
        assert!(watch());
        assert_eq!(emitted.get(), 0);
        // …the second forgets it, tells the view once, and stops watching.
        assert!(!watch());
        assert_eq!(emitted.get(), 1);
        assert!(!watch());
        assert_eq!((emitted.get(), keys.reads()), (1, 4));

        // Plinth sent only the press: the key was already up.
        let panel = panel.lock().unwrap();
        assert_eq!(panel.input().recorded(), vec![KeyEvent::down(w)]);
        let view = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(view["view"]["page"]["components"][0]["id"], "run");
        assert_eq!(view["view"]["page"]["components"][0].get("active"), None);
    }

    #[test]
    fn the_exit_releases_what_is_held() {
        let panel = Panel::new(
            &TemplatePackage::single_file(HOLD_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            panel::PANEL_SIZE,
        )
        .expect("the template loads");
        let panel = Mutex::new(panel);
        {
            let mut panel = panel.lock().unwrap();
            let seen = panel.render().view.key;
            panel.press("run", &seen, false, Gesture::Tap).unwrap();
        }
        let w = ScanCode(17);

        release_on_exit(&panel);
        assert_eq!(
            panel.lock().unwrap().input().recorded(),
            vec![KeyEvent::down(w), KeyEvent::up(w)]
        );
        // Nothing is held any more.
        release_on_exit(&panel);
        assert_eq!(panel.lock().unwrap().input().recorded().len(), 2);
    }

    /// `farm` loops F every second.
    const LOOP_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: farm, position: { row: 0, col: 0 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    /// A panel on `LOOP_TEMPLATE` whose loops go to `background`.
    fn loop_panel(
        background: &Arc<RecordingBackground>,
    ) -> Mutex<Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>> {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(LOOP_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            panel::PANEL_SIZE,
        )
        .expect("the template loads");
        panel.set_background(Arc::clone(background) as Arc<dyn Background>);
        Mutex::new(panel)
    }

    fn press_farm<I, P, C, S>(panel: &Mutex<Panel<I, P, C, S>>)
    where
        I: InputSender,
        P: GameKeybindProvider,
        C: Clock,
        S: ConfigStore,
    {
        let mut panel = panel.lock().unwrap();
        let seen = panel.render().view.key;
        panel.press("farm", &seen, false, Gesture::Tap).unwrap();
    }

    #[test]
    fn the_exit_stops_the_loops() {
        let background = Arc::new(RecordingBackground::new());
        let panel = loop_panel(&background);
        press_farm(&panel);

        // The loop is told to stop, then every loop is waited for.
        release_on_exit(&panel);
        assert_eq!(background.stopped(), vec![ComponentId::new("farm")]);
        assert_eq!(background.stops_of_all(), 1);
        // The panel is let go before the wait.
        assert!(panel.try_lock().is_ok());
    }

    #[test]
    fn a_failed_loop_is_forgotten_and_told() {
        let background = Arc::new(RecordingBackground::new());
        let panel = loop_panel(&background);
        let watching = Watching::new(Arc::new(|| {}));
        let failed = watching.listen(PanelId::Screen);
        let emitted = std::cell::Cell::new(0);
        let forget = || {
            let ids = watching.failed(&PanelId::Screen);
            forget_loops(&panel, &ids, || emitted.set(emitted.get() + 1));
        };
        let farm = ComponentId::new("farm");
        let active = |panel: &Mutex<Panel<_, _, _, _>>| {
            let view = serde_json::to_value(panel.lock().unwrap().render()).unwrap();
            view["view"]["page"]["components"][0].get("active").cloned()
        };

        // Nothing failed: nothing told.
        forget();
        assert_eq!(emitted.get(), 0);

        press_farm(&panel);
        assert!(active(&panel).is_some());
        // The loop failed: it is forgotten and the view told once, for two reports.
        failed.send(farm.clone()).unwrap();
        failed.send(farm.clone()).unwrap();
        forget();
        assert_eq!(emitted.get(), 1);
        assert_eq!(active(&panel), None);
        // A report of a loop no longer shown tells nothing.
        failed.send(farm).unwrap();
        forget();
        assert_eq!(emitted.get(), 1);
        // Nothing went to the keys: the background let go of them.
        assert_eq!(panel.lock().unwrap().input().recorded(), vec![]);
    }

    /// A keyboard that refuses the next sends, as many as it is told.
    #[derive(Clone, Default)]
    struct Refuses {
        keyboard: FakeKeyboard,
        times: Arc<AtomicUsize>,
    }

    impl InputSender for Refuses {
        fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
            let left = self.times.load(Ordering::SeqCst);
            if left > 0 {
                self.times.store(left - 1, Ordering::SeqCst);
                self.keyboard.refuse_next(0);
            }
            self.keyboard.emit(events)
        }
    }

    /// The panel forgets a key that does not go up, so the end asks who sends.
    #[test]
    fn the_exit_lets_go_of_a_key_that_was_refused() {
        let input = Refuses::default();
        let hub = KeyHub::new(input.clone());
        let id = PanelId::Screen;
        let panel = Panel::new(
            &TemplatePackage::single_file(HOLD_TEMPLATE),
            StaticKeybindProvider::demo(),
            hub.sender(id.clone()),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            panel::PANEL_SIZE,
        )
        .expect("the template loads");
        let panel = Mutex::new(panel);
        {
            let mut panel = panel.lock().unwrap();
            let seen = panel.render().view.key;
            panel.press("run", &seen, false, Gesture::Tap).unwrap();
        }
        assert_eq!(input.keyboard.down(), [17]);

        // As it lets go of everything, twice.
        input.times.store(2, Ordering::SeqCst);
        leave(&hub, &id, &panel);
        assert_eq!(input.times.load(Ordering::SeqCst), 0);
        assert!(input.keyboard.down().is_empty());
    }

    /// The loops of a panel send as that panel, and say to it that they failed.
    #[test]
    fn the_loops_of_a_panel_are_its_own() {
        let keyboard = FakeKeyboard::new();
        let hub = KeyHub::new(keyboard.clone());
        let device = PanelId::Device(DeviceId::new(&"0a".repeat(16)).unwrap());
        let (woken, wakes) = mpsc::channel();
        let woken = Mutex::new(woken);
        let watching = Watching::new(Arc::new(move || {
            let _ = woken.lock().unwrap().send(());
        }));
        let of_screen = watching.background(&hub, PanelId::Screen);
        let of_device = watching.background(&hub, device.clone());
        let w = ScanCode(17);
        let job = || LoopJob {
            plan: Plan {
                ops: vec![TimedOp {
                    at: Duration::ZERO,
                    op: Op::Emit(vec![KeyEvent::down(w), KeyEvent::up(w)]),
                }],
                on_success: vec![],
            },
            every: Duration::from_secs(3600),
        };

        // W is of the device: a loop of its own lifts it, and one of the
        // screen does not.
        hub.sender(device.clone())
            .emit(&[KeyEvent::down(w)])
            .unwrap();
        of_screen.start(ComponentId::new("spin"), job());
        keyboard.until("the round of the screen", |sent| sent.len() == 2);
        assert_eq!(keyboard.down(), [17]);
        of_device.start(ComponentId::new("spin"), job());
        keyboard.until("the round of the device", |sent| sent.len() == 3);
        assert!(keyboard.down().is_empty());

        keyboard.refuse_next(0);
        of_device.start(ComponentId::new("farm"), job());
        wakes
            .recv_timeout(FakeKeyboard::PATIENCE)
            .expect("it wakes the thread");
        assert_eq!(watching.failed(&PanelId::Screen), []);
        assert_eq!(watching.failed(&device), [ComponentId::new("farm")]);
        assert_eq!(watching.failed(&device), []);
        of_screen.stop_all();
        of_device.stop_all();
    }
}
