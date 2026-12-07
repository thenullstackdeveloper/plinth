//! Tauri commands: thin input adapters. They lock the managed panel, call it
//! and translate errors to strings; `press` first asks the [`PressGate`],
//! which can answer without the lock. No logic lives here.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion};
use plinth_application::{Clock, ConfigStore, CursorKeeper, GameKeybindProvider, InputSender};
use plinth_domain::Gesture;
use plinth_infra::clock::SystemClock;
use plinth_infra::config_fs::FsConfigStore;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, Runtime, State};

use crate::displays::place_panel_at;
use crate::panel::{
    layout_name, motion_name, GestureDto, NavIntentDto, Panel, PanelError, RenderView,
};
use crate::press_gate::PressGate;
use crate::tray::{rebuild_templates_menu, template_label};
use crate::window::{
    fit_settings_height, monitor_infos, panel_size, placement, settings_window_spec, MonitorInfo,
    SETTINGS_WINDOW_LABEL,
};

/// The input adapter of the running platform. Only Windows sends real keys;
/// elsewhere the panel logs them.
#[cfg(target_os = "windows")]
pub type Sender = plinth_infra::input_windows::WindowsInputSender;
#[cfg(not(target_os = "windows"))]
pub type Sender = plinth_infra::input_log::LogInputSender<std::io::Stderr>;

#[cfg(target_os = "windows")]
pub fn platform_sender() -> Sender {
    plinth_infra::input_windows::WindowsInputSender::new()
}

#[cfg(not(target_os = "windows"))]
pub fn platform_sender() -> Sender {
    plinth_infra::input_log::stderr()
}

/// Event telling the UI the panel changed outside a command (a template
/// picked in the tray), so it asks for the view again. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const PANEL_CHANGED_EVENT: &str = "panel-changed";

/// Event telling the UI a template picked in the tray did not load, so it
/// shows why on the error card. The panel keeps its template. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const TEMPLATE_ERROR_EVENT: &str = "template-error";

/// What [`TEMPLATE_ERROR_EVENT`] carries: the template's label in the tray
/// menu, without `(invalid)`, and the reason it did not load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateErrorPayload {
    pub name: String,
    pub message: String,
}

/// The panel as the app manages it. The same type is used in `manage` and in
/// every `State`.
pub type AppPanel = Panel<Sender, StaticKeybindProvider, SystemClock, FsConfigStore>;

#[tauri::command]
pub fn render_state(panel: State<'_, Mutex<AppPanel>>) -> Result<RenderView, String> {
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(panel.render())
}

/// Image id → `data:` URI of the template on screen. The UI asks for it
/// before `render_state`, at start and on every `panel-changed`, so the view
/// itself only carries ids.
#[tauri::command]
pub fn template_images(
    panel: State<'_, Mutex<AppPanel>>,
) -> Result<BTreeMap<String, String>, String> {
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(panel.template_images())
}

/// A press on `component_id`, made on the view `view_key` (its key in
/// transport form). Answers with the view of [`Panel::answer_press`]. A quit
/// ends the app. `touch` says a finger made it, and then the pointer is put
/// back before the keys; the UI sends it only when `true`. `gesture` says a
/// long press or a double tap made it; the UI sends it only then, and a
/// press without it is a tap. While a press on a
/// button that blocks the others runs, the [`PressGate`] drops this one: it
/// sends nothing and answers `None` at once, and the UI keeps its view.
#[tauri::command]
pub async fn press(
    component_id: String,
    view_key: String,
    touch: Option<bool>,
    gesture: Option<GestureDto>,
    panel: State<'_, Mutex<AppPanel>>,
    gate: State<'_, PressGate>,
    app: AppHandle,
) -> Result<Option<RenderView>, String> {
    let answer = gate.run(
        panel.inner(),
        |p| p.blocks_other_presses(&component_id),
        |p| {
            p.answer_press(
                &component_id,
                &view_key,
                touch.unwrap_or(false),
                gesture.map_or(Gesture::Tap, Gesture::from),
            )
        },
    )?;
    let Some(answer) = answer else {
        return Ok(None);
    };
    let answer = answer.map_err(|e| e.to_string())?;
    if answer.quit {
        app.exit(0);
    }
    Ok(Some(answer.view))
}

/// What [`touch_ended`] does: puts the pointer back where it was before the
/// fingers touched the panel.
pub fn restore_after_touch(keeper: &dyn CursorKeeper) {
    keeper.restore();
}

/// The last finger left the panel: the UI calls it a moment after, so the
/// pointer goes back where it was after a swipe, a touch between the keys or
/// a refused press too. It does not take the panel's lock, which a press
/// holds through the waits of a macro.
#[tauri::command]
pub fn touch_ended(keeper: State<'_, Arc<dyn CursorKeeper>>) {
    restore_after_touch(keeper.as_ref());
}

/// A change of view the UI asks for, such as a swipe's next page. Answers
/// with the view of [`Panel::answer_navigate`].
#[tauri::command]
pub async fn navigate(
    intent: NavIntentDto,
    panel: State<'_, Mutex<AppPanel>>,
) -> Result<RenderView, String> {
    let mut panel = panel.lock().map_err(|e| e.to_string())?;
    panel.answer_navigate(&intent).map_err(|e| e.to_string())
}

/// A display the settings list, and choose by its `id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DisplayDto {
    /// The system's name (`\\.\DISPLAY2`), or `None` when it has none: such
    /// a display cannot be saved, so the settings show it disabled.
    pub id: Option<String>,
    pub label: String,
    pub primary: bool,
}

/// The display settings as the UI reads them: where the panel goes, the
/// side of its keys, how the page lays them out and how the panel moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySettingsDto {
    pub monitor: Option<String>,
    pub full_screen: bool,
    /// `"small"`, `"medium"` or `"large"`, as [`key_size_name`] names it.
    pub key_size: &'static str,
    /// `"fill"` or `"fixed"`, as [`layout_name`] names it.
    pub layout: &'static str,
    /// `"always"`, `"system"` or `"reduced"`, as [`motion_name`] names it.
    pub motion: &'static str,
}

impl DisplaySettingsDto {
    /// The settings `panel` has now.
    pub fn of<I, P, C, S>(panel: &Panel<I, P, C, S>) -> Self
    where
        I: InputSender,
        P: GameKeybindProvider,
        C: Clock,
        S: ConfigStore,
    {
        let display = panel.display();
        Self {
            monitor: display.monitor.clone(),
            full_screen: display.full_screen,
            key_size: key_size_name(panel.key_size()),
            layout: layout_name(panel.layout()),
            motion: motion_name(panel.motion()),
        }
    }
}

/// How the UI names a key size.
pub fn key_size_name(key: KeySize) -> &'static str {
    match key {
        KeySize::Small => "small",
        KeySize::Medium => "medium",
        KeySize::Large => "large",
    }
}

/// The key size the UI names `name`, or `None` for a name it never sends.
pub fn parse_key_size(name: &str) -> Option<KeySize> {
    match name {
        "small" => Some(KeySize::Small),
        "medium" => Some(KeySize::Medium),
        "large" => Some(KeySize::Large),
        _ => None,
    }
}

/// The layout the UI names `name`, or `None` for a name it never sends.
pub fn parse_layout(name: &str) -> Option<Layout> {
    match name {
        "fill" => Some(Layout::Fill),
        "fixed" => Some(Layout::FixedKeys),
        _ => None,
    }
}

/// The motion the UI names `name`, or `None` for a name it never sends.
pub fn parse_motion(name: &str) -> Option<Motion> {
    match name {
        "always" => Some(Motion::Always),
        "system" => Some(Motion::System),
        "reduced" => Some(Motion::Reduced),
        _ => None,
    }
}

/// How the settings name the display `m`, the `index`-th of the list:
/// `DISPLAY2 · 2560×1440`, its name without the `\\.\` of Windows and its
/// physical resolution, with ` (primary)` for the primary one. One without a
/// name is `Display <n>`, counting from 1.
pub fn display_label(m: &MonitorInfo, index: usize) -> String {
    let name = match m.id.as_deref() {
        Some(id) => id.strip_prefix(r"\\.\").unwrap_or(id).to_string(),
        None => format!("Display {}", index + 1),
    };
    let primary = if m.primary { " (primary)" } else { "" };
    format!("{name} · {}×{}{primary}", m.width, m.height)
}

/// The system's displays, as [`monitor_infos`] reads them.
pub(crate) fn system_monitors<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<MonitorInfo>, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let primary = app.primary_monitor().map_err(|e| e.to_string())?;
    Ok(monitor_infos(&monitors, primary.as_ref()))
}

/// The displays connected now, in the system's order.
#[tauri::command]
pub async fn list_displays(app: AppHandle) -> Result<Vec<DisplayDto>, String> {
    Ok(system_monitors(&app)?
        .iter()
        .enumerate()
        .map(|(index, m)| DisplayDto {
            id: m.id.clone(),
            label: display_label(m, index),
            primary: m.primary,
        })
        .collect())
}

/// The display the panel goes on, as saved.
#[tauri::command]
pub fn display_settings(panel: State<'_, Mutex<AppPanel>>) -> Result<DisplaySettingsDto, String> {
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(DisplaySettingsDto::of(&panel))
}

/// Why a display or a key size was refused: the template on screen, named
/// by its label in the tray menu (`template`'s key, or `None` for the
/// embedded default), does not fit the panel with it, for `error`'s reason.
/// `what` is what was refused: `"display"` or `"key size"`.
pub fn does_not_fit_message(template: Option<&str>, error: &PanelError, what: &str) -> String {
    let name = template.map_or("desktop", template_label);
    let reason = match error {
        PanelError::Template(reason) | PanelError::Action(reason) => reason.clone(),
        PanelError::Blocked(refusal) => refusal.to_string(),
    };
    format!("`{name}` does not fit this {what}: {reason}")
}

/// Saves the user's choice of display and moves the panel window there at
/// once, if the template on screen fits the size the panel has there. Then
/// the templates menu is checked against that size and the UI redraws.
/// Answers with the settings as saved. If the template does not fit, it
/// answers why, and nothing moves or is saved.
///
/// The displays are read and the window is moved without the panel's lock:
/// both wait for the main thread, which may itself be waiting for that lock
/// (a pick in the tray).
#[tauri::command]
pub async fn set_display_settings(
    monitor: Option<String>,
    full_screen: bool,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "the panel window is gone".to_string())?;
    let monitors = system_monitors(&app)?;
    let choice = DisplayPrefs {
        monitor,
        full_screen,
    };
    let (target, saved) = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        if let Err(e) = panel.set_size(panel_size(&choice, &monitors)) {
            return Err(does_not_fit_message(panel.template_name(), &e, "display"));
        }
        panel.set_display(choice);
        rebuild_templates_menu(&app, &panel);
        (
            placement(panel.display(), &monitors),
            DisplaySettingsDto::of(&panel),
        )
    };
    place_panel_at(&window, &target).map_err(|e| e.to_string())?;
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Takes the key size the user chose, `"small"`, `"medium"` or `"large"`,
/// if the template on screen fits the panel with it: it is saved, the
/// templates menu is checked against it and the UI redraws. Answers with the
/// settings as saved. If the template does not fit, it answers why, and
/// nothing changes or is saved.
#[tauri::command]
pub async fn set_key_size(
    key_size: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let key = parse_key_size(&key_size).ok_or_else(|| format!("unknown key size `{key_size}`"))?;
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        if let Err(e) = panel.set_key_size(key) {
            return Err(does_not_fit_message(panel.template_name(), &e, "key size"));
        }
        rebuild_templates_menu(&app, &panel);
        DisplaySettingsDto::of(&panel)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Takes the layout the user chose, `"fill"` or `"fixed"`, saves it and
/// redraws the panel. It is never refused for the template on screen: both
/// layouts check it against the same key size. Answers with the settings as
/// saved.
#[tauri::command]
pub async fn set_layout(
    layout: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let layout = parse_layout(&layout).ok_or_else(|| format!("unknown layout `{layout}`"))?;
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_layout(layout);
        DisplaySettingsDto::of(&panel)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Takes how the user wants the panel to move, `"always"`, `"system"` or
/// `"reduced"`, saves it and redraws the panel. It is never refused: it
/// changes how the panel moves, not what it holds. Answers with the settings
/// as saved.
#[tauri::command]
pub async fn set_motion(
    motion: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let motion = parse_motion(&motion).ok_or_else(|| format!("unknown motion `{motion}`"))?;
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_motion(motion);
        DisplaySettingsDto::of(&panel)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Sizes the settings window to `height`, its content's height in logical
/// pixels as the UI measures it, as [`fit_settings_height`] says for the
/// display it is on (the primary one if that cannot be told), and centres it
/// there. The width stays the one it opens with.
#[tauri::command]
pub async fn fit_settings_window(height: f64, app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(SETTINGS_WINDOW_LABEL)
        .ok_or_else(|| "the settings window is gone".to_string())?;
    let monitor = match window.current_monitor().map_err(|e| e.to_string())? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor().map_err(|e| e.to_string())?,
    }
    .ok_or_else(|| "no display to fit the settings window on".to_string())?;
    let work_area = f64::from(monitor.work_area().size.height) / monitor.scale_factor();
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let outer = window.outer_size().map_err(|e| e.to_string())?.height;
    let inner = window.inner_size().map_err(|e| e.to_string())?.height;
    let frame = f64::from(outer.saturating_sub(inner)) / scale;
    window
        .set_size(LogicalSize::new(
            settings_window_spec().width,
            fit_settings_height(height, work_area, frame),
        ))
        .map_err(|e| e.to_string())?;
    window.center().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{PANEL_SIZE, WOW_DEFAULT_KEYS_TEMPLATE};
    use plinth_application::testing::{
        FakeClock, FakeCursorKeeper, FakeInputSender, InMemoryConfigStore,
    };
    use plinth_infra::template_dir::TemplatePackage;

    #[test]
    fn touch_ended_restores_the_cursor() {
        let keeper = FakeCursorKeeper::new();
        restore_after_touch(&keeper);
        assert_eq!(keeper.restores(), 1);
    }

    #[test]
    fn template_error_payload_serializes_name_and_message() {
        let payload = TemplateErrorPayload {
            name: "broken".into(),
            message: "boom".into(),
        };
        assert_eq!(
            serde_json::to_string(&payload).unwrap(),
            r#"{"name":"broken","message":"boom"}"#
        );
    }

    fn monitor(id: Option<&str>, width: u32, height: u32, primary: bool) -> MonitorInfo {
        MonitorInfo {
            id: id.map(str::to_string),
            x: 0,
            y: 0,
            width,
            height,
            scale: 1.0,
            primary,
        }
    }

    #[test]
    fn display_labels_drop_the_prefix_and_mark_the_primary() {
        assert_eq!(
            display_label(&monitor(Some(r"\\.\DISPLAY1"), 1920, 1080, true), 0),
            "DISPLAY1 · 1920×1080 (primary)"
        );
        assert_eq!(
            display_label(&monitor(Some(r"\\.\DISPLAY2"), 2560, 1440, false), 1),
            "DISPLAY2 · 2560×1440"
        );
        assert_eq!(
            display_label(&monitor(None, 800, 600, false), 2),
            "Display 3 · 800×600"
        );
    }

    #[test]
    fn a_refused_display_names_the_template_and_the_reason() {
        let error = PanelError::Template(
            "the theme does not fit the panel: page grid width needs 736px but only 725px are available".into(),
        );
        assert_eq!(
            does_not_fit_message(Some("builtin:wow-demo.yaml"), &error, "display"),
            "`wow-demo` does not fit this display: the theme does not fit the panel: page grid width needs 736px but only 725px are available"
        );
        assert_eq!(
            does_not_fit_message(None, &error, "display"),
            "`desktop` does not fit this display: the theme does not fit the panel: page grid width needs 736px but only 725px are available"
        );
        assert_eq!(
            does_not_fit_message(Some("builtin:wow-demo.yaml"), &error, "key size"),
            "`wow-demo` does not fit this key size: the theme does not fit the panel: page grid width needs 736px but only 725px are available"
        );
    }

    #[test]
    fn display_settings_serialize_in_camel_case() {
        let settings = DisplaySettingsDto {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
            key_size: "large",
            layout: "fixed",
            motion: "reduced",
        };
        assert_eq!(
            serde_json::to_string(&settings).unwrap(),
            r#"{"monitor":"\\\\.\\DISPLAY2","fullScreen":true,"keySize":"large","layout":"fixed","motion":"reduced"}"#
        );
    }

    #[test]
    fn display_settings_carry_the_key_size() {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE),
            StaticKeybindProvider::wow_defaults(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        assert_eq!(
            serde_json::to_string(&DisplaySettingsDto::of(&panel)).unwrap(),
            r#"{"monitor":null,"fullScreen":false,"keySize":"small","layout":"fill","motion":"always"}"#
        );
        panel.set_key_size(KeySize::Medium).unwrap();
        assert_eq!(DisplaySettingsDto::of(&panel).key_size, "medium");
    }

    #[test]
    fn display_settings_carry_the_layout() {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE),
            StaticKeybindProvider::wow_defaults(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        assert_eq!(
            serde_json::to_string(&DisplaySettingsDto::of(&panel)).unwrap(),
            r#"{"monitor":null,"fullScreen":false,"keySize":"small","layout":"fill","motion":"always"}"#
        );
        panel.set_layout(Layout::FixedKeys);
        assert_eq!(DisplaySettingsDto::of(&panel).layout, "fixed");
    }

    #[test]
    fn layouts_are_named_as_the_ui_sends_them() {
        for (layout, name) in [(Layout::Fill, "fill"), (Layout::FixedKeys, "fixed")] {
            assert_eq!(layout_name(layout), name);
            assert_eq!(parse_layout(name), Some(layout));
        }
        assert_eq!(parse_layout("grid"), None);
    }

    #[test]
    fn display_settings_carry_the_motion() {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE),
            StaticKeybindProvider::wow_defaults(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        assert_eq!(
            serde_json::to_string(&DisplaySettingsDto::of(&panel)).unwrap(),
            r#"{"monitor":null,"fullScreen":false,"keySize":"small","layout":"fill","motion":"always"}"#
        );
        panel.set_motion(Motion::Reduced);
        assert_eq!(DisplaySettingsDto::of(&panel).motion, "reduced");
    }

    #[test]
    fn motions_are_named_as_the_ui_sends_them() {
        for (motion, name) in [
            (Motion::Always, "always"),
            (Motion::System, "system"),
            (Motion::Reduced, "reduced"),
        ] {
            assert_eq!(motion_name(motion), name);
            assert_eq!(parse_motion(name), Some(motion));
        }
        assert_eq!(parse_motion("fast"), None);
    }

    #[test]
    fn key_sizes_are_named_as_the_ui_sends_them() {
        for (key, name) in [
            (KeySize::Small, "small"),
            (KeySize::Medium, "medium"),
            (KeySize::Large, "large"),
        ] {
            assert_eq!(key_size_name(key), name);
            assert_eq!(parse_key_size(name), Some(key));
        }
        assert_eq!(parse_key_size("huge"), None);
    }
}
