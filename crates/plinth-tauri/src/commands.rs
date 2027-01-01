//! Tauri commands: thin input adapters. They lock the managed panel, call it
//! and translate errors to strings; `press` first asks the [`PressGate`],
//! which can answer without the lock, and `release_press` never does. No
//! logic lives here.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::ports::{
    ApplicationsStore, DisplayPrefs, KeySize, KeyStateReader, Launchers, Layout, Motion,
    MovingPictures,
};
use plinth_application::theme_css::theme_vars;
use plinth_application::{
    AppFollow, Association, Clock, ColourNote, ConfigStore, CursorKeeper, DisplayNames,
    GameKeybindProvider, HubSender, InputError, InputSender, KeyEvent, WidgetNote,
};
use plinth_domain::theme::ThemeName;
use plinth_domain::{
    contrast_failures, key_capacity_with, ContrastFailure, Gesture, GridSize, LanguageTag,
    PanelSize, SidebarSide, WidgetName,
};
use plinth_infra::clock::SystemClock;
use plinth_infra::design_tokens::embedded_catalog;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::launchers::TableLaunchers;
#[cfg(feature = "test-mode")]
use plinth_infra::record::{Record, RecordedLaunchers};
use plinth_infra::template_head::{head_of, TemplateHead};
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewWindow};

use crate::applications::{
    app_on_panel, associations_of, catch_up_apart, pick_in_turn, pick_on, settle_apart, wanted_now,
    Picked,
};
use crate::displays::{
    follow_switch, in_turn, place_panel_at, placed, platform_display_names, PanelPlace,
};
use crate::editor::{asks_first, AfterClose};
use crate::import::{
    accept_import, cancel_and_close, save_import_report, summary_of, ImportDoneDto, ImportState,
    ImportSummaryDto,
};
use crate::panel::{
    layout_name, level_name, motion_name, moving_pictures_name, slow_pictures, unlocking, Answer,
    GestureDto, NavIntentDto, Panel, PicturesToSlow, RenderView, StartupError,
};
use crate::panels::{Changed, Panels};
use crate::press_gate::PressGate;
use crate::readings::READINGS_CHANGED_EVENT;
use crate::say::{language_now, Failure, Label, Language, ReasonDto, UiLanguage};
use crate::templates::{
    check_template, choose_for_display, parse_template_key, title_in, told_apart, unread, Refusal,
    TemplateFolders, TemplateRefusal, TemplateSource, BUILTIN_PREFIX,
};
use crate::tray::{keys_in, marked, rebuild_templates_menu};
use crate::window::{
    grow_settings_window, monitor_infos, panel_size, placement, retitle, turn_of, MonitorInfo,
};

/// The input adapter of the running platform. Only Windows sends real keys;
/// elsewhere the panel logs them.
#[cfg(target_os = "windows")]
type SystemSender = plinth_infra::input_windows::WindowsInputSender;
#[cfg(not(target_os = "windows"))]
type SystemSender = plinth_infra::input_log::LogInputSender<std::io::Stderr>;

#[cfg(target_os = "windows")]
fn system_sender() -> SystemSender {
    plinth_infra::input_windows::WindowsInputSender::new()
}

#[cfg(not(target_os = "windows"))]
fn system_sender() -> SystemSender {
    plinth_infra::input_log::stderr()
}

/// The reader of the keyboard of the running platform. Only Windows reads
/// it; elsewhere every key reads down, so a hold never goes off by itself.
#[cfg(target_os = "windows")]
fn system_key_state() -> Arc<dyn KeyStateReader> {
    Arc::new(plinth_infra::key_state_windows::WindowsKeyState::new())
}

#[cfg(not(target_os = "windows"))]
fn system_key_state() -> Arc<dyn KeyStateReader> {
    Arc::new(plinth_infra::key_state::NullKeyState)
}

/// Where the keys of the panel go: the system, or the record of a test
/// build.
pub enum Sender {
    System(SystemSender),
    #[cfg(feature = "test-mode")]
    Record(Record),
}

impl InputSender for Sender {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        match self {
            Self::System(sender) => sender.emit(events),
            #[cfg(feature = "test-mode")]
            Self::Record(record) => record.emit(events),
        }
    }
}

/// Where everything the panel does outside itself goes: the keys, the
/// launchers it opens, and the keyboard it reads back. The system, or, only
/// in a test build, a record. One place decides it, so nothing reaches the
/// system by a way of its own.
#[derive(Clone, Default)]
pub struct Outputs {
    #[cfg(feature = "test-mode")]
    record: Option<Record>,
}

impl Outputs {
    /// Everything is written down in `record`, and nothing is sent or opened.
    #[cfg(feature = "test-mode")]
    pub fn recorded(record: Record) -> Self {
        Self {
            record: Some(record),
        }
    }

    /// Where the keys go. Only the `KeyHub` has one: the panels and their loops
    /// send through it.
    pub fn sender(&self) -> Sender {
        #[cfg(feature = "test-mode")]
        if let Some(record) = &self.record {
            return Sender::Record(record.clone());
        }
        Sender::System(system_sender())
    }

    /// What tells whether a key held is still down. A key only written down
    /// never is for the system, which would let every hold go.
    pub fn key_state(&self) -> Arc<dyn KeyStateReader> {
        #[cfg(feature = "test-mode")]
        if self.record.is_some() {
            return Arc::new(plinth_infra::key_state::NullKeyState);
        }
        system_key_state()
    }

    /// What the buttons open, as `launchers` shows them.
    pub fn launchers(&self, launchers: TableLaunchers) -> Arc<dyn Launchers> {
        #[cfg(feature = "test-mode")]
        if let Some(record) = &self.record {
            return Arc::new(RecordedLaunchers::new(launchers, record.clone()));
        }
        Arc::new(launchers)
    }
}

/// Event telling the UI the panel changed outside a command (a template
/// picked in the tray), so it asks for the view again. It carries
/// [`ONLY_LANGUAGE`] when only the language of what it shows did. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const PANEL_CHANGED_EVENT: &str = "panel-changed";

/// What [`PANEL_CHANGED_EVENT`] carries when the panel is the same one in
/// another language, so a notice on it stays. Same text in
/// `ui/src/adapters/panelApi.ts`.
pub const ONLY_LANGUAGE: &str = "language";

/// Event telling Plinth settings something it shows changed outside it, so it
/// reads it again: a press on the panel changed the mouse guard or the
/// sidebar's side, the displays changed, or the templates were read again.
/// Same name in `ui/src/adapters/panelApi.ts`.
pub const SETTINGS_CHANGED_EVENT: &str = "settings-changed";

/// Event telling the UI a template picked in the tray did not load, so it
/// shows why on the error card. The panel keeps its template. One that was not
/// all deleted once the settings were closed is told with it too. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const TEMPLATE_ERROR_EVENT: &str = "template-error";

/// What [`TEMPLATE_ERROR_EVENT`] carries: the template's label in the tray
/// menu, without `(invalid)`, and the reason it did not load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateErrorPayload {
    pub name: String,
    pub message: String,
    /// The reason in English, when it is said in another language.
    pub original: Option<String>,
    /// Of one that was not all deleted: the applications that still have it, if it is
    /// gone. The rest say nothing of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleting: Option<Vec<String>>,
}

/// The panel as the app manages it. The same type is used in `manage` and in
/// every `State`.
pub type AppPanel =
    Panel<HubSender<Sender>, StaticKeybindProvider, SystemClock, Box<dyn ConfigStore + Send>>;

#[tauri::command]
pub fn render_state(
    shown: Option<u64>,
    panel: State<'_, Mutex<AppPanel>>,
    window: tauri::WebviewWindow,
) -> Result<RenderView, String> {
    let mut panel = panel.lock().map_err(|e| e.to_string())?;
    // Plinth settings asks for it too, to draw it small.
    if window.label() == "main" {
        panel.view_asked(shown);
    }
    Ok(panel.render())
}

/// What did not load when Plinth started, for the error card, once: the last
/// template first, then `launchers.json`. The UI asks as it starts, since
/// nothing could tell it then; the tray tells with [`TEMPLATE_ERROR_EVENT`].
/// With the panel off this computer it is for Plinth settings, whenever they are
/// opened.
#[tauri::command]
pub fn startup_errors(
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Vec<TemplateErrorPayload>, String> {
    let mut panel = panel.lock().map_err(|e| e.to_string())?;
    let language = language_now(&app);
    let errors = errors_for(&mut panel, window.label());
    Ok(errors.iter().map(|error| error.card(language)).collect())
}

/// What `startup_errors` gives the window `asks`: with `panel` off this computer,
/// nothing to its own window, which nobody sees, so they are there for Plinth
/// settings.
fn errors_for<I, P, C, S>(panel: &mut Panel<I, P, C, S>, asks: &str) -> Vec<StartupError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    if asks == "main" && !panel.is_on_screen() {
        return Vec::new();
    }
    panel.take_startup_errors()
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

/// The drawing of each look of the widgets, as SVG, by its key:
/// `performance-meter/radar`. The UI asks for it at start and on every
/// `panel-changed`, and not with each reading.
#[tauri::command]
pub fn widget_looks(panel: State<'_, Mutex<AppPanel>>) -> BTreeMap<String, String> {
    let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
    panel.widget_looks()
}

/// What the UI sends from a button: a press by a gesture, or the end of
/// the repeat a press with [`Gesture::Down`] started.
#[derive(Debug, Clone, Copy)]
pub enum ButtonInput<'a> {
    /// A press on `component_id`, made on the view `view_key`, as
    /// [`Panel::answer_press`] takes it.
    Press {
        component_id: &'a str,
        view_key: &'a str,
        touch: bool,
        gesture: Gesture,
        /// Whether the panel asked and the user said yes.
        confirmed: bool,
    },
    /// The pointer that went down on `component_id` lifted, left it or was
    /// cancelled.
    Release { component_id: &'a str },
}

/// What [`press`] and [`release_press`] do, apart from Tauri. A press asks
/// `gate` first: while a press on a button that blocks the others runs, it
/// is dropped, sends nothing and answers `None` at once. Then, until the UI has
/// asked for the view of a template that has just come up, a press was made
/// on the one before: it sends nothing and answers with the view there is. A
/// press whose answer names a launcher opens it with [`Panel::launchers`] once the
/// panel is let go, so the panel keeps answering while the application
/// starts; a launcher that does not open is the press's error. A press that
/// quits answers so only if it is `confirmed`; otherwise it answers the view,
/// and is no error. A release
/// never asks the gate: it waits for the panel's lock, which such a press
/// holds, and then stops the repeat, as [`Panel::answer_release`] does, so a
/// repeat never goes on sending because its release came during a long
/// press. A poisoned lock is `Err` with its text, and a press that failed
/// is `Err` with its reason alone, as the error strip shows it.
pub fn answer_button<I, P, C, S>(
    panel: &Mutex<Panel<I, P, C, S>>,
    gate: &PressGate,
    input: ButtonInput<'_>,
    language: UiLanguage,
) -> Result<Option<Answer>, String>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    match input {
        ButtonInput::Press {
            component_id,
            view_key,
            touch,
            gesture,
            confirmed,
        } => {
            let pressed = gate.run(
                panel,
                |p| p.blocks_other_presses(component_id),
                |p| {
                    if !p.is_seen() {
                        // Made on the template that was there before.
                        p.mark_seen();
                        return Ok((Answer::unchanged(p.render()), p.launchers()));
                    }
                    p.answer_press(component_id, view_key, touch, gesture)
                        .map(|answer| {
                            // The panel asks by what it draws, which may no longer be what is here.
                            let quit = answer.quit && confirmed;
                            (Answer { quit, ..answer }, p.launchers())
                        })
                },
            )?;
            let Some(pressed) = pressed else {
                return Ok(None);
            };
            let (answer, launchers) = pressed.map_err(|e| e.reason(language))?;
            // The panel is let go here.
            if let Some(name) = &answer.launch {
                launchers
                    .launch(name)
                    .map_err(|error| language.explain(&Failure::Launch(&error)))?;
            }
            Ok(Some(answer))
        }
        ButtonInput::Release { component_id } => {
            let mut panel = panel.lock().map_err(|e| e.to_string())?;
            Ok(Some(Answer::unchanged(panel.answer_release(component_id))))
        }
    }
}

/// A press on `component_id`, made on the view `view_key` (its key in
/// transport form). Answers with the view of [`Panel::answer_press`]. A quit
/// that is `confirmed` ends the app, and one that is not does nothing: the UI
/// sends the mark only from the answer to its question. And a press that changed the mouse guard or the sidebar's
/// side tells Plinth settings with [`SETTINGS_CHANGED_EVENT`]. `touch` says a finger made it, and then the pointer is put
/// back before the keys; the UI sends it only when `true`. `gesture` says a
/// long press, a double tap or, on a button that repeats, the pointer going
/// down made it; the UI sends it only then, and a press without it is a
/// tap. While a press on a button that blocks the others runs, the
/// [`PressGate`] drops this one: it sends nothing and answers `None` at
/// once, and the UI keeps its view.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn press(
    component_id: String,
    view_key: String,
    touch: Option<bool>,
    gesture: Option<GestureDto>,
    confirmed: Option<bool>,
    panel: State<'_, Mutex<AppPanel>>,
    gate: State<'_, PressGate>,
    app: AppHandle,
) -> Result<Option<RenderView>, String> {
    let answer = answer_button(
        panel.inner(),
        gate.inner(),
        ButtonInput::Press {
            component_id: &component_id,
            view_key: &view_key,
            touch: touch.unwrap_or(false),
            gesture: gesture.map_or(Gesture::Tap, Gesture::from),
            confirmed: confirmed.unwrap_or(false),
        },
        language_now(&app),
    )?;
    let Some(answer) = answer else {
        return Ok(None);
    };
    if answer.quit && !asks_first(&app, AfterClose::Quit) {
        app.exit(0);
    }
    if answer.settings_changed {
        if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, ()) {
            eprintln!("plinth: could not tell the settings they changed: {e}");
        }
    }
    // Unlocked, the panel takes the template of the application in use.
    if answer.lock_changed {
        catch_up_apart(&app);
    }
    Ok(Some(answer.view))
}

/// The pointer that went down on the button `component_id`, which repeats,
/// lifted, left it or was cancelled: its repeat stops. Answers with the
/// view after, as [`answer_button`] says: never dropped by the
/// [`PressGate`], so never `None`.
#[tauri::command]
pub async fn release_press(
    component_id: String,
    panel: State<'_, Mutex<AppPanel>>,
    gate: State<'_, PressGate>,
    app: AppHandle,
) -> Result<Option<RenderView>, String> {
    let answer = answer_button(
        panel.inner(),
        gate.inner(),
        ButtonInput::Release {
            component_id: &component_id,
        },
        language_now(&app),
    )?;
    Ok(answer.map(|answer| answer.view))
}

/// Puts the pointer back where it was before the fingers touched the panel.
pub fn restore_after_touch(keeper: &dyn CursorKeeper) {
    keeper.restore();
}

/// What [`touch_ended`] does, apart from Tauri: puts the pointer back
/// first, without the panel's lock, which a press holds through the waits
/// of a macro; then, with the lock, stops every repeat, for a lift the UI
/// lost, and once the lock is let go calls `emit` if one ran, so the view
/// is asked for again. A poisoned lock is `Err` with its text.
pub fn end_touch<I, P, C, S>(
    keeper: &dyn CursorKeeper,
    panel: &Mutex<Panel<I, P, C, S>>,
    emit: impl Fn(),
) -> Result<(), String>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    restore_after_touch(keeper);
    let stopped = panel.lock().map_err(|e| e.to_string())?.stop_repeats();
    if stopped {
        emit();
    }
    Ok(())
}

/// The last finger left the panel: the UI calls it a moment after, so the
/// pointer goes back where it was after a swipe, a touch between the keys or
/// a refused press too, and every repeat stops, as [`end_touch`] says.
#[tauri::command]
pub async fn touch_ended(
    keeper: State<'_, Arc<dyn CursorKeeper>>,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<(), String> {
    end_touch(keeper.as_ref(), panel.inner(), || {
        if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
            eprintln!("plinth: could not tell the UI the repeats stopped: {e}");
        }
    })
}

/// What [`navigate`] does, apart from Tauri: the view of
/// [`Panel::answer_navigate`], or the reason it failed, as the error strip
/// shows it.
pub fn answer_navigation<I, P, C, S>(
    panel: &Mutex<Panel<I, P, C, S>>,
    intent: &NavIntentDto,
    language: UiLanguage,
) -> Result<RenderView, String>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let mut panel = panel.lock().map_err(|e| e.to_string())?;
    panel
        .answer_navigate(intent)
        .map_err(|e| e.reason(language))
}

/// A change of view the UI asks for, such as a swipe's next page. Answers
/// with the view of [`Panel::answer_navigate`].
#[tauri::command]
pub async fn navigate(
    intent: NavIntentDto,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<RenderView, String> {
    answer_navigation(panel.inner(), &intent, language_now(&app))
}

/// A display the settings draw, and choose by its `id`: its name, and its
/// place and size among the others, in physical pixels.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayDto {
    /// The system's name (`\\.\DISPLAY2`), or `None` when it has none: such
    /// a display cannot be saved, so the settings show it disabled.
    pub id: Option<String>,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// How many of those pixels are one logical pixel: the panel's window is
    /// measured in these.
    pub scale: f64,
    pub primary: bool,
}

/// Where the panel is now, which is not always what is saved: with its
/// display gone, or with no template that fits it, the panel is the window
/// on the primary one. `monitor` is the display's `id`, or `None` when it
/// has none or the panel is not placed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedDto {
    pub monitor: Option<String>,
    pub full_screen: bool,
}

/// The display settings as the UI reads them: where the panel goes, the
/// side of its keys the user chose and the one in use, how the page lays them
/// out, how the panel moves, whether the mouse is kept off it, the side of
/// its sidebar, the grid that fits the panel with the keys in use, the
/// panel's size, and where it really is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySettingsDto {
    pub monitor: Option<String>,
    pub full_screen: bool,
    /// The side the user chose: `"small"`, `"medium"` or `"large"`, as
    /// [`key_size_name`] names it.
    pub key_size: &'static str,
    /// The side the panel uses now ([`Panel::key_in_use`]), named the same.
    pub key_in_use: &'static str,
    /// The sides with which the template on screen fits the panel
    /// ([`Panel::fits_key`]), named the same, from the smallest. They only
    /// count with `"fixed"`, but are the same in both layouts.
    pub keys_that_fit: Vec<&'static str>,
    /// Whether the three sides give the same keys, those of the template's
    /// theme ([`Panel::template_sets_keys`]).
    pub template_sets_keys: bool,
    /// `"fill"` or `"fixed"`, as [`layout_name`] names it.
    pub layout: &'static str,
    /// `"always"`, `"system"` or `"reduced"`, as [`motion_name`] names it.
    pub motion: &'static str,
    /// How much the pictures move, as [`moving_pictures_name`] names it.
    pub moving_pictures: &'static str,
    /// Whether the mouse is kept off the panel while it is full screen on a
    /// display that is not the primary one.
    pub keep_mouse_off: bool,
    /// Whether the windows of other applications are kept off it, with the
    /// same condition.
    pub keep_windows_off: bool,
    /// `"left"` or `"right"`, as [`sidebar_side_name`] names it.
    pub sidebar_side: &'static str,
    /// The rows, and the keys in a row, that fit the panel with the key size
    /// in use and the default theme, as [`key_capacity_with`] counts them.
    pub fit_rows: u16,
    pub fit_cols: u16,
    /// The panel's size, in logical pixels.
    pub panel_width: u16,
    pub panel_height: u16,
    pub placed: PlacedDto,
    /// Whether the panel is shown on this computer.
    pub on_screen: bool,
}

impl DisplaySettingsDto {
    /// The settings `panel` has now, with its window at `placed`.
    pub fn of<I, P, C, S>(panel: &Panel<I, P, C, S>, placed: PlacedDto) -> Self
    where
        I: InputSender,
        P: GameKeybindProvider,
        C: Clock,
        S: ConfigStore,
    {
        let display = panel.display();
        let key_in_use = panel.key_in_use();
        let fit = plinth_infra::design_tokens::embedded_catalog()
            .map_or(GridSize { rows: 1, cols: 1 }, |catalog| {
                key_capacity_with(&catalog.defaults(), panel.size(), key_in_use.px())
            });
        let narrow = |n: u32| u16::try_from(n).unwrap_or(u16::MAX);
        Self {
            monitor: display.monitor.clone(),
            full_screen: display.full_screen,
            key_size: key_size_name(panel.key_size()),
            key_in_use: key_size_name(key_in_use),
            keys_that_fit: [KeySize::Small, KeySize::Medium, KeySize::Large]
                .into_iter()
                .filter(|&key| panel.fits_key(key))
                .map(key_size_name)
                .collect(),
            template_sets_keys: panel.template_sets_keys(),
            layout: layout_name(panel.layout()),
            motion: motion_name(panel.motion()),
            moving_pictures: moving_pictures_name(panel.moving_pictures()),
            keep_mouse_off: panel.keep_mouse_off(),
            keep_windows_off: panel.keep_windows_off(),
            sidebar_side: sidebar_side_name(panel.sidebar_side()),
            fit_rows: narrow(fit.rows),
            fit_cols: narrow(fit.cols),
            panel_width: panel.size().width,
            panel_height: panel.size().height,
            placed,
            on_screen: panel.is_on_screen(),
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

/// How much the pictures move that the UI names `name`, or `None` for a name
/// it never sends.
pub fn parse_moving_pictures(name: &str) -> Option<MovingPictures> {
    match name {
        "quality" => Some(MovingPictures::Quality),
        "balanced" => Some(MovingPictures::Balanced),
        "performance" => Some(MovingPictures::Performance),
        _ => None,
    }
}

/// How the UI names a side of the sidebar.
pub fn sidebar_side_name(side: SidebarSide) -> &'static str {
    match side {
        SidebarSide::Left => "left",
        SidebarSide::Right => "right",
    }
}

/// The side of the sidebar the UI names `name`, or `None` for a name it
/// never sends.
pub fn parse_sidebar_side(name: &str) -> Option<SidebarSide> {
    match name {
        "left" => Some(SidebarSide::Left),
        "right" => Some(SidebarSide::Right),
        _ => None,
    }
}

/// How the settings name the display `m`, the `index`-th of the list, when
/// the system has no name for it: `DISPLAY2`, its id without the `\\.\` of
/// Windows. One without an id is `Display <n>`, counting from 1.
fn display_id_name(m: &MonitorInfo, index: usize, language: UiLanguage) -> String {
    match m.id.as_deref() {
        Some(id) => id.strip_prefix(r"\\.\").unwrap_or(id).to_string(),
        None => language.say(&Label::Display { number: index + 1 }),
    }
}

/// How the settings name each of `monitors`: as the system does in `names`,
/// by id (`ZeroMOD`), and with its id too when another has that name
/// (`LG FHD (DISPLAY6)`). One with no name is its [`display_id_name`].
pub fn display_names(
    monitors: &[MonitorInfo],
    names: &BTreeMap<String, String>,
    language: UiLanguage,
) -> Vec<String> {
    let given: Vec<Option<&str>> = monitors
        .iter()
        .map(|m| {
            let name = names.get(m.id.as_deref()?)?.trim();
            (!name.is_empty()).then_some(name)
        })
        .collect();
    let times = |name: &str| given.iter().filter(|given| **given == Some(name)).count();
    monitors
        .iter()
        .enumerate()
        .map(|(index, m)| {
            let id = display_id_name(m, index, language);
            match given[index] {
                Some(name) if times(name) > 1 => format!("{name} ({id})"),
                Some(name) => name.to_string(),
                None => id,
            }
        })
        .collect()
}

/// `monitors` as the settings draw them, in the same order, named with `names`.
pub fn display_dtos(
    monitors: &[MonitorInfo],
    names: &BTreeMap<String, String>,
    language: UiLanguage,
) -> Vec<DisplayDto> {
    monitors
        .iter()
        .zip(display_names(monitors, names, language))
        .map(|(m, name)| DisplayDto {
            id: m.id.clone(),
            name,
            x: m.x,
            y: m.y,
            width: m.width,
            height: m.height,
            scale: m.scale,
            primary: m.primary,
        })
        .collect()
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
    let names = platform_display_names().names();
    Ok(display_dtos(
        &system_monitors(&app)?,
        &names,
        language_now(&app),
    ))
}

/// Where the panel is now. It reads the displays, which waits for the main
/// thread, so it is asked for without the panel's lock. Without them, the
/// panel counts as not placed.
fn placed_now<R: Runtime>(app: &AppHandle<R>) -> PlacedDto {
    let monitors = system_monitors(app).unwrap_or_default();
    match app.state::<Mutex<PanelPlace>>().lock() {
        Ok(place) => placed(place.target(), &monitors),
        Err(_) => PlacedDto::default(),
    }
}

/// The settings as saved, and where the panel is now.
#[tauri::command]
pub async fn display_settings(
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let placed = placed_now(&app);
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(DisplaySettingsDto::of(&panel, placed))
}

/// Saves the user's choice of display and moves the panel window there at
/// once, if the template on screen fits the size the panel has there. Then
/// the templates menu is checked against that size and the UI redraws.
/// Answers with the settings as saved. If the template does not fit, it
/// answers why, and nothing moves or is saved.
///
/// While an application has its template on the panel, the display is judged
/// by the user's own, as [`choose_for_display`] says.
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
) -> Result<DisplaySettingsDto, ReasonDto> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "the panel window is gone".to_string())?;
    let monitors = system_monitors(&app)?;
    let choice = DisplayPrefs {
        monitor,
        full_screen,
    };
    let folders = app.state::<TemplateFolders>();
    let saved = in_turn(|| -> Result<DisplaySettingsDto, ReasonDto> {
        let wanted = wanted_now(&app);
        let placed = {
            let mut panel = panel.lock().map_err(|e| e.to_string())?;
            let size = panel_size(&choice, &monitors);
            match resize_panel(&folders, wanted.as_deref(), &mut panel, size) {
                Ok(()) => {
                    panel.set_display(choice);
                    panel.follow_monitor(&monitors);
                    rebuild_templates_menu(&app, &panel);
                    let target = placement(panel.display(), &monitors);
                    let saved = DisplaySettingsDto::of(&panel, placed(Some(&target), &monitors));
                    Ok((target, saved))
                }
                Err(why) => Err(why),
            }
        };
        let (target, saved) = placed.map_err(|why| {
            let refusal = why.told(&folders);
            language_now(&app).reason(&Failure::Template(&refusal))
        })?;
        place_panel_at(&window, &target).map_err(|e| e.to_string())?;
        Ok(saved)
    })?;
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    // The template of the application in use may fit now.
    settle_apart(&app);
    Ok(saved)
}

/// Why the panel does not take a display: which template does not go there.
#[derive(Debug)]
pub enum NotResized {
    /// The one on the panel, by its key. Its title is not read here, with the
    /// panel's lock.
    OnPanel(Option<String>, Refusal),
    /// The user's own, or the one that would take its place.
    Other(TemplateRefusal),
}

impl NotResized {
    /// It, for who asked, once the panel is let go.
    pub fn told(self, folders: &TemplateFolders) -> TemplateRefusal {
        match self {
            Self::OnPanel(key, why) => TemplateRefusal::of(folders, key.as_deref(), why),
            Self::Other(refusal) => refusal,
        }
    }
}

/// Gives `panel` the `size` of the display the user picked, or says why it
/// cannot be. What is on screen has to fit; and if an application put it
/// there, the user's own has to, and what is on screen only if the panel is
/// locked, so it cannot change.
pub fn resize_panel<I, P, C, S>(
    folders: &TemplateFolders,
    wanted: Option<&str>,
    panel: &mut Panel<I, P, C, S>,
    size: PanelSize,
) -> Result<(), NotResized>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let keep = |panel: &mut Panel<I, P, C, S>| {
        panel
            .set_size(size)
            .map_err(|why| NotResized::OnPanel(panel.template_name().map(str::to_string), why))
    };
    if !panel.is_for_app() {
        return keep(panel);
    }
    // Refused if the user's own does not fit there, locked or not.
    let template = choose_for_display(folders, wanted, panel.last_template(), size)
        .map_err(NotResized::Other)?;
    if panel.is_locked() {
        return keep(panel);
    }
    let name = template.name.as_deref();
    panel
        .show_for_display(size, name, &template.package)
        .map_err(|why| {
            let title = head_of(&template.package.yaml).title;
            NotResized::Other(TemplateRefusal::titled(name, title, why))
        })?;
    panel.set_for_app(wanted.is_some() && name == wanted);
    Ok(())
}

/// Takes the key size the user chose, `"small"`, `"medium"` or `"large"`,
/// saves it and redraws the panel. It is never refused for the template on
/// screen: where that does not fit it, the panel uses a smaller one. Answers
/// with the settings as saved.
#[tauri::command]
pub async fn set_key_size(
    key_size: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let key = parse_key_size(&key_size).ok_or_else(|| format!("unknown key size `{key_size}`"))?;
    let placed = placed_now(&app);
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_key_size(key);
        DisplaySettingsDto::of(&panel, placed)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Takes the layout the user chose, `"fill"` or `"fixed"`, saves it and
/// redraws the panel. It is never refused: the template on screen fits both
/// layouts. Answers with the settings as saved.
#[tauri::command]
pub async fn set_layout(
    layout: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let layout = parse_layout(&layout).ok_or_else(|| format!("unknown layout `{layout}`"))?;
    let placed = placed_now(&app);
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_layout(layout);
        DisplaySettingsDto::of(&panel, placed)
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
    let placed = placed_now(&app);
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_motion(motion);
        DisplaySettingsDto::of(&panel, placed)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Takes how much the user wants the pictures to move, `"quality"`,
/// `"balanced"` or `"performance"`, saves it and tells the panel to ask for
/// its view again, without its images, which are megabytes. Only the slowed ones
/// that `"balanced"` needs are made then, with the panel let go, and once they
/// are there it asks for all of them: until then it paints those it had. It is
/// never refused. Answers with the settings as saved.
#[tauri::command]
pub async fn set_moving_pictures(
    moving_pictures: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let to = parse_moving_pictures(&moving_pictures)
        .ok_or_else(|| format!("unknown moving pictures `{moving_pictures}`"))?;
    let placed = placed_now(&app);
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_moving_pictures(to);
        DisplaySettingsDto::of(&panel, placed)
    };
    if let Err(e) = app.emit(READINGS_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI how much the pictures move: {e}");
    }
    if slow_pictures(&panel, PicturesToSlow::make) {
        if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
            eprintln!("plinth: could not tell the UI its pictures are slowed: {e}");
        }
    }
    Ok(saved)
}

/// Takes whether the user wants the mouse kept off the panel, saves it and
/// tells the panel, which redraws its mouse button. It is never refused: it
/// changes where the mouse goes, not what the panel holds. Answers with the
/// settings as saved.
#[tauri::command]
pub async fn set_keep_mouse_off(
    on: bool,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let placed = placed_now(&app);
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_keep_mouse_off(on);
        DisplaySettingsDto::of(&panel, placed)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Takes whether the user wants the windows of other applications kept off the
/// panel, saves it and tells the windows of Plinth. It is never refused: it
/// changes where those windows go, not what the panel holds. Answers with the
/// settings as saved.
#[tauri::command]
pub async fn set_keep_windows_off(
    on: bool,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let placed = placed_now(&app);
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_keep_windows_off(on);
        DisplaySettingsDto::of(&panel, placed)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Takes whether the user wants the panel shown on this computer, saves it and
/// puts its window in view or out of it ([`follow_switch`]). Taken off, it lets
/// go of everything first and is unlocked. It is never refused. Answers with the settings as
/// saved; if they could not be, with why, and the settings, told that they
/// changed, read what holds until Plinth closes.
#[tauri::command]
pub async fn set_panel_on_screen(on: bool, app: AppHandle) -> Result<DisplaySettingsDto, String> {
    let panel = app.state::<Mutex<AppPanel>>();
    let unsaved = in_turn(|| -> Result<_, String> {
        let unsaved = panel.lock().map_err(|e| e.to_string())?.set_on_screen(on);
        follow_switch(&app, on);
        Ok(unsaved)
    })?;
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    if let Some(error) = unsaved {
        return Err(language_now(&app).explain(&Failure::Store(&error)));
    }
    let placed = placed_now(&app);
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(DisplaySettingsDto::of(&panel, placed))
}

/// Takes the side the user wants the sidebar on, `"left"` or `"right"`,
/// saves it and redraws the panel. It is never refused: the sidebar fits on
/// either side. Answers with the settings as saved.
#[tauri::command]
pub async fn set_sidebar_side(
    side: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<DisplaySettingsDto, String> {
    let side = parse_sidebar_side(&side).ok_or_else(|| format!("unknown sidebar side `{side}`"))?;
    let placed = placed_now(&app);
    let saved = {
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        panel.set_sidebar_side(side);
        DisplaySettingsDto::of(&panel, placed)
    };
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
    Ok(saved)
}

/// Event telling every window that Plinth speaks another language, with its
/// tag, so it draws its texts again. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const LANGUAGE_CHANGED_EVENT: &str = "language-changed";

/// A language Plinth settings can choose: its tag, and how those who speak
/// it call it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OfferedLanguageDto {
    pub tag: String,
    pub name: String,
}

/// The language as Plinth settings shows it: the one chosen, or `None` for
/// the system's; the tag of the one that would be; and those there are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LanguageSettingsDto {
    pub chosen: Option<String>,
    pub system: String,
    pub offered: Vec<OfferedLanguageDto>,
}

/// What Plinth settings shows of `language`.
pub fn language_settings_of(language: &Language) -> LanguageSettingsDto {
    LanguageSettingsDto {
        // The one it comes to: `es` for an `es-MX` written by hand.
        chosen: language
            .chosen
            .as_ref()
            .and_then(|chosen| UiLanguage::among(std::slice::from_ref(chosen), &language.offered))
            .map(|chosen| chosen.tag().to_string()),
        system: UiLanguage::pick(None, &language.system, &language.offered)
            .tag()
            .to_string(),
        offered: language
            .offered
            .iter()
            .map(|language| OfferedLanguageDto {
                tag: language.tag().to_string(),
                name: language.own_name().to_string(),
            })
            .collect(),
    }
}

/// The language chosen, and those there are to choose.
#[tauri::command]
pub fn language_settings(
    language: State<'_, Mutex<Language>>,
) -> Result<LanguageSettingsDto, String> {
    let language = language.lock().map_err(|e| e.to_string())?;
    Ok(language_settings_of(&language))
}

/// Takes `tag` as the language of Plinth and of what `panel` shows, `None`
/// for the system's, and keeps it with the panel's preferences; then those of
/// the devices, `panels`, show it too, one after the other, and are told. Nothing
/// a panel runs stops. A language that is not offered is refused, and one that
/// cannot be saved changes nothing: it says why. If that unlocks a panel, which
/// shows itself again (`Panel::set_languages`), `catch_up` is called once none is
/// held. Answers with the setting as saved.
pub fn change_language<I, P, C, S>(
    panel: &Mutex<Panel<I, P, C, S>>,
    panels: &Panels,
    language: &Mutex<Language>,
    tag: Option<&str>,
    catch_up: impl FnOnce(),
) -> Result<LanguageSettingsDto, String>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let mut screen = panel.lock().map_err(|e| e.to_string())?;
    let mut language = language.lock().map_err(|e| e.to_string())?;
    let chosen = match tag {
        None => None,
        Some(tag) => {
            let offered = language.offered.iter().any(|offered| offered.tag() == tag);
            let parsed = LanguageTag::parse(tag).ok().filter(|_| offered);
            Some(parsed.ok_or_else(|| format!("unknown language `{tag}`"))?)
        }
    };
    let next = Language {
        chosen: chosen.clone(),
        ..language.clone()
    };
    let (changed, mut any_unlocked) = unlocking(&mut screen, |screen| {
        let changed = screen.choose_language(chosen, next.texts());
        if changed.is_ok() {
            screen.set_own_language(next.ui().language());
        }
        changed
    });
    changed.map_err(|error| language.ui().explain(&Failure::Store(&error)))?;
    *language = next.clone();
    let settings = language_settings_of(&language);
    drop((screen, language));
    for device in panels.all() {
        device.change(Changed::Language, |panel| {
            let (changed, unlocked) = unlocking(panel, |panel| {
                // Both are given, whatever each one changes.
                let texts = panel.set_languages(next.texts(), next.system.first().cloned());
                panel.set_own_language(next.ui().language()) || texts
            });
            any_unlocked |= unlocked;
            changed
        });
    }
    if any_unlocked {
        catch_up();
    }
    Ok(settings)
}

/// Makes the settings window large enough for a page of `width` × `height`
/// logical pixels, if its display has room and the user did not size it. If it
/// cannot be so wide, nothing changes, and it answers with the width it can have.
#[tauri::command]
pub async fn fit_settings_window(
    width: f64,
    height: f64,
    window: WebviewWindow,
) -> Result<Option<f64>, String> {
    let Some(turn) = turn_of(&window) else {
        return Ok(None);
    };
    // The window is asked how it is, which the main thread answers: not where the other
    // commands are answered.
    spawn_blocking(move || grow_settings_window(&window, turn, (width, height)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Takes the language the user chose, by its tag, or `None` for the
/// system's, and shows everything in it at once: the tray, the windows and
/// the template. Answers with the setting as saved.
#[tauri::command]
pub async fn set_language(
    tag: Option<String>,
    app: AppHandle,
) -> Result<LanguageSettingsDto, String> {
    in_turn(|| {
        let saved = change_language(
            &app.state::<Mutex<AppPanel>>(),
            &app.state::<Panels>(),
            &app.state::<Mutex<Language>>(),
            tag.as_deref(),
            // On a thread of its own, which waits for this turn to end.
            || catch_up_apart(&app),
        )?;
        {
            let panel = app.state::<Mutex<AppPanel>>();
            let panel = panel.lock().map_err(|e| e.to_string())?;
            rebuild_templates_menu(&app, &panel);
        }
        retitle(&app);
        // In the turn, so two changes are told in their order.
        let told = app
            .emit(LANGUAGE_CHANGED_EVENT, language_now(&app).tag())
            .and_then(|()| app.emit(PANEL_CHANGED_EVENT, ONLY_LANGUAGE))
            .and_then(|()| app.emit(SETTINGS_CHANGED_EVENT, ()));
        if let Err(e) = told {
            eprintln!("plinth: could not tell the windows the language: {e}");
        }
        Ok(saved)
    })
}

/// A pair of a template's colours that falls short of its contrast, as
/// Plinth settings and the import window show it: the button, by its id,
/// or `None` for the theme; its tone, by name; the two tokens; the ratio
/// they have and the one they need.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrastFailureDto {
    pub component: Option<String>,
    pub tone: Option<String>,
    pub foreground: String,
    pub background: String,
    pub ratio: f64,
    pub required: f64,
}

impl From<&ContrastFailure> for ContrastFailureDto {
    fn from(failure: &ContrastFailure) -> Self {
        Self {
            component: failure.component.as_ref().map(|id| id.as_str().to_string()),
            tone: failure.tone.map(|tone| tone.as_str().to_string()),
            foreground: failure.foreground.as_str().to_string(),
            background: failure.background.as_str().to_string(),
            ratio: failure.ratio,
            required: failure.required,
        }
    }
}

/// A language of a template, and how many of its texts do not have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageCheckDto {
    pub tag: String,
    pub missing: usize,
}

/// Something a template says of a widget, by its key, that is not used as it is
/// written, or is not seen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WidgetCheckDto {
    pub widget: String,
    #[serde(flatten)]
    pub what: WidgetProblemDto,
}

/// What is wrong with it, by its `kind`. Each thing is named as its file writes it: `at`
/// is a part by its look, `radar.turn`, or a setting by itself, `cpu_warn`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WidgetProblemDto {
    NotRead,
    NotYaml,
    TooLarge,
    TooMany,
    UnknownVersion,
    UnknownKey {
        at: String,
    },
    UnknownLook {
        look: String,
    },
    UnknownPart {
        look: String,
        part: String,
    },
    UnknownSetting {
        setting: String,
    },
    WrongKind {
        at: String,
    },
    OutOfRange {
        at: String,
    },
    ImageNotRead {
        at: String,
    },
    Crossed {
        at: String,
    },
    Missing {
        button: String,
    },
    /// `part` is not told from the key it is on in `level`.
    Contrast {
        look: String,
        part: String,
        level: &'static str,
        ratio: f64,
        required: f64,
    },
    /// The colours of `look` cannot be measured over a picture.
    OverImage {
        look: String,
    },
}

impl From<WidgetNote> for WidgetProblemDto {
    fn from(note: WidgetNote) -> Self {
        match note {
            WidgetNote::NotRead => Self::NotRead,
            WidgetNote::NotYaml => Self::NotYaml,
            WidgetNote::TooLarge => Self::TooLarge,
            WidgetNote::TooMany => Self::TooMany,
            WidgetNote::UnknownVersion => Self::UnknownVersion,
            WidgetNote::UnknownKey { at } => Self::UnknownKey { at },
            WidgetNote::UnknownLook(look) => Self::UnknownLook { look },
            WidgetNote::UnknownPart { look, part } => Self::UnknownPart { look, part },
            WidgetNote::UnknownSetting(setting) => Self::UnknownSetting { setting },
            WidgetNote::WrongKind { at } => Self::WrongKind { at },
            WidgetNote::OutOfRange { at } => Self::OutOfRange { at },
            WidgetNote::ImageNotRead { at } => Self::ImageNotRead { at },
            WidgetNote::Crossed { at } => Self::Crossed { at },
            // Its name is that of the widget, which each one says.
            WidgetNote::Missing { button, name: _ } => Self::Missing {
                button: button.as_str().to_string(),
            },
        }
    }
}

impl From<ColourNote> for WidgetProblemDto {
    fn from(note: ColourNote) -> Self {
        match note {
            ColourNote::NotTold {
                look,
                part,
                level,
                ratio,
                required,
            } => Self::Contrast {
                look: look.as_str().to_string(),
                part: part.as_str().to_string(),
                level: level_name(level),
                ratio,
                required,
            },
            ColourNote::OverImage { look } => Self::OverImage {
                look: look.as_str().to_string(),
            },
        }
    }
}

/// What `Template check` says of a template: the pairs of its colours that
/// fall short, the languages it is in, and what is wrong with what it says of its
/// widgets.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateCheckDto {
    pub contrast: Vec<ContrastFailureDto>,
    pub languages: Vec<LanguageCheckDto>,
    pub widgets: Vec<WidgetCheckDto>,
    /// How many more things are wrong with what it says of its widgets: of a long list
    /// only the first ones are there.
    #[serde(skip_serializing_if = "is_none_left")]
    pub more_widgets: usize,
}

/// How many things wrong with what a template says of its widgets are told: a file of
/// somebody else may have thousands, and nobody reads them.
const MOST_WIDGET_NOTES: usize = 50;

fn is_none_left(more: &usize) -> bool {
    *more == 0
}

/// What there is to say of the template on screen, as loaded.
pub fn template_checks_of<I, P, C, S>(panel: &Panel<I, P, C, S>) -> TemplateCheckDto
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let of = |widget: WidgetName, what: WidgetProblemDto| WidgetCheckDto {
        widget: widget.as_str().to_string(),
        what,
    };
    let notes = panel.widget_notes();
    let more_widgets = notes.len().saturating_sub(MOST_WIDGET_NOTES);
    let notes = notes.into_iter().take(MOST_WIDGET_NOTES);
    let notes = notes.map(|(widget, note)| of(widget, note.into()));
    // These are few: a widget has only so many parts.
    let colours = panel.widget_colours().into_iter();
    let colours = colours.map(|(widget, note)| of(widget, note.into()));
    TemplateCheckDto {
        contrast: contrast_failures(panel.loaded_template())
            .iter()
            .map(ContrastFailureDto::from)
            .collect(),
        languages: panel
            .loaded_template()
            .missing_texts()
            .into_iter()
            .map(|(language, missing)| LanguageCheckDto {
                tag: language.to_string(),
                missing,
            })
            .collect(),
        widgets: notes.chain(colours).collect(),
        more_widgets,
    }
}

/// Plinth settings' `Template check`: the pairs of the active template's
/// colours that fall short, its languages and its widgets. It only warns: the template stays on screen.
#[tauri::command]
pub fn template_checks(panel: State<'_, Mutex<AppPanel>>) -> Result<TemplateCheckDto, String> {
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(template_checks_of(&panel))
}

/// A template Plinth settings can choose: its key, and its label in the
/// tray's menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateChoiceDto {
    pub key: String,
    pub label: String,
    /// What it says it is for. Empty where only its name is told.
    pub game: String,
    /// The applications that use it, by the name people know them by.
    pub applications: Vec<String>,
    /// Why it cannot be on the panel, if it cannot.
    pub problem: Option<ReasonDto>,
}

impl TemplateChoiceDto {
    /// The template `key`, called `label`, with nothing else told of it.
    pub fn named(key: &str, label: String) -> Self {
        Self {
            key: key.to_string(),
            label,
            game: String::new(),
            applications: Vec::new(),
            problem: None,
        }
    }
}

/// The templates as Plinth settings lists them, in the two groups of the
/// tray's menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateListDto {
    /// The one on the panel, or `None` for the embedded default.
    pub active: Option<TemplateChoiceDto>,
    /// The application in use, when the template on the panel is its own.
    pub app: Option<String>,
    /// Whether the panel is locked, so its template does not change.
    pub locked: bool,
    /// Whether the panel is off this computer: `active` is what it will have when
    /// it is back, it asks nothing, and no application changes it.
    #[serde(rename = "panelOff")]
    pub panel_off: bool,
    /// The one the panel is asking about, picked while an application has its
    /// own.
    pub question: Option<TemplateChoiceDto>,
    /// The one the user chose, when it is not the one on the panel: an
    /// application has its own there, its display is missing, or it does not
    /// load or fit.
    pub waiting: Option<TemplateChoiceDto>,
    pub builtin: Vec<TemplateChoiceDto>,
    pub user: Vec<TemplateChoiceDto>,
    /// The title of the one compiled into Plinth, which has no file.
    pub embedded: String,
}

/// What Plinth settings says of the panel with the templates.
#[derive(Debug, Clone, Copy, Default)]
pub struct OnPanel<'a> {
    /// The template on it, and the one the user chose.
    pub active: Option<&'a str>,
    pub last: Option<&'a str>,
    /// The application in use, if it has to do with the one on it.
    pub app: Option<&'a str>,
    pub locked: bool,
    /// Whether it is off this computer.
    pub off: bool,
    /// The template it is asking about.
    pub question: Option<&'a str>,
}

/// The templates in `folders` now, checked against a panel of `size`, with
/// what is `on_panel` and the applications that use each one. They are called
/// as in the tray's menu. Each one is read once, and what is said of it is of
/// that text.
pub fn template_list_of(
    folders: &TemplateFolders,
    associations: &[Association],
    on_panel: OnPanel<'_>,
    size: PanelSize,
    language: UiLanguage,
) -> TemplateListDto {
    let OnPanel {
        active,
        last,
        app,
        locked,
        off,
        question,
    } = on_panel;
    // Each with what people call it, which is told apart from the others later.
    let described = |key: String| {
        let (head, checked) = match folders.read(&key) {
            Ok(package) => (head_of(&package.yaml), check_template(&package, size)),
            Err(error) => (TemplateHead::default(), Err(unread(folders, &key, error))),
        };
        let title = title_in(&head, Some(&key), language);
        let one = TemplateChoiceDto {
            game: head.game,
            applications: associations
                .iter()
                .filter(|one| one.template == key)
                .map(|one| one.label.clone())
                .collect(),
            problem: checked
                .err()
                .map(|why| TemplateRefusal::titled(Some(&key), head.title, why).reason(language)),
            ..TemplateChoiceDto::named(&key, String::new())
        };
        (one, (key, title))
    };
    let mut titles = BTreeMap::new();
    let mut group = |dir, prefix| -> Vec<TemplateChoiceDto> {
        let keys = keys_in(dir, prefix).into_iter();
        let (all, called): (Vec<_>, Vec<_>) = keys.map(described).unzip();
        all.into_iter()
            .zip(told_apart(&called))
            .map(|(mut one, title)| {
                one.label = marked(&title, one.problem.is_none(), language);
                titles.insert(one.key.clone(), title);
                one
            })
            .collect()
    };
    let builtin = group(&folders.builtin, BUILTIN_PREFIX);
    let user = group(&folders.user, "");
    let choice = |key: &str| {
        let title = titles.get(key).cloned();
        let title = title.unwrap_or_else(|| folders.title_of(Some(key), language));
        TemplateChoiceDto::named(key, title)
    };
    TemplateListDto {
        active: active.map(choice),
        app: app.map(str::to_string),
        locked,
        panel_off: off,
        question: question.map(choice),
        waiting: last.filter(|last| active != Some(*last)).map(choice),
        builtin,
        user,
        embedded: folders.title_of(None, language),
    }
}

/// [`template_list_of`] for `panel` as it is now, with the applications
/// `store` has. What it needs of the panel is copied first, so the disk is
/// read without its lock.
pub fn templates_now<I, P, C, S>(
    folders: &TemplateFolders,
    store: &dyn ApplicationsStore,
    panel: &Mutex<Panel<I, P, C, S>>,
    follow: &Mutex<AppFollow>,
    language: UiLanguage,
) -> Result<TemplateListDto, String>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let (active, last, size, locked, off) = {
        let panel = panel.lock().map_err(|e| e.to_string())?;
        (
            panel.template_name().map(str::to_string),
            panel.last_template().map(str::to_string),
            panel.size(),
            panel.is_locked(),
            !panel.is_on_screen(),
        )
    };
    let (in_use, question) = {
        let follow = follow.lock().map_err(|e| e.to_string())?;
        let question = follow.question().map(|question| question.asked.clone());
        (app_on_panel(&follow, active.as_deref()), question)
    };
    Ok(template_list_of(
        folders,
        &associations_of(store),
        OnPanel {
            active: active.as_deref(),
            last: last.as_deref(),
            app: in_use.as_deref(),
            locked,
            off,
            question: question.as_deref(),
        },
        size,
        language,
    ))
}

/// The templates Plinth settings can choose.
#[tauri::command]
pub async fn list_templates(
    panel: State<'_, Mutex<AppPanel>>,
    folders: State<'_, TemplateFolders>,
    follow: State<'_, Mutex<AppFollow>>,
    applications: State<'_, Arc<dyn ApplicationsStore>>,
    app: AppHandle,
) -> Result<TemplateListDto, String> {
    let store = applications.inner().as_ref();
    templates_now(&folders, store, &panel, &follow, language_now(&app))
}

/// Whether the template `key` is one of those listed in `folders`.
pub(crate) fn is_listed(folders: &TemplateFolders, key: &str) -> bool {
    parse_template_key(key).is_some_and(|(source, name)| {
        let dir = match source {
            TemplateSource::Builtin => &folders.builtin,
            TemplateSource::User => &folders.user,
        };
        dir.list()
            .is_ok_and(|names| names.iter().any(|n| n == name))
    })
}

/// Picks the template `key` of `folders` for `panel`, as [`pick_on`] does, if
/// it is one of those listed there. If it cannot be, it says why, and the panel
/// keeps its template.
pub fn pick_template<I, P, C, S>(
    folders: &TemplateFolders,
    follow: &mut AppFollow,
    panel: &mut Panel<I, P, C, S>,
    key: &str,
) -> Result<Picked, TemplateRefusal>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    // With the panel and what it follows in hand, no file is read to say why: of
    // one that is gone there is none, and the lock is said without a name.
    if !is_listed(folders, key) {
        return Err(TemplateRefusal::titled(Some(key), None, Refusal::Gone));
    }
    match pick_on(folders, follow, panel, key)? {
        Picked::Locked => Err(TemplateRefusal::titled(Some(key), None, Refusal::Locked)),
        picked => Ok(picked),
    }
}

/// Puts the template `key` on the panel, as a pick in the tray does, and
/// puts the tray's menu up to date. If it cannot be, it answers why and
/// nothing changes: the reason is for whoever asked, not for the panel.
///
/// Nothing here waits for the main thread, which may itself be waiting for
/// the panel's lock.
#[tauri::command]
pub async fn set_template(key: String, app: AppHandle) -> Result<(), ReasonDto> {
    pick_in_turn(&app, |folders, follow, panel| {
        pick_template(folders, follow, panel, &key)
    })
    .map(|_| ())
    .map_err(|refusal| language_now(&app).reason(&Failure::Template(&refusal)))
}

/// The variables of Plinth's `default` theme, as `render_state` writes a
/// theme: CSS custom property → value.
pub fn default_theme_vars() -> Result<BTreeMap<String, String>, String> {
    let catalog = embedded_catalog().map_err(|e| e.to_string())?;
    let theme = catalog
        .resolve_with(&ThemeName::default_name(), Vec::new())
        .map_err(|e| e.to_string())?;
    Ok(theme_vars(&theme)
        .into_iter()
        .map(|var| (var.name, var.value))
        .collect())
}

/// The theme Plinth settings and the import window are drawn with: always
/// `default`, whatever the template on screen asks for.
#[tauri::command]
pub fn default_theme() -> Result<BTreeMap<String, String>, String> {
    default_theme_vars()
}

/// What the import window shows: the profile being imported and what was
/// left out or changed, with or without a template to import, or why it
/// cannot be imported.
#[tauri::command]
pub async fn import_summary(
    app: AppHandle,
    state: State<'_, ImportState>,
) -> Result<ImportSummaryDto, String> {
    let current = state.lock().map_err(|e| e.to_string())?;
    let folders = app.state::<TemplateFolders>();
    summary_of(current.as_ref(), &folders, language_now(&app))
}

/// `Import`: asks where to put the template and writes it there, with the
/// launchers in `launchers` accepted.
#[tauri::command]
pub async fn import_accept(
    launchers: Vec<String>,
    app: AppHandle,
) -> Result<ImportDoneDto, String> {
    accept_import(&app, launchers).await
}

/// `Save report…`: asks where to save the report of a profile with nothing
/// to import and writes it there.
#[tauri::command]
pub async fn import_save_report(app: AppHandle) -> Result<ImportDoneDto, String> {
    save_import_report(&app).await
}

/// `Cancel` and `Close`: lets the import go and closes the window.
#[tauri::command]
pub async fn import_cancel(app: AppHandle) -> Result<(), String> {
    cancel_and_close(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`super::answer_button`], in English.
    fn answer_button<I, P, C, S>(
        panel: &Mutex<Panel<I, P, C, S>>,
        gate: &PressGate,
        input: ButtonInput<'_>,
    ) -> Result<Option<Answer>, String>
    where
        I: InputSender,
        P: GameKeybindProvider,
        C: Clock,
        S: ConfigStore,
    {
        super::answer_button(panel, gate, input, UiLanguage::English)
    }
    use crate::panel::{moving_pictures_name, FOLDERS_TEMPLATE, KEYS_TEMPLATE, PANEL_SIZE};
    use crate::say::UiLanguage;
    use crate::templates::{
        check_template, columns_template, ten_columns_template, titled, TemplateFolders,
    };
    use crate::tray::{template_name_from_menu_id, templates_menu_for, MenuLine};
    use plinth_application::ports::{LaunchError, Prefs, StoreError, StoreProblem};
    use plinth_application::testing::{
        FailingInputSender, FakeClock, FakeCursorKeeper, FakeInputSender, FakeReadings,
        InMemoryApplications, InMemoryConfigStore, RecordingBackground,
    };
    use plinth_application::{AppName, Background, Front, FrontApp, Launchers, Run, STEADY};
    use plinth_domain::{
        ComponentId, DomainError, LanguageTag, LauncherName, PageId, PanelSize, ScanCode,
    };
    use plinth_infra::launchers::LaunchersFileError;
    use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::time::Instant;

    #[test]
    fn touch_ended_restores_the_cursor() {
        let keeper = FakeCursorKeeper::new();
        restore_after_touch(&keeper);
        assert_eq!(keeper.restores(), 1);
    }

    /// Nobody would see them on the panel: they wait for Plinth settings, all of them
    /// and in order. On this computer the panel tells them, as it starts.
    #[test]
    fn what_failed_at_the_start_waits_for_the_window_that_is_seen() {
        let failed = || {
            let launchers = |text: &str| {
                let error = LaunchersFileError::NotValid(text.into());
                StartupError::Launchers(error)
            };
            vec![launchers("{"), launchers("[")]
        };
        let (panel, _) = repeat_panel();
        let mut panel = panel.into_inner().unwrap();

        panel.set_startup_errors(failed());
        assert_eq!(errors_for(&mut panel, "main"), failed());
        assert_eq!(errors_for(&mut panel, "main"), vec![]);

        panel.set_on_screen(false);
        panel.set_startup_errors(failed());
        assert_eq!(errors_for(&mut panel, "main"), vec![]);
        assert_eq!(errors_for(&mut panel, "settings"), failed());
        // Told there, they are not told again on the panel when it is back.
        panel.set_on_screen(true);
        assert_eq!(errors_for(&mut panel, "main"), vec![]);
    }

    /// `zoom` repeats Q every 50 ms, `plain` sends M, and the lock.
    const REPEAT_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: zoom, position: { row: 0, col: 0 }, repeat: { keys: "q", every_ms: 50 }, label: "Zoom" }
      - { id: plain, position: { row: 0, col: 1 }, keys: "m", label: "Plain" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    type RepeatPanel =
        Mutex<Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>>;

    /// A panel of `REPEAT_TEMPLATE` whose repeats go to the background it gives too.
    fn repeat_panel() -> (RepeatPanel, Arc<RecordingBackground>) {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(REPEAT_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        let background = Arc::new(RecordingBackground::new());
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        (Mutex::new(panel), background)
    }

    /// What `view` says `id` of its page keeps running, `Null` for nothing.
    fn active_in(view: &RenderView, id: &str) -> serde_json::Value {
        let view = serde_json::to_value(view).unwrap();
        view["view"]["page"]["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
            .get("active")
            .cloned()
            .unwrap_or(serde_json::Value::Null)
    }

    /// The pointer going down on `zoom`, through `gate`: its answer.
    fn down_on_zoom(panel: &RepeatPanel, gate: &PressGate) -> Answer {
        let seen = panel.lock().unwrap().render().view.key;
        answer_button(
            panel,
            gate,
            ButtonInput::Press {
                component_id: "zoom",
                view_key: &seen,
                touch: false,
                gesture: Gesture::Down,
                confirmed: false,
            },
        )
        .unwrap()
        .expect("the gate is open")
    }

    #[test]
    fn a_release_goes_around_a_shut_gate() {
        let (panel, background) = repeat_panel();
        let gate = PressGate::new();
        let down = down_on_zoom(&panel, &gate);
        assert_eq!(
            active_in(&down.view, "zoom"),
            serde_json::json!({ "kind": "repeat", "everyMs": 50 })
        );
        assert_eq!(background.started().len(), 1);

        // While a press that blocks the others runs, the gate is shut: a
        // press is dropped, and the release still stops the repeat.
        let seen = panel.lock().unwrap().render().view.key;
        let (pressed, released) = gate
            .run(
                &Mutex::new(()),
                |_| true,
                |_| {
                    (
                        answer_button(
                            &panel,
                            &gate,
                            ButtonInput::Press {
                                component_id: "plain",
                                view_key: &seen,
                                touch: false,
                                gesture: Gesture::Tap,
                                confirmed: false,
                            },
                        ),
                        answer_button(
                            &panel,
                            &gate,
                            ButtonInput::Release {
                                component_id: "zoom",
                            },
                        ),
                    )
                },
            )
            .unwrap()
            .unwrap();
        assert!(matches!(pressed, Ok(None)), "{pressed:?}");
        let released = released.unwrap().expect("a release is never dropped");
        assert_eq!(active_in(&released.view, "zoom"), serde_json::Value::Null);
        assert!(!released.quit);
        assert_eq!(background.stopped(), vec![ComponentId::new("zoom")]);
        // The dropped press sent nothing, and neither did the repeat itself.
        assert_eq!(panel.lock().unwrap().input().recorded(), vec![]);
    }

    /// A launcher button `notes` and a key.
    const LAUNCH_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
      - { id: plain, position: { row: 0, col: 1 }, keys: "m", label: "Plain" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    /// Launchers that show every launcher and, when one opens, take note of its name and of
    /// whether the panel was free then. With `fails`, opening fails after that.
    #[derive(Default)]
    struct WatchingLaunchers {
        panel: std::sync::OnceLock<std::sync::Weak<RepeatPanel>>,
        opened: Mutex<Vec<(LauncherName, bool)>>,
        fails: bool,
    }

    impl Launchers for WatchingLaunchers {
        fn shows(&self, _name: &LauncherName) -> bool {
            true
        }

        fn names(&self) -> Vec<LauncherName> {
            Vec::new()
        }

        fn launch(&self, name: &LauncherName) -> Result<(), LaunchError> {
            let free = self
                .panel
                .get()
                .and_then(std::sync::Weak::upgrade)
                .is_some_and(|panel| panel.try_lock().is_ok());
            self.opened.lock().unwrap().push((name.clone(), free));
            if self.fails {
                return Err(LaunchError::NotOpened {
                    name: name.clone(),
                    why: "not found".into(),
                });
            }
            Ok(())
        }
    }

    /// A panel of `LAUNCH_TEMPLATE` whose launchers are `launchers`, which watch it.
    fn launch_panel(launchers: &Arc<WatchingLaunchers>) -> Arc<RepeatPanel> {
        let panel = Panel::new(
            &TemplatePackage::single_file(LAUNCH_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        let panel = Arc::new(Mutex::new(panel));
        launchers.panel.set(Arc::downgrade(&panel)).unwrap();
        panel
            .lock()
            .unwrap()
            .set_launchers(Arc::clone(launchers) as Arc<dyn Launchers>);
        panel
    }

    /// A tap on `id`, through `answer_button`, seen on the view on screen.
    fn tap<I: InputSender>(
        panel: &Mutex<Panel<I, StaticKeybindProvider, FakeClock, InMemoryConfigStore>>,
        id: &str,
    ) -> Result<Option<Answer>, String> {
        let seen = panel.lock().unwrap().render().view.key;
        answer_button(
            panel,
            &PressGate::new(),
            ButtonInput::Press {
                component_id: id,
                view_key: &seen,
                touch: false,
                gesture: Gesture::Tap,
                confirmed: false,
            },
        )
    }

    #[test]
    fn a_launch_button_opens_its_launcher() {
        let notes = LauncherName::new("notes").unwrap();
        let launchers = Arc::new(WatchingLaunchers::default());
        let panel = launch_panel(&launchers);

        let answer = tap(&panel, "notes").unwrap().expect("the gate is open");

        // Opened once, with the panel let go.
        assert_eq!(
            *launchers.opened.lock().unwrap(),
            vec![(notes.clone(), true)]
        );
        assert_eq!(answer.launch, Some(notes.clone()));
        assert!(!answer.quit);
        assert_eq!(answer.view.transition, "none");
        assert!(panel.lock().unwrap().input().recorded().is_empty());

        // A key opens nothing.
        tap(&panel, "plain").unwrap();
        assert_eq!(launchers.opened.lock().unwrap().len(), 1);

        // A launcher that does not open is the press's error.
        let failing = Arc::new(WatchingLaunchers {
            fails: true,
            ..WatchingLaunchers::default()
        });
        let panel = launch_panel(&failing);
        assert_eq!(
            tap(&panel, "notes").map(|answer| answer.is_some()),
            Err("notes could not be opened: not found".to_string())
        );
        assert_eq!(*failing.opened.lock().unwrap(), vec![(notes, true)]);
    }

    /// A panel of `template` whose sender refuses its first batch of keys.
    fn refusing_panel(
        template: &str,
    ) -> Mutex<Panel<FailingInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>>
    {
        Mutex::new(
            Panel::new(
                &TemplatePackage::single_file(template),
                StaticKeybindProvider::demo(),
                FailingInputSender::failing_at(1),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                PANEL_SIZE,
            )
            .expect("the template loads"),
        )
    }

    /// The error of `answer`, which must be one.
    fn why<T>(answer: Result<T, String>) -> String {
        answer.err().expect("an error")
    }

    #[test]
    fn a_key_windows_refuses_says_so_without_jargon() {
        assert_eq!(
            why(tap(&refusing_panel(LAUNCH_TEMPLATE), "plain")),
            "Windows did not accept the key: emit 1 failed"
        );
    }

    #[test]
    fn a_key_windows_refuses_is_told_in_the_language_of_plinth() {
        let panel = refusing_panel(LAUNCH_TEMPLATE);
        let seen = panel.lock().unwrap().render().view.key;
        let input = ButtonInput::Press {
            component_id: "plain",
            view_key: &seen,
            touch: false,
            gesture: Gesture::Tap,
            confirmed: false,
        };
        let answer = super::answer_button(&panel, &PressGate::new(), input, UiLanguage::Spanish);
        assert_eq!(why(answer), "Windows no aceptó la tecla: emit 1 failed");
    }

    #[test]
    fn any_other_failure_is_only_its_reason() {
        let (panel, _) = repeat_panel();
        assert_eq!(
            why(tap(&panel, "nope")),
            DomainError::UnknownComponent("nope".into()).to_string()
        );
        let bad = NavIntentDto::GoToPage {
            page: "not an id!".into(),
        };
        let expected = "not an id!".parse::<PageId>().unwrap_err().to_string();
        assert_eq!(
            why(answer_navigation(&panel, &bad, UiLanguage::English)),
            expected
        );
    }

    /// What the lock, the view or the edge of the pages refuses is no error for the user: the
    /// view comes back as it was.
    #[test]
    fn a_blocked_touch_is_never_an_error() {
        let (panel, _) = repeat_panel();
        for intent in [NavIntentDto::NextPage, NavIntentDto::PrevPage] {
            let view = answer_navigation(&panel, &intent, UiLanguage::English)
                .expect("the edge is no error");
            assert_eq!(view.transition, "none");
        }
        let stale = answer_button(
            &panel,
            &PressGate::new(),
            ButtonInput::Press {
                component_id: "plain",
                view_key: "root/gone",
                touch: true,
                gesture: Gesture::Tap,
                confirmed: false,
            },
        );
        assert!(matches!(stale, Ok(Some(_))), "{stale:?}");

        let launchers = Arc::new(WatchingLaunchers::default());
        let panel = launch_panel(&launchers);
        tap(&panel, "lock").unwrap();
        let locked = tap(&panel, "notes");
        assert!(matches!(locked, Ok(Some(_))), "{locked:?}");
        assert!(launchers.opened.lock().unwrap().is_empty());
        assert!(panel.lock().unwrap().input().recorded().is_empty());
    }

    #[test]
    fn touch_ended_stops_the_repeats() {
        let (panel, background) = repeat_panel();
        let gate = PressGate::new();
        down_on_zoom(&panel, &gate);
        let keeper = FakeCursorKeeper::new();
        let emitted = std::cell::Cell::new(0);
        let emit = || {
            // Told once the panel is let go.
            assert!(panel.try_lock().is_ok());
            emitted.set(emitted.get() + 1);
        };

        end_touch(&keeper, &panel, emit).unwrap();
        assert_eq!(keeper.restores(), 1);
        assert_eq!(background.stopped(), vec![ComponentId::new("zoom")]);
        assert_eq!(emitted.get(), 1);
        let view = panel.lock().unwrap().render();
        assert_eq!(active_in(&view, "zoom"), serde_json::Value::Null);

        // With nothing repeating it only puts the pointer back.
        end_touch(&keeper, &panel, emit).unwrap();
        assert_eq!(keeper.restores(), 2);
        assert_eq!(background.stopped().len(), 1);
        assert_eq!(emitted.get(), 1);
    }

    #[test]
    fn a_template_error_is_sent_with_its_reason_and_the_original() {
        let mut payload = TemplateErrorPayload {
            name: "broken".into(),
            message: "vaya".into(),
            original: Some("boom".into()),
            deleting: None,
        };
        assert_eq!(
            serde_json::to_string(&payload).unwrap(),
            r#"{"name":"broken","message":"vaya","original":"boom"}"#
        );
        // `Reason` in `ui/src/adapters/panelApi.ts` has it always, or null.
        payload.original = None;
        assert_eq!(
            serde_json::to_string(&payload).unwrap(),
            r#"{"name":"broken","message":"vaya","original":null}"#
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

    /// The panel on no display, as before Plinth places it.
    fn nowhere() -> PlacedDto {
        PlacedDto {
            monitor: None,
            full_screen: false,
        }
    }

    /// What the system calls its displays: `(id, name)` pairs.
    fn names<const N: usize>(pairs: [(&str, &str); N]) -> BTreeMap<String, String> {
        pairs
            .map(|(id, name)| (id.to_string(), name.to_string()))
            .into()
    }

    #[test]
    fn display_names_drop_the_prefix() {
        let monitors = [
            monitor(Some(r"\\.\DISPLAY1"), 1920, 1080, true),
            monitor(Some(r"\\.\DISPLAY6"), 2560, 1440, false),
            monitor(None, 800, 600, false),
        ];
        // The size and the primary display are told apart, not in the name,
        // and the number is the system's, not the place in the list.
        assert_eq!(
            display_names(&monitors, &BTreeMap::new(), UiLanguage::English),
            ["DISPLAY1", "DISPLAY6", "Display 3"]
        );
        assert!(display_names(&[], &BTreeMap::new(), UiLanguage::English).is_empty());
    }

    #[test]
    fn a_display_is_called_as_the_system_calls_it() {
        let monitors = [
            monitor(Some(r"\\.\DISPLAY1"), 5120, 1440, true),
            monitor(Some(r"\\.\DISPLAY6"), 1920, 1080, false),
            monitor(Some(r"\\.\DISPLAY2"), 1920, 480, false),
        ];
        // In the order of the monitors, not of the names, without the spaces around.
        let names = names([
            (r"\\.\DISPLAY1", "C49RG9x"),
            (r"\\.\DISPLAY2", " ZeroMOD  "),
            (r"\\.\DISPLAY6", "LG FHD"),
        ]);
        assert_eq!(
            display_names(&monitors, &names, UiLanguage::English),
            ["C49RG9x", "LG FHD", "ZeroMOD"]
        );
    }

    #[test]
    fn two_displays_with_one_name_say_which() {
        let monitors = [
            monitor(Some(r"\\.\DISPLAY6"), 1920, 1080, true),
            monitor(Some(r"\\.\DISPLAY2"), 1920, 480, false),
            monitor(Some(r"\\.\DISPLAY1"), 1920, 1080, false),
        ];
        // The same name once the spaces around are gone.
        let twice = names([
            (r"\\.\DISPLAY1", "LG FHD "),
            (r"\\.\DISPLAY2", "ZeroMOD"),
            (r"\\.\DISPLAY6", "LG FHD"),
        ]);
        assert_eq!(
            display_names(&monitors, &twice, UiLanguage::English),
            ["LG FHD (DISPLAY6)", "ZeroMOD", "LG FHD (DISPLAY1)"]
        );

        // A name given to a display that is not in the list repeats nothing.
        assert_eq!(
            display_names(&monitors[..2], &twice, UiLanguage::English),
            ["LG FHD", "ZeroMOD"]
        );
    }

    #[test]
    fn a_display_without_a_name_keeps_its_number() {
        let monitors = [
            monitor(Some(r"\\.\DISPLAY1"), 1920, 1080, true),
            monitor(Some(r"\\.\DISPLAY6"), 1920, 1080, false),
            monitor(None, 800, 600, false),
            monitor(Some(r"\\.\DISPLAY2"), 1920, 480, false),
            monitor(Some(r"\\.\DISPLAY3"), 1920, 480, false),
        ];
        // Empty, blank twice, which is no name to repeat, and one the system does not tell.
        let names = names([
            (r"\\.\DISPLAY1", ""),
            (r"\\.\DISPLAY2", "ZeroMOD"),
            (r"\\.\DISPLAY3", "  "),
            (r"\\.\DISPLAY6", "  "),
        ]);
        assert_eq!(
            display_names(&monitors, &names, UiLanguage::English),
            ["DISPLAY1", "DISPLAY6", "Display 3", "ZeroMOD", "DISPLAY3"]
        );
        // Only its number is said by Plinth: the rest is what the system says.
        assert_eq!(
            display_names(&monitors, &names, UiLanguage::Spanish),
            ["DISPLAY1", "DISPLAY6", "Pantalla 3", "ZeroMOD", "DISPLAY3"]
        );
    }

    #[test]
    fn displays_say_where_they_are() {
        let monitors = [
            MonitorInfo {
                scale: 1.5,
                ..monitor(Some(r"\\.\DISPLAY1"), 5120, 1440, true)
            },
            MonitorInfo {
                y: -1080,
                ..monitor(Some(r"\\.\DISPLAY6"), 1920, 1080, false)
            },
            MonitorInfo {
                x: 1528,
                y: 1440,
                ..monitor(None, 1920, 480, false)
            },
        ];
        let names = names([(r"\\.\DISPLAY6", "LG FHD")]);
        // In physical pixels, whatever the scale, and in the system's order.
        assert_eq!(
            serde_json::to_string(&display_dtos(&monitors, &names, UiLanguage::English)).unwrap(),
            concat!(
                r#"[{"id":"\\\\.\\DISPLAY1","name":"DISPLAY1","x":0,"y":0,"width":5120,"height":1440,"scale":1.5,"primary":true},"#,
                r#"{"id":"\\\\.\\DISPLAY6","name":"LG FHD","x":0,"y":-1080,"width":1920,"height":1080,"scale":1.0,"primary":false},"#,
                r#"{"id":null,"name":"Display 3","x":1528,"y":1440,"width":1920,"height":480,"scale":1.0,"primary":false}]"#
            )
        );
        assert!(display_dtos(&[], &names, UiLanguage::English).is_empty());
    }

    #[test]
    fn display_settings_carry_where_the_panel_is() {
        // The saved choice and the place are told apart: here the panel is
        // on a display nobody chose.
        let (panel, _) = repeat_panel();
        let panel = panel.into_inner().unwrap();
        let placed = PlacedDto {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
        };
        let settings = DisplaySettingsDto::of(&panel, placed);
        assert_eq!((settings.monitor, settings.full_screen), (None, false));
        assert_eq!(
            (
                settings.placed.monitor.as_deref(),
                settings.placed.full_screen
            ),
            (Some(r"\\.\DISPLAY2"), true)
        );
    }

    /// Its file is read once the panel is let go, and it is told by its title.
    #[test]
    fn a_refused_display_says_the_title_of_the_template() {
        let small = PanelSize {
            width: 853,
            height: 480,
        };
        let ten = titled(&ten_columns_template(), "{ en: Mist, es: Niebla }");
        let (root, folders) = template_folders("refused-title", &[], &[("ten.yaml", &ten)]);
        let mut panel = crate::panel::Panel::new(
            &TemplatePackage::single_file(ten),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .unwrap()
        .named(Some("ten.yaml".into()));
        let refused = resize_panel(&folders, None, &mut panel, small).unwrap_err();
        let refused = refused.told(&folders);
        assert_eq!(refused.shown(UiLanguage::Spanish), "Niebla");
        assert_eq!(refused.shown(UiLanguage::English), "Mist");
        let _ = std::fs::remove_dir_all(root);
    }

    /// `desktop/` of the user and the one of Plinth have the same name in their
    /// folders: with the second on the panel for an application, the first is
    /// the one that does not fit.
    #[test]
    fn a_refused_display_says_which_of_two_with_one_name() {
        let small = PanelSize {
            width: 853,
            height: 480,
        };
        let plinths = titled(&columns_template(3), "Desktop");
        let (root, folders) = template_folders(
            "refused-which",
            &[("desktop/template.yaml", &plinths)],
            &[("desktop/template.yaml", &ten_columns_template())],
        );
        let mut panel = crate::panel::Panel::new(
            &TemplatePackage::single_file(KEYS_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .unwrap();
        let mine = folders.read("desktop/").unwrap();
        panel.switch_template("desktop/", &mine).unwrap();
        let wanted = Some("builtin:desktop/");
        panel
            .show_for_app(wanted, &TemplatePackage::single_file(plinths))
            .unwrap();
        panel.set_for_app(true);
        let refused = resize_panel(&folders, wanted, &mut panel, small).unwrap_err();
        assert_eq!(
            refused.told(&folders).shown(UiLanguage::English),
            "desktop/"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// What is read to say it would be read with the panel in hand.
    #[test]
    fn a_locked_panel_refuses_without_reading_the_title() {
        let mist = titled(KEYS_TEMPLATE, "Mist");
        let (root, folders) = template_folders("locked-title", &[], &[("mist.yaml", &mist)]);
        let (panel, _) = repeat_panel();
        let mut panel = panel.into_inner().unwrap();
        for (key, why) in [("gone.yaml", Refusal::Gone), ("mist.yaml", Refusal::Locked)] {
            if why == Refusal::Locked {
                let seen = panel.render().view.key;
                panel.press("lock", &seen, false, Gesture::Tap).unwrap();
            }
            let refused = pick_template(&folders, &mut no_app(), &mut panel, key).unwrap_err();
            assert_eq!((refused.title, refused.why), (None, why));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_refused_display_names_the_template_and_the_reason() {
        let small = PanelSize {
            width: 853,
            height: 480,
        };
        let ten = TemplatePackage::single_file(ten_columns_template());
        // The one compiled into Plinth has a title now.
        for (key, name, in_spanish) in [
            (Some("builtin:ten.yaml"), "ten", "ten"),
            (None, "Desktop", "Escritorio"),
        ] {
            let mut panel = crate::panel::Panel::new(
                &ten,
                StaticKeybindProvider::demo(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                PANEL_SIZE,
            )
            .unwrap()
            .named(key.map(str::to_string));
            let (root, folders) = template_folders("refused-display", &[], &[]);
            let refused = resize_panel(&folders, None, &mut panel, small).unwrap_err();
            let refused = refused.told(&folders);
            assert_eq!(
                UiLanguage::English.explain(&Failure::Template(&refused)),
                format!(
                    "`{name}` does not fit this display: its buttons need 728 pixels of width, \
                     and there are 725 next to the sidebar"
                )
            );
            assert_eq!(
                UiLanguage::Spanish.explain(&Failure::Template(&refused)),
                format!(
                    "`{in_spanish}` no cabe en esta pantalla: sus botones necesitan 728 píxeles de \
                     ancho y junto a la barra lateral hay 725"
                )
            );
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn display_settings_serialize_in_camel_case() {
        let settings = DisplaySettingsDto {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
            key_size: "large",
            key_in_use: "medium",
            keys_that_fit: vec!["small", "medium"],
            template_sets_keys: false,
            layout: "fixed",
            motion: "reduced",
            moving_pictures: "balanced",
            keep_mouse_off: false,
            keep_windows_off: true,
            sidebar_side: "left",
            fit_rows: 2,
            fit_cols: 7,
            panel_width: 1920,
            panel_height: 480,
            placed: PlacedDto {
                monitor: Some(r"\\.\DISPLAY1".into()),
                full_screen: false,
            },
            on_screen: false,
        };
        assert_eq!(
            serde_json::to_string(&settings).unwrap(),
            r#"{"monitor":"\\\\.\\DISPLAY2","fullScreen":true,"keySize":"large","keyInUse":"medium","keysThatFit":["small","medium"],"templateSetsKeys":false,"layout":"fixed","motion":"reduced","movingPictures":"balanced","keepMouseOff":false,"keepWindowsOff":true,"sidebarSide":"left","fitRows":2,"fitCols":7,"panelWidth":1920,"panelHeight":480,"placed":{"monitor":"\\\\.\\DISPLAY1","fullScreen":false},"onScreen":false}"#
        );
    }

    #[test]
    fn display_settings_say_the_grid_that_fits() {
        let (panel, _) = repeat_panel();
        let mut panel = panel.into_inner().unwrap();
        // With `Fixed keys`, the grid is the one of the keys in use.
        panel.set_layout(Layout::FixedKeys);
        panel.set_key_size(KeySize::Medium);
        let settings = DisplaySettingsDto::of(&panel, nowhere());
        assert_eq!((settings.fit_rows, settings.fit_cols), (3, 8));
        panel.set_key_size(KeySize::Large);
        let settings = DisplaySettingsDto::of(&panel, nowhere());
        assert_eq!((settings.fit_rows, settings.fit_cols), (2, 7));
        // The touch screen of 1920×480 fits more than the importer's 4 × 10.
        let wide = PanelSize {
            width: 1920,
            height: 480,
        };
        panel.set_size(wide).unwrap();
        panel.set_key_size(KeySize::Small);
        let settings = DisplaySettingsDto::of(&panel, nowhere());
        assert_eq!((settings.fit_rows, settings.fit_cols), (6, 24));
        // What fits is what the domain counts with the default theme.
        let defaults = plinth_infra::design_tokens::embedded_catalog()
            .unwrap()
            .defaults();
        for size in [PANEL_SIZE, wide] {
            panel.set_size(size).unwrap();
            for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
                panel.set_key_size(key);
                let settings = DisplaySettingsDto::of(&panel, nowhere());
                let fit = key_capacity_with(&defaults, size, key.px());
                assert_eq!(
                    (u32::from(settings.fit_rows), u32::from(settings.fit_cols)),
                    (fit.rows, fit.cols),
                    "the grid for {key:?} at {}×{}",
                    size.width,
                    size.height
                );
            }
        }

        // With `Fill screen`, the one of `Small` keys, whatever is chosen.
        panel.set_size(PANEL_SIZE).unwrap();
        panel.set_layout(Layout::Fill);
        for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
            panel.set_key_size(key);
            let settings = DisplaySettingsDto::of(&panel, nowhere());
            assert_eq!((settings.fit_rows, settings.fit_cols), (4, 10), "{key:?}");
        }
    }

    #[test]
    fn display_settings_carry_the_key_size_chosen_and_the_one_in_use() {
        // Nine columns fit the window with `Small` keys only, and 1920×480
        // with `Large` ones.
        let mut panel = picked_panel(PANEL_SIZE);
        panel
            .switch_template(
                "nine.yaml",
                &TemplatePackage::single_file(columns_template(9)),
            )
            .expect("nine columns fit the smallest keys");
        panel.set_key_size(KeySize::Large);
        let told = |panel: &PickPanel| {
            let settings = DisplaySettingsDto::of(panel, nowhere());
            (
                settings.key_size,
                settings.key_in_use,
                (settings.fit_rows, settings.fit_cols),
            )
        };
        assert_eq!(told(&panel), ("large", "small", (4, 10)));

        panel.set_layout(Layout::FixedKeys);
        assert_eq!(told(&panel), ("large", "small", (4, 10)));

        // The grid is counted with the keys in use, so it follows the template.
        panel
            .switch_template(
                "eight.yaml",
                &TemplatePackage::single_file(columns_template(8)),
            )
            .unwrap();
        assert_eq!(told(&panel), ("large", "medium", (3, 8)));
        panel
            .switch_template(
                "seven.yaml",
                &TemplatePackage::single_file(columns_template(7)),
            )
            .unwrap();
        assert_eq!(told(&panel), ("large", "large", (2, 7)));

        panel.set_layout(Layout::Fill);
        assert_eq!(told(&panel), ("large", "small", (4, 10)));
    }

    /// The key sizes that fit, and whether the template sets its own, as the
    /// settings of `panel` say them: the same whatever its layout.
    fn told_of_the_keys(panel: &mut PickPanel) -> (Vec<&'static str>, bool) {
        let [fill, fixed] = [Layout::Fill, Layout::FixedKeys].map(|layout| {
            panel.set_layout(layout);
            let settings = DisplaySettingsDto::of(panel, nowhere());
            (settings.keys_that_fit, settings.template_sets_keys)
        });
        assert_eq!(fill, fixed, "the layout does not count");
        fixed
    }

    #[test]
    fn the_settings_say_which_key_sizes_fit() {
        let mut panel = picked_panel(PANEL_SIZE);
        let wide = PanelSize {
            width: 1920,
            height: 480,
        };
        for (cols, in_the_window) in [
            (9, vec!["small"]),
            (8, vec!["small", "medium"]),
            (7, vec!["small", "medium", "large"]),
        ] {
            panel.set_size(PANEL_SIZE).unwrap();
            panel
                .switch_template(
                    "columns.yaml",
                    &TemplatePackage::single_file(columns_template(cols)),
                )
                .expect("the columns fit the smallest keys");
            // What fits does not depend on what was chosen.
            for chosen in [KeySize::Small, KeySize::Medium, KeySize::Large] {
                panel.set_key_size(chosen);
                assert_eq!(
                    told_of_the_keys(&mut panel),
                    (in_the_window.clone(), false),
                    "{cols} columns in the window with {chosen:?}"
                );
            }
            // The panel grows with the template on it.
            panel.set_size(wide).unwrap();
            assert_eq!(
                told_of_the_keys(&mut panel),
                (vec!["small", "medium", "large"], false),
                "{cols} columns at 1920×480"
            );
        }
    }

    #[test]
    fn a_theme_with_large_keys_sets_them() {
        // `Large` is 96px, the most a theme can ask for: from there the three
        // sizes are the same.
        for (min, sets) in [(96, true), (95, false), (80, false)] {
            let mut panel = picked_panel(PANEL_SIZE);
            let themed = format!(
                "{}theme:\n  size.button.min: \"{min}px\"\n",
                columns_template(7)
            );
            panel
                .switch_template("themed.yaml", &TemplatePackage::single_file(themed))
                .expect("seven columns fit the largest keys");
            assert_eq!(
                told_of_the_keys(&mut panel),
                (vec!["small", "medium", "large"], sets),
                "a theme of {min}px"
            );
        }
    }

    #[test]
    fn display_settings_carry_the_size_of_the_panel() {
        let (panel, _) = repeat_panel();
        let mut panel = panel.into_inner().unwrap();
        let settings = DisplaySettingsDto::of(&panel, nowhere());
        assert_eq!((settings.panel_width, settings.panel_height), (900, 300));

        // All of a display, in logical pixels: what the page of the panel
        // measures, whatever the scale of the display.
        let monitors = [
            monitor(Some(r"\\.\DISPLAY1"), 5120, 1440, true),
            MonitorInfo {
                scale: 1.5,
                ..monitor(Some(r"\\.\DISPLAY2"), 2880, 720, false)
            },
        ];
        let mut choice = DisplayPrefs {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
        };
        panel.set_size(panel_size(&choice, &monitors)).unwrap();
        let settings = DisplaySettingsDto::of(&panel, nowhere());
        assert_eq!((settings.panel_width, settings.panel_height), (1920, 480));

        // A window on it is the one of always.
        choice.full_screen = false;
        panel.set_size(panel_size(&choice, &monitors)).unwrap();
        let settings = DisplaySettingsDto::of(&panel, nowhere());
        assert_eq!((settings.panel_width, settings.panel_height), (900, 300));
    }

    #[test]
    fn display_settings_carry_the_key_size() {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(KEYS_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        assert_eq!(
            serde_json::to_string(&DisplaySettingsDto::of(&panel, nowhere())).unwrap(),
            r#"{"monitor":null,"fullScreen":false,"keySize":"small","keyInUse":"small","keysThatFit":["small","medium","large"],"templateSetsKeys":false,"layout":"fill","motion":"always","movingPictures":"quality","keepMouseOff":true,"keepWindowsOff":true,"sidebarSide":"right","fitRows":4,"fitCols":10,"panelWidth":900,"panelHeight":300,"placed":{"monitor":null,"fullScreen":false},"onScreen":true}"#
        );
        panel.set_key_size(KeySize::Medium);
        assert_eq!(DisplaySettingsDto::of(&panel, nowhere()).key_size, "medium");
    }

    #[test]
    fn display_settings_carry_the_layout() {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(KEYS_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        assert_eq!(
            serde_json::to_string(&DisplaySettingsDto::of(&panel, nowhere())).unwrap(),
            r#"{"monitor":null,"fullScreen":false,"keySize":"small","keyInUse":"small","keysThatFit":["small","medium","large"],"templateSetsKeys":false,"layout":"fill","motion":"always","movingPictures":"quality","keepMouseOff":true,"keepWindowsOff":true,"sidebarSide":"right","fitRows":4,"fitCols":10,"panelWidth":900,"panelHeight":300,"placed":{"monitor":null,"fullScreen":false},"onScreen":true}"#
        );
        panel.set_layout(Layout::FixedKeys);
        assert_eq!(DisplaySettingsDto::of(&panel, nowhere()).layout, "fixed");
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
            &TemplatePackage::single_file(KEYS_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        assert_eq!(
            serde_json::to_string(&DisplaySettingsDto::of(&panel, nowhere())).unwrap(),
            r#"{"monitor":null,"fullScreen":false,"keySize":"small","keyInUse":"small","keysThatFit":["small","medium","large"],"templateSetsKeys":false,"layout":"fill","motion":"always","movingPictures":"quality","keepMouseOff":true,"keepWindowsOff":true,"sidebarSide":"right","fitRows":4,"fitCols":10,"panelWidth":900,"panelHeight":300,"placed":{"monitor":null,"fullScreen":false},"onScreen":true}"#
        );
        panel.set_motion(Motion::Reduced);
        assert_eq!(DisplaySettingsDto::of(&panel, nowhere()).motion, "reduced");
    }

    #[test]
    fn display_settings_carry_the_mouse_the_windows_and_the_side() {
        let saved = Prefs {
            sidebar_side: SidebarSide::Left,
            ..InMemoryConfigStore::default().load().unwrap()
        };
        let panel = Panel::new(
            &TemplatePackage::single_file(KEYS_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::new(saved),
            PANEL_SIZE,
        )
        .expect("the template loads");
        let json = serde_json::to_string(&DisplaySettingsDto::of(&panel, nowhere())).unwrap();
        assert!(
            json.contains(r#""keepMouseOff":true,"keepWindowsOff":true,"sidebarSide":"left""#),
            "{json}"
        );
    }

    #[test]
    fn display_settings_say_whether_the_panel_is_on_screen() {
        for on in [true, false] {
            let panel = Panel::new(
                &TemplatePackage::single_file(KEYS_TEMPLATE),
                StaticKeybindProvider::demo(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::new(Prefs {
                    panel_on_screen: on,
                    upright_bar: plinth_application::UprightBar::default(),
                    ..InMemoryConfigStore::default().load().unwrap()
                }),
                PANEL_SIZE,
            )
            .expect("the template loads");
            let settings = DisplaySettingsDto::of(&panel, nowhere());
            assert_eq!(settings.on_screen, on);
            // The other choices do not change with it.
            assert!(settings.keep_mouse_off && settings.keep_windows_off);
        }
    }

    #[test]
    fn the_settings_change_the_mouse_the_windows_and_the_side_and_save_them() {
        let (panel, _) = repeat_panel();
        let mut panel = panel.into_inner().unwrap();
        assert!(DisplaySettingsDto::of(&panel, nowhere()).keep_mouse_off);
        assert_eq!(
            DisplaySettingsDto::of(&panel, nowhere()).sidebar_side,
            "right"
        );

        panel.set_keep_mouse_off(false);
        assert!(!DisplaySettingsDto::of(&panel, nowhere()).keep_mouse_off);
        assert!(!panel.config().load().unwrap().keep_mouse_off);

        assert!(DisplaySettingsDto::of(&panel, nowhere()).keep_windows_off);
        panel.set_keep_windows_off(false);
        assert!(!DisplaySettingsDto::of(&panel, nowhere()).keep_windows_off);
        assert!(!panel.config().load().unwrap().keep_windows_off);

        panel.set_sidebar_side(SidebarSide::Left);
        assert_eq!(panel.sidebar_side(), SidebarSide::Left);
        assert_eq!(
            DisplaySettingsDto::of(&panel, nowhere()).sidebar_side,
            "left"
        );
        assert_eq!(panel.render().sidebar_side, "left");
        assert_eq!(
            panel.config().load().unwrap().sidebar_side,
            SidebarSide::Left
        );

        // The side it already has stays.
        panel.set_sidebar_side(SidebarSide::Left);
        assert_eq!(
            DisplaySettingsDto::of(&panel, nowhere()).sidebar_side,
            "left"
        );

        panel.set_sidebar_side(SidebarSide::Right);
        assert_eq!(
            DisplaySettingsDto::of(&panel, nowhere()).sidebar_side,
            "right"
        );
        assert_eq!(
            panel.config().load().unwrap().sidebar_side,
            SidebarSide::Right
        );
    }

    #[test]
    fn sidebar_sides_are_named_as_the_ui_sends_them() {
        for (side, name) in [(SidebarSide::Left, "left"), (SidebarSide::Right, "right")] {
            assert_eq!(sidebar_side_name(side), name);
            assert_eq!(parse_sidebar_side(name), Some(side));
        }
        assert_eq!(parse_sidebar_side("up"), None);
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
    fn moving_pictures_are_named_as_the_ui_sends_them() {
        for (moving, name) in [
            (MovingPictures::Quality, "quality"),
            (MovingPictures::Balanced, "balanced"),
            (MovingPictures::Performance, "performance"),
        ] {
            assert_eq!(moving_pictures_name(moving), name);
            assert_eq!(parse_moving_pictures(name), Some(moving));
        }
        for name in ["", "Balanced", "fast"] {
            assert_eq!(parse_moving_pictures(name), None, "{name}");
        }
    }

    /// What both sides write by hand: the interface sends the command and its
    /// argument by these names, and one that is not among those of the window
    /// is refused before it runs.
    #[test]
    fn the_window_can_send_set_moving_pictures() {
        let all = include_str!("lib.rs");
        assert!(all.contains("commands::set_motion,"));
        assert!(
            all.contains("commands::set_moving_pictures,"),
            "`set_moving_pictures` is not among the commands of lib.rs"
        );
        // Tauri reads `moving_pictures` from `movingPictures`.
        assert!(include_str!("commands.rs").contains("    moving_pictures: String,\n"));
        // Told that the panel changed, the UI asks for all the images again, which
        // are megabytes: only if there are others, and once the view has the choice.
        let (_, body) = include_str!("commands.rs")
            .split_once("pub async fn set_moving_pictures(")
            .unwrap();
        let (body, _) = body.split_once("#[tauri::command]").unwrap();
        let (first, then) = body
            .split_once("if slow_pictures(&panel, PicturesToSlow::make) {")
            .expect("the pictures are never slowed");
        assert!(first.contains("READINGS_CHANGED_EVENT, ()"));
        assert!(!first.contains("PANEL_CHANGED_EVENT, ()"));
        assert!(then.contains("PANEL_CHANGED_EVENT, ()"));
        let call = r#"("set_moving_pictures", { movingPictures"#;
        assert!(
            include_str!("../../../ui/src/adapters/panelApi.ts").contains(call),
            "no `{call}` in panelApi.ts"
        );
    }

    #[test]
    fn display_settings_carry_the_moving_pictures() {
        let (panel, _) = repeat_panel();
        let mut panel = panel.into_inner().unwrap();
        let said = |panel: &_| {
            let settings = serde_json::to_value(DisplaySettingsDto::of(panel, nowhere())).unwrap();
            settings["movingPictures"].clone()
        };
        assert_eq!(said(&panel), "quality");
        for name in ["balanced", "performance", "quality"] {
            panel.set_moving_pictures(parse_moving_pictures(name).unwrap());
            assert_eq!(said(&panel), name);
        }
    }

    // --- The language ---

    /// `run` holds W and `farm` loops F every second, on the second page, each
    /// with a label in Spanish.
    const RUNNING_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
  - id: farming
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "w", label: "Run", languages: { es: { label: "Correr" } } }
      - { id: farm, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm", languages: { es: { label: "Cosechar" } } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    /// Preferences that can be read and never saved.
    struct ReadOnlyConfig;

    impl ConfigStore for ReadOnlyConfig {
        fn load(&self) -> Result<Prefs, StoreError> {
            InMemoryConfigStore::default().load()
        }

        fn save(&self, _prefs: &Prefs) -> Result<(), StoreError> {
            Err(StoreError {
                file: "prefs.json",
                problem: StoreProblem::NotWritten("it is read-only".into()),
            })
        }
    }

    type RunningPanel<S> = Mutex<Panel<FakeInputSender, StaticKeybindProvider, FakeClock, S>>;

    /// A panel of `RUNNING_TEMPLATE` in English, on its second page with both
    /// buttons running, and the background its loop is in.
    fn running_panel<S: ConfigStore>(config: S) -> (RunningPanel<S>, Arc<RecordingBackground>) {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(RUNNING_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            config,
            PANEL_SIZE,
        )
        .expect("the template loads");
        let background = Arc::new(RecordingBackground::new());
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        let windows = LanguageTag::parse("en-US").unwrap();
        panel.set_languages(vec![windows.clone()], Some(windows));
        panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
        for id in ["run", "farm"] {
            let seen = panel.render().view.key;
            panel.press(id, &seen, false, Gesture::Tap).unwrap();
        }
        (Mutex::new(panel), background)
    }

    /// A Plinth that offers English and Spanish on a Windows in English.
    fn two_languages() -> Mutex<Language> {
        Mutex::new(Language {
            system: vec![LanguageTag::parse("en-US").unwrap()],
            chosen: None,
            offered: vec![UiLanguage::English, UiLanguage::Spanish],
        })
    }

    /// The labels of the page on screen.
    fn labels_on<S: ConfigStore>(panel: &RunningPanel<S>) -> Vec<Option<String>> {
        let view = panel.lock().unwrap().render();
        let page = view.view.page;
        page.components.iter().map(|c| c.label.clone()).collect()
    }

    /// The panel is on its second page with both buttons running, and nothing
    /// but the first press of W was ever sent.
    fn assert_still_running<S: ConfigStore>(
        panel: &RunningPanel<S>,
        background: &RecordingBackground,
    ) {
        let panel = panel.lock().unwrap();
        let view = panel.render();
        assert_eq!(view.view.location.page_index, 1);
        assert_eq!(active_in(&view, "run")["kind"], "hold");
        assert_eq!(active_in(&view, "farm")["kind"], "loop");
        assert_eq!(
            panel.input().recorded(),
            vec![KeyEvent::down(ScanCode(17))],
            "no key is sent and none is let go"
        );
        assert_eq!(background.started().len(), 1);
        assert_eq!(background.stopped(), vec![]);
        assert_eq!(background.stops_of_all(), 0);
    }

    #[test]
    fn the_language_settings_are_written_as_the_ui_reads_them() {
        let mut language = Language {
            system: vec![LanguageTag::parse("es-MX").unwrap()],
            ..two_languages().into_inner().unwrap()
        };
        assert_eq!(
            serde_json::to_value(language_settings_of(&language)).unwrap(),
            serde_json::json!({
                "chosen": null,
                "system": "es",
                "offered": [
                    { "tag": "en", "name": "English" },
                    { "tag": "es", "name": "Español" },
                ],
            })
        );
        // The one of the system is still told with another one chosen.
        language.chosen = Some(LanguageTag::parse("en").unwrap());
        let settings = language_settings_of(&language);
        assert_eq!(settings.chosen.as_deref(), Some("en"));
        assert_eq!(settings.system, "es");
        // One written by hand is the one it comes to, and one that is not offered is none.
        for (written, chosen) in [("es-MX", Some("es")), ("en-GB", Some("en")), ("fr", None)] {
            language.chosen = LanguageTag::parse(written).ok();
            assert_eq!(
                language_settings_of(&language).chosen.as_deref(),
                chosen,
                "{written}"
            );
        }
    }

    /// The names both sides write by hand: the interface listens to what Rust sends.
    #[test]
    fn the_interface_has_the_names_of_the_language_events() {
        let api = include_str!("../../../ui/src/adapters/panelApi.ts");
        for (constant, text) in [
            ("PANEL_CHANGED_EVENT", PANEL_CHANGED_EVENT),
            ("ONLY_LANGUAGE", ONLY_LANGUAGE),
            ("LANGUAGE_CHANGED_EVENT", LANGUAGE_CHANGED_EVENT),
            ("SETTINGS_CHANGED_EVENT", SETTINGS_CHANGED_EVENT),
        ] {
            let line = format!("export const {constant} = \"{text}\";");
            assert!(api.contains(&line), "no `{line}` in panelApi.ts");
        }
    }

    #[test]
    fn changing_the_language_keeps_what_runs() {
        let (panel, background) = running_panel(InMemoryConfigStore::default());
        let language = two_languages();
        assert_still_running(&panel, &background);

        let settings =
            change_language(&panel, &Panels::default(), &language, Some("es"), || {}).unwrap();

        assert_eq!(settings.chosen.as_deref(), Some("es"));
        assert_eq!(settings, language_settings_of(&language.lock().unwrap()));
        assert_eq!(language.lock().unwrap().ui(), UiLanguage::Spanish);
        assert_eq!(
            labels_on(&panel),
            [Some("Correr".into()), Some("Cosechar".into())]
        );
        assert_still_running(&panel, &background);
        let saved = || panel.lock().unwrap().config().load().unwrap().language;
        assert_eq!(saved(), LanguageTag::parse("es").ok());

        // And back to the one of the system.
        let settings = change_language(&panel, &Panels::default(), &language, None, || {}).unwrap();
        assert_eq!(settings.chosen, None);
        assert_eq!(language.lock().unwrap().ui(), UiLanguage::English);
        assert_eq!(labels_on(&panel), [Some("Run".into()), Some("Farm".into())]);
        assert_still_running(&panel, &background);
        assert_eq!(saved(), None);
    }

    /// `select_all` sends Ctrl+A, and Ctrl+E in Spanish.
    const SELECT_ALL_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "Notepad", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: select_all, position: { row: 0, col: 0 }, keys: { en: "ctrl+a", es: "ctrl+e" }, label: { en: "Select all", es: "Seleccionar todo" } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    #[test]
    fn the_language_chosen_leaves_the_keys_of_windows() {
        for (windows, chosen, before, after, key) in [
            ("es-ES", "en", "Seleccionar todo", "Select all", 18),
            ("en-US", "es", "Select all", "Seleccionar todo", 30),
        ] {
            let language = Mutex::new(Language {
                system: vec![LanguageTag::parse(windows).unwrap()],
                ..two_languages().into_inner().unwrap()
            });
            let mut panel = Panel::new(
                &TemplatePackage::single_file(SELECT_ALL_TEMPLATE),
                StaticKeybindProvider::demo(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                PANEL_SIZE,
            )
            .expect("the template loads");
            {
                let language = language.lock().unwrap();
                panel.set_languages(language.texts(), language.system.first().cloned());
            }
            let panel = Mutex::new(panel);
            assert_eq!(labels_on(&panel), [Some(before.into())], "{windows}");

            change_language(&panel, &Panels::default(), &language, Some(chosen), || {}).unwrap();

            assert_eq!(labels_on(&panel), [Some(after.into())], "{windows}");
            let mut panel = panel.into_inner().unwrap();
            let seen = panel.render().view.key;
            panel
                .press("select_all", &seen, false, Gesture::Tap)
                .unwrap();
            assert_eq!(
                panel.input().recorded(),
                vec![
                    KeyEvent::down(ScanCode(29)),
                    KeyEvent::down(ScanCode(key)),
                    KeyEvent::up(ScanCode(key)),
                    KeyEvent::up(ScanCode(29)),
                ],
                "Windows in {windows}, {chosen} chosen"
            );
        }
    }

    #[test]
    fn a_language_that_cannot_be_saved_changes_nothing() {
        let (panel, background) = running_panel(ReadOnlyConfig);
        let language = two_languages();
        let before = language.lock().unwrap().clone();

        let why =
            change_language(&panel, &Panels::default(), &language, Some("es"), || {}).unwrap_err();

        assert!(why.contains("it is read-only"), "{why}");
        assert_eq!(*language.lock().unwrap(), before);
        assert_eq!(labels_on(&panel), [Some("Run".into()), Some("Farm".into())]);
        assert_still_running(&panel, &background);
    }

    #[test]
    fn a_language_that_cannot_be_saved_is_told_in_the_one_of_now() {
        let (panel, _background) = running_panel(ReadOnlyConfig);
        let language = Mutex::new(Language {
            chosen: Some(LanguageTag::parse("es").unwrap()),
            ..two_languages().into_inner().unwrap()
        });

        let why =
            change_language(&panel, &Panels::default(), &language, Some("en"), || {}).unwrap_err();

        assert_eq!(why, "No se pudo escribir prefs.json: it is read-only");
    }

    #[test]
    fn a_language_that_is_not_offered_is_refused() {
        let (panel, background) = running_panel(InMemoryConfigStore::default());
        let language = two_languages();
        let before = language.lock().unwrap().clone();

        // One Plinth knows and does not offer, one it does not know, and none at all.
        for tag in ["fr", "ca", "Spanish", ""] {
            let why = change_language(&panel, &Panels::default(), &language, Some(tag), || {});
            assert!(why.is_err(), "{tag}");
        }

        assert_eq!(*language.lock().unwrap(), before);
        assert_eq!(panel.lock().unwrap().config().saves(), 0);
        assert_still_running(&panel, &background);
    }

    /// A panel of `template` that reads 24 GB of memory in use, in the
    /// languages of `language`.
    fn reading_panel(template: &str, language: &Language) -> RunningPanel<InMemoryConfigStore> {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(template),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        panel.set_languages(language.texts(), language.system.first().cloned());
        let readings = FakeReadings::new();
        readings.set_memory(Some(plinth_domain::MemoryUse {
            total_bytes: 32 << 30,
            available_bytes: 8 << 30,
        }));
        panel.set_readings(Arc::new(readings));
        assert!(panel.read_due(Instant::now()));
        Mutex::new(panel)
    }

    /// The memory in use, in GB, with `label` as it is written.
    fn memory_template(label: &str) -> String {
        format!(
            r#"schema_version: "1.0"
metadata: {{ game: "World of Warcraft", version: "1.0", author: "plinth" }}
pages:
  - id: main
    components:
      - {{ id: ram, position: {{ row: 0, col: 0 }}, label: {label}, show: {{ source: system.memory, params: {{ unit: gb }} }} }}
sidebar:
  default_side: right
  components:
    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"#
        )
    }

    fn parsed(tags: &[&str]) -> Vec<LanguageTag> {
        tags.iter()
            .map(|tag| LanguageTag::parse(tag).unwrap())
            .collect()
    }

    /// The language the view says, `null` for none.
    fn language_in<S: ConfigStore>(panel: &RunningPanel<S>) -> serde_json::Value {
        let view = serde_json::to_value(panel.lock().unwrap().render()).unwrap();
        view.get("language").expect("the view says it").clone()
    }

    #[test]
    fn a_reading_of_a_template_in_no_known_language_is_written_as_plinth_does() {
        let template = memory_template("\"{value} GB\"");
        let language = two_languages();
        let panel = reading_panel(&template, &language.lock().unwrap());
        assert_eq!(labels_on(&panel), [Some("24.0 GB".into())]);

        change_language(&panel, &Panels::default(), &language, Some("es"), || {}).unwrap();
        assert_eq!(labels_on(&panel), [Some("24,0 GB".into())]);
        assert_eq!(language_in(&panel), serde_json::Value::Null);

        change_language(&panel, &Panels::default(), &language, None, || {}).unwrap();
        assert_eq!(labels_on(&panel), [Some("24.0 GB".into())]);

        // Plinth speaks English where it has nothing else to offer, whatever
        // the system does.
        let only_english = Mutex::new(Language {
            system: parsed(&["es-ES"]),
            chosen: None,
            offered: vec![UiLanguage::English],
        });
        let panel = reading_panel(&template, &only_english.lock().unwrap());
        change_language(&panel, &Panels::default(), &only_english, None, || {}).unwrap();
        assert_eq!(labels_on(&panel), [Some("24.0 GB".into())]);
    }

    #[test]
    fn a_reading_follows_the_template_and_not_plinth() {
        // Plinth in Spanish and a template that has only English and Japanese.
        let language = two_languages();
        let panel = reading_panel(
            &memory_template("{ en: \"{value} GB\", ja: \"{value} GB\" }"),
            &language.lock().unwrap(),
        );
        change_language(&panel, &Panels::default(), &language, Some("es"), || {}).unwrap();
        assert_eq!(language_in(&panel), "en");
        assert_eq!(labels_on(&panel), [Some("24.0 GB".into())]);
    }

    /// French chosen on a Windows in Spanish: a template that has no French is
    /// in Spanish, and never in English.
    #[test]
    fn the_languages_of_windows_come_after_the_one_chosen() {
        let language = Mutex::new(Language {
            system: parsed(&["es-ES", "en-US"]),
            chosen: None,
            offered: vec![UiLanguage::English, UiLanguage::French],
        });
        let panel = reading_panel(
            &memory_template("{ en: \"{value} GB in use\", es: \"{value} GB en uso\" }"),
            &language.lock().unwrap(),
        );
        change_language(&panel, &Panels::default(), &language, Some("fr"), || {}).unwrap();
        assert_eq!(language_in(&panel), "es");
        assert_eq!(labels_on(&panel), [Some("24,0 GB en uso".into())]);

        change_language(&panel, &Panels::default(), &language, Some("en"), || {}).unwrap();
        assert_eq!(language_in(&panel), "en");
        assert_eq!(labels_on(&panel), [Some("24.0 GB in use".into())]);
    }

    /// `jump` in English, Spanish and French, `run` without French, and a name
    /// in one language for all.
    const PARTLY_FRENCH_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    name: { en: "Main", es: "Principal" }
    components:
      - { id: jump, position: { row: 0, col: 0 }, keys: "m", label: { en: "Jump", es: "Saltar", fr: "Sauter" } }
      - { id: run, position: { row: 0, col: 1 }, keys: "n", label: { en: "Run", es: "Correr" } }
      - { id: city, position: { row: 0, col: 2 }, keys: "o", label: "Stormwind" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    #[test]
    fn template_checks_tell_the_languages_and_what_each_one_lacks() {
        let checks_of = |template: &str| {
            let language = two_languages();
            let panel = {
                let mut panel = Panel::new(
                    &TemplatePackage::single_file(template),
                    StaticKeybindProvider::demo(),
                    FakeInputSender::new(),
                    FakeClock::new(),
                    InMemoryConfigStore::default(),
                    PANEL_SIZE,
                )
                .expect("the template loads");
                // They are those of the template, whatever it is shown in.
                let language = language.lock().unwrap();
                panel.set_languages(language.texts(), language.system.first().cloned());
                panel
            };
            serde_json::to_value(template_checks_of(&panel)).unwrap()
        };
        assert_eq!(
            checks_of(PARTLY_FRENCH_TEMPLATE),
            serde_json::json!({
                "contrast": [],
                "languages": [
                    { "tag": "en", "missing": 0 },
                    { "tag": "es", "missing": 0 },
                    { "tag": "fr", "missing": 2 },
                ],
                "widgets": [],
            })
        );
        // Written as before, nobody says which language its own texts are in.
        assert_eq!(
            checks_of(RUNNING_TEMPLATE),
            serde_json::json!({
                "contrast": [],
                "languages": [{ "tag": "es", "missing": 0 }],
                "widgets": [],
            })
        );
        assert_eq!(
            checks_of(KEYS_TEMPLATE),
            serde_json::json!({ "contrast": [], "languages": [], "widgets": [] })
        );
    }

    /// `dim` writes dark text over the default button, `toned` the text of
    /// its tone's own background, and `plain` keeps the theme.
    const DIM_TEMPLATE: &str = r##"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: dim, position: { row: 0, col: 0 }, keys: "m", label: "Dim", style: { color.button.text.rest: "#333333" } }
      - { id: plain, position: { row: 0, col: 1 }, keys: "n", label: "Plain" }
      - { id: toned, position: { row: 0, col: 2 }, keys: "o", label: "Toned", tone: danger, style: { color.button.text.rest: "#491d20" } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

    #[test]
    fn template_checks_lists_the_active_template_failures() {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(DIM_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads, whatever its contrast");
        let hex = |r, g, b| plinth_domain::Srgb8 { r, g, b };
        let dim = hex(0x33, 0x33, 0x33);
        let danger_text = hex(0x49, 0x1d, 0x20);
        // The text needs 4.5:1, the icon, which follows the text of the
        // button's `style`, 3:1, and the sublabel, which follows it too,
        // 4.5:1.
        let failure = |id: &str,
                       tone: Option<&str>,
                       (foreground, required): (&str, f64),
                       text,
                       background: &str,
                       colour| ContrastFailureDto {
            component: Some(id.into()),
            tone: tone.map(str::to_string),
            foreground: foreground.into(),
            background: background.into(),
            ratio: plinth_domain::contrast(text, colour),
            required,
        };
        let (label, icon, sublabel) = (
            ("color.button.text.rest", 4.5),
            ("color.button.icon.rest", 3.0),
            ("color.button.secondary.text.rest", 4.5),
        );
        let (rest, pressed) = (
            "color.button.background.rest",
            "color.button.background.pressed",
        );
        let (default_rest, default_pressed) = (hex(0x26, 0x2a, 0x3b), hex(0x34, 0x3a, 0x55));
        let danger_pressed = hex(0x63, 0x27, 0x2c);
        let checks = template_checks_of(&panel).contrast;
        assert_eq!(
            checks,
            vec![
                failure("dim", None, label, dim, rest, default_rest),
                failure("dim", None, label, dim, pressed, default_pressed),
                failure("dim", None, icon, dim, rest, default_rest),
                failure("dim", None, icon, dim, pressed, default_pressed),
                failure("dim", None, sublabel, dim, rest, default_rest),
                failure("dim", None, sublabel, dim, pressed, default_pressed),
                // `color.tone.danger.background.*`, under the button's text.
                failure(
                    "toned",
                    Some("danger"),
                    label,
                    danger_text,
                    rest,
                    danger_text
                ),
                failure(
                    "toned",
                    Some("danger"),
                    label,
                    danger_text,
                    pressed,
                    danger_pressed
                ),
                failure(
                    "toned",
                    Some("danger"),
                    icon,
                    danger_text,
                    rest,
                    danger_text
                ),
                failure(
                    "toned",
                    Some("danger"),
                    icon,
                    danger_text,
                    pressed,
                    danger_pressed
                ),
                failure(
                    "toned",
                    Some("danger"),
                    sublabel,
                    danger_text,
                    rest,
                    danger_text
                ),
                failure(
                    "toned",
                    Some("danger"),
                    sublabel,
                    danger_text,
                    pressed,
                    danger_pressed
                ),
            ]
        );
        assert_eq!(
            serde_json::to_value(&checks[6]).unwrap(),
            serde_json::json!({
                "component": "toned",
                "tone": "danger",
                "foreground": "color.button.text.rest",
                "background": "color.button.background.rest",
                "ratio": 1.0,
                "required": 4.5,
            })
        );

        // Another template on screen is the one checked.
        panel
            .switch_template("plain", &TemplatePackage::single_file(KEYS_TEMPLATE))
            .expect("the default keys load");
        assert_eq!(template_checks_of(&panel).contrast, Vec::new());
    }

    /// The default theme as the UI fixture has it (its `vars`), which a
    /// template with no `theme` renders.
    const DEFAULT_THEME_FIXTURE: &str =
        include_str!("../../../ui/src/testing/fixtures/themes/default.json");

    #[test]
    fn default_theme_is_the_default_theme_fixture() {
        let fixture: serde_json::Value = serde_json::from_str(DEFAULT_THEME_FIXTURE).unwrap();
        let vars: BTreeMap<String, String> =
            serde_json::from_value(fixture["vars"].clone()).unwrap();
        assert_eq!(default_theme_vars(), Ok(vars));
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

    /// Both templates folders of their own, `builtin/` and `user/`, with the
    /// files given (`(path, yaml)`), under a root the test removes.
    fn template_folders(
        test: &str,
        builtin: &[(&str, &str)],
        user: &[(&str, &str)],
    ) -> (PathBuf, TemplateFolders) {
        let root =
            std::env::temp_dir().join(format!("plinth-commands-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (name, files) in [("builtin", builtin), ("user", user)] {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for (path, yaml) in files {
                let file = dir.join(path);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, yaml).unwrap();
            }
        }
        let folders = TemplateFolders {
            builtin: TemplateDir::new(root.join("builtin")),
            user: TemplateDir::new(root.join("user")),
        };
        (root, folders)
    }

    /// Two buttons `a` and `b` in the same cell of the only page.
    const SHARED_CELL: &str = r#"schema_version: "1"
metadata: { game: WoW, version: "1", author: dev }
pages:
  - id: main
    components:
      - { id: a, position: { row: 0, col: 0 }, keys: "m", label: "A" }
      - { id: b, position: { row: 0, col: 0 }, keys: "m", label: "B" }
sidebar: { default_side: right, components: [] }
"#;

    /// A display of 1280×720 at 150 %, in logical pixels: ten columns do not
    /// fit it.
    const SMALL_DISPLAY: PanelSize = PanelSize {
        width: 853,
        height: 480,
    };

    type PickPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// A panel of `size` with `Small` keys, showing the user's `mine.yaml`,
    /// which is the last template chosen too.
    fn picked_panel(size: PanelSize) -> PickPanel {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(FOLDERS_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            size,
        )
        .expect("the demo loads");
        panel.set_key_size(KeySize::Small);
        panel
            .switch_template("mine.yaml", &TemplatePackage::single_file(FOLDERS_TEMPLATE))
            .expect("the demo loads");
        panel
    }

    /// With no application that has a template.
    fn no_app() -> AppFollow {
        AppFollow::new(Vec::new())
    }

    /// `game.exe` in use, with the template `template`.
    fn in_game(template: &str) -> AppFollow {
        let name = AppName::new("game.exe").unwrap();
        let mut follow = AppFollow::new(vec![Association {
            app: name.clone(),
            label: "The game".into(),
            template: template.into(),
        }]);
        let front = Front::App(FrontApp {
            name,
            run: Run { pid: 7, started: 1 },
        });
        let start = Instant::now();
        assert!(!follow.see(front.clone(), true, start));
        assert!(follow.see(front, true, start + STEADY));
        follow
    }

    /// The list for what `panel` shows now, as the window gets it.
    fn list_for(folders: &TemplateFolders, panel: &PickPanel) -> TemplateListDto {
        template_list_of(
            folders,
            &[],
            OnPanel {
                active: panel.template_name(),
                last: panel.last_template(),
                ..OnPanel::default()
            },
            panel.size(),
            UiLanguage::English,
        )
    }

    fn choice(key: &str, label: &str) -> TemplateChoiceDto {
        TemplateChoiceDto::named(key, label.into())
    }

    /// `list` with the names of the templates alone: what each one says of
    /// itself, its applications and its problem have their own tests.
    fn names_of(mut list: TemplateListDto) -> TemplateListDto {
        for one in list.builtin.iter_mut().chain(&mut list.user) {
            *one = TemplateChoiceDto::named(&one.key, one.label.clone());
        }
        list
    }

    /// The last template saved by `panel`.
    fn saved_last(panel: &PickPanel) -> Option<String> {
        panel.config().load().unwrap().last_template
    }

    /// The tray says only the names, and the list says more of each template
    /// now, so it is the names that are the same.
    #[test]
    fn the_templates_are_the_ones_of_the_tray() {
        let ten = ten_columns_template();
        let (root, folders) = template_folders(
            "tray",
            &[
                ("desktop/template.yaml", KEYS_TEMPLATE),
                ("features.yaml", FOLDERS_TEMPLATE),
            ],
            &[
                ("broken.yaml", SHARED_CELL),
                ("features.yaml", FOLDERS_TEMPLATE),
                ("ten.yaml", &ten),
            ],
        );
        /// The templates of the two groups of the tray menu.
        fn groups(lines: Vec<MenuLine>) -> Vec<Vec<TemplateChoiceDto>> {
            let mut groups = Vec::new();
            for line in lines {
                match line {
                    MenuLine::Header(_) => groups.push(Vec::new()),
                    MenuLine::Template(entry) => {
                        let key = template_name_from_menu_id(&entry.id).expect("a template");
                        groups.last_mut().unwrap().push(choice(key, &entry.label));
                    }
                    _ => {}
                }
            }
            groups
        }

        let active = Some("features.yaml");
        for size in [PANEL_SIZE, SMALL_DISPLAY] {
            let list = names_of(template_list_of(
                &folders,
                &[],
                OnPanel {
                    active,
                    last: active,
                    ..OnPanel::default()
                },
                size,
                UiLanguage::English,
            ));
            assert_eq!(
                vec![list.builtin, list.user],
                groups(templates_menu_for(
                    &folders,
                    active,
                    size,
                    false,
                    UiLanguage::English
                )),
                "{size:?}"
            );
        }

        // What does not load is marked, and what does not fit the panel too.
        let list = names_of(template_list_of(
            &folders,
            &[],
            OnPanel {
                active,
                last: active,
                ..OnPanel::default()
            },
            PANEL_SIZE,
            UiLanguage::English,
        ));
        assert_eq!(
            list,
            TemplateListDto {
                app: None,
                active: Some(choice("features.yaml", "features")),
                waiting: None,
                builtin: vec![
                    choice("builtin:desktop/", "desktop/"),
                    choice("builtin:features.yaml", "features"),
                ],
                user: vec![
                    choice("broken.yaml", "broken (invalid)"),
                    choice("features.yaml", "features"),
                    choice("ten.yaml", "ten"),
                ],
                locked: false,
                question: None,
                panel_off: false,
                embedded: "Desktop".into(),
            }
        );
        let small = names_of(template_list_of(
            &folders,
            &[],
            OnPanel {
                active,
                last: active,
                ..OnPanel::default()
            },
            SMALL_DISPLAY,
            UiLanguage::English,
        ));
        assert_eq!(small.user[2], choice("ten.yaml", "ten (invalid)"));

        // The folder is read again every time.
        std::fs::write(root.join("user/another.yaml"), FOLDERS_TEMPLATE).unwrap();
        std::fs::remove_file(root.join("user/ten.yaml")).unwrap();
        let again = names_of(template_list_of(
            &folders,
            &[],
            OnPanel {
                active,
                last: active,
                ..OnPanel::default()
            },
            PANEL_SIZE,
            UiLanguage::English,
        ));
        assert_eq!(
            again.user,
            vec![
                choice("another.yaml", "another"),
                choice("broken.yaml", "broken (invalid)"),
                choice("features.yaml", "features"),
            ]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// A template of one key that says it is for `game`.
    fn template_for(game: &str) -> String {
        columns_template(1).replacen("game: WoW", &format!("game: \"{game}\""), 1)
    }

    #[test]
    fn each_template_says_its_game_and_its_applications() {
        let (root, folders) = template_folders(
            "games",
            &[
                ("desktop/template.yaml", &template_for("Desktop")),
                ("mist.yaml", &template_for("V Rising")),
            ],
            &[
                ("chat.yaml", &template_for("Discord: voice")),
                ("mist.yaml", &template_for("Enshrouded")),
            ],
        );
        let uses = |program: &str, label: &str, template: &str| Association {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            template: template.into(),
        };
        let associations = [
            uses("zoo.exe", "Zoo", "mist.yaml"),
            uses("explorer.exe", "Files", "builtin:desktop/"),
            uses("enshrouded.exe", "Enshrouded", "mist.yaml"),
            uses("gone.exe", "Gone", "gone.yaml"),
        ];
        let list = template_list_of(
            &folders,
            &associations,
            OnPanel {
                active: Some("mist.yaml"),
                last: Some("builtin:desktop/"),
                app: Some("Zoo"),
                locked: false,
                off: false,
                question: Some("chat.yaml"),
            },
            PANEL_SIZE,
            UiLanguage::English,
        );

        let row = |key: &str, label: &str, game: &str, applications: &[&str]| TemplateChoiceDto {
            game: game.into(),
            applications: applications.iter().map(|one| one.to_string()).collect(),
            ..choice(key, label)
        };
        assert_eq!(
            list.builtin,
            [
                row("builtin:desktop/", "desktop/", "Desktop", &["Files"]),
                // The one of the user with its name is another.
                row("builtin:mist.yaml", "mist", "V Rising", &[]),
            ]
        );
        assert_eq!(
            list.user,
            [
                row("chat.yaml", "chat", "Discord: voice", &[]),
                // In the order they were added.
                row("mist.yaml", "mist", "Enshrouded", &["Zoo", "Enshrouded"]),
            ]
        );
        // Where only its name is told there is nothing else.
        assert_eq!(list.active, Some(choice("mist.yaml", "mist")));
        assert_eq!(list.waiting, Some(choice("builtin:desktop/", "desktop/")));
        assert_eq!(list.question, Some(choice("chat.yaml", "chat")));
        let _ = std::fs::remove_dir_all(root);
    }

    /// Wherever the window names a template, it is by its title.
    #[test]
    fn the_list_says_the_titles() {
        let with = |name: &str| titled(KEYS_TEMPLATE, name);
        let mist = with("Mist");
        let (root, folders) = template_folders(
            "titles",
            &[(
                "desktop/template.yaml",
                &with("{ en: Desktop, es: Escritorio }"),
            )],
            &[
                ("a.yaml", &titled(SHARED_CELL, "{ en: Broken, es: Rota }")),
                ("b.yaml", &with("Raid")),
                ("c/template.yaml", KEYS_TEMPLATE),
                // Written by hand, two of them say the same.
                ("fog/template.yaml", &mist),
                ("mist.yaml", &mist),
            ],
        );
        let list = |language| {
            template_list_of(
                &folders,
                &[],
                OnPanel {
                    active: Some("b.yaml"),
                    last: Some("builtin:desktop/"),
                    question: Some("a.yaml"),
                    ..OnPanel::default()
                },
                PANEL_SIZE,
                language,
            )
        };
        let labels = |all: &[TemplateChoiceDto]| -> Vec<String> {
            all.iter().map(|one| one.label.clone()).collect()
        };
        let english = list(UiLanguage::English);
        assert_eq!(labels(&english.builtin), ["Desktop"]);
        assert_eq!(
            labels(&english.user)[..3],
            ["Broken (invalid)", "Raid", "c/"]
        );
        assert_eq!(english.active, Some(choice("b.yaml", "Raid")));
        assert_eq!(english.waiting, Some(choice("builtin:desktop/", "Desktop")));
        assert_eq!(english.question, Some(choice("a.yaml", "Broken")));
        assert_eq!(english.embedded, "Desktop");
        // Their folders tell them apart.
        let [fog, mist] = &labels(&english.user)[3..] else {
            panic!("the five are listed");
        };
        assert!(fog.starts_with("Mist (fog") && fog.ends_with(')'), "{fog}");
        assert_eq!(mist, "Mist (mist)");

        let spanish = list(UiLanguage::Spanish);
        assert_eq!(labels(&spanish.builtin), ["Escritorio"]);
        assert_eq!(labels(&spanish.user)[0], "Rota (no válida)");
        assert_eq!(spanish.question, Some(choice("a.yaml", "Rota")));
        assert_eq!(spanish.embedded, "Escritorio");
        let _ = std::fs::remove_dir_all(root);
    }

    /// The list of the window, with what the panel and the applications say
    /// now: with none of them it would be right too, and say less.
    #[test]
    fn the_list_of_the_window_has_the_applications_that_are_kept() {
        let (root, folders) = template_folders(
            "kept-applications",
            &[("desktop/template.yaml", KEYS_TEMPLATE)],
            &[("mine.yaml", FOLDERS_TEMPLATE)],
        );
        let uses = |program: &str, label: &str, template: &str| Association {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            template: template.into(),
        };
        let all = vec![
            uses("game.exe", "The game", "mine.yaml"),
            uses("files.exe", "Files", "builtin:desktop/"),
        ];
        let store = InMemoryApplications::new(all.clone());
        let panel = Mutex::new(picked_panel(PANEL_SIZE));
        // Those that are followed are another copy, which is not asked.
        let follow = Mutex::new(AppFollow::new(Vec::new()));
        let now = || {
            let list = templates_now(&folders, &store, &panel, &follow, UiLanguage::English)
                .expect("it is listed");
            [&list.builtin[0], &list.user[0]].map(|one| one.applications.clone())
        };
        assert_eq!(now(), [vec!["Files".to_string()], vec!["The game".into()]]);

        // They are read again every time.
        store.save(&all[1..]).unwrap();
        assert_eq!(now(), [vec!["Files".to_string()], Vec::new()]);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What the window says of the panel is other while it is off this computer.
    #[test]
    fn the_list_of_the_window_says_that_the_panel_is_off() {
        let (root, folders) = template_folders("list-off", &[], &[("mine.yaml", FOLDERS_TEMPLATE)]);
        let store = InMemoryApplications::new(Vec::new());
        let panel = Mutex::new(picked_panel(PANEL_SIZE));
        let follow = Mutex::new(AppFollow::new(Vec::new()));
        let says_off = || {
            let list = templates_now(&folders, &store, &panel, &follow, UiLanguage::English)
                .expect("it is listed");
            list.panel_off
        };
        assert!(!says_off());
        panel.lock().unwrap().set_on_screen(false);
        assert!(says_off());
        panel.lock().unwrap().set_on_screen(true);
        assert!(!says_off());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn one_that_does_not_load_says_why() {
        let ten = ten_columns_template();
        let (root, folders) = template_folders(
            "says-why",
            &[],
            &[
                ("broken.yaml", SHARED_CELL),
                ("mine.yaml", FOLDERS_TEMPLATE),
                ("ten.yaml", &ten),
                ("words.yaml", "pages: ["),
            ],
        );
        let list = |size, language| {
            template_list_of(&folders, &[], OnPanel::default(), size, language).user
        };
        let shared = "components `a` and `b` share a cell on page main";

        let [broken, mine, ten, words] = &list(PANEL_SIZE, UiLanguage::English)[..] else {
            panic!("the four are listed");
        };
        // The game is said of it all the same.
        assert_eq!(
            *broken,
            TemplateChoiceDto {
                game: "WoW".into(),
                problem: Some(ReasonDto {
                    message: shared.into(),
                    original: None,
                }),
                ..choice("broken.yaml", "broken (invalid)")
            }
        );
        assert_eq!((&mine.problem, &ten.problem), (&None, &None));
        assert_eq!(words.game, "");
        assert!(words.problem.is_some(), "it is not YAML");

        // In another language, with the English behind it.
        let spanish = list(PANEL_SIZE, UiLanguage::Spanish)[0].problem.clone();
        let spanish = spanish.expect("it does not load in Spanish either");
        assert_ne!(spanish.message, shared);
        assert_eq!(spanish.original.as_deref(), Some(shared));

        // One that loads and is larger than the panel says that.
        let package = folders.read("ten.yaml").unwrap();
        let why = check_template(&package, SMALL_DISPLAY).expect_err("ten columns do not fit");
        assert!(matches!(why, Refusal::DoesNotFit(_)), "{why:?}");
        let why = TemplateRefusal::of(&folders, Some("ten.yaml"), why).reason(UiLanguage::English);
        let small = list(SMALL_DISPLAY, UiLanguage::English);
        assert_eq!(small[2].label, "ten (invalid)");
        assert_eq!(small[2].problem, Some(why));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_user_may_have_no_templates_of_their_own() {
        let (root, folders) =
            template_folders("none-of-their-own", &[("a.yaml", FOLDERS_TEMPLATE)], &[]);
        let expected = TemplateListDto {
            app: None,
            // The panel shows the embedded template.
            active: None,
            waiting: None,
            builtin: vec![choice("builtin:a.yaml", "a")],
            // The `(none)` of the tray is not a template to choose.
            user: Vec::new(),
            locked: false,
            question: None,
            panel_off: false,
            embedded: "Desktop".into(),
        };
        let list = || {
            template_list_of(
                &folders,
                &[],
                OnPanel::default(),
                PANEL_SIZE,
                UiLanguage::English,
            )
        };
        assert_eq!(names_of(list()), expected);
        // Nor is a folder that is not there yet an error.
        std::fs::remove_dir_all(root.join("user")).unwrap();
        assert_eq!(names_of(list()), expected);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_list_is_written_as_the_ui_reads_it() {
        let list = TemplateListDto {
            active: None,
            app: Some("Enshrouded".into()),
            waiting: Some(choice("mine/", "mine/")),
            builtin: vec![TemplateChoiceDto {
                game: "WoW".into(),
                applications: vec!["Enshrouded".into()],
                problem: Some(ReasonDto {
                    message: "it lacks `id`".into(),
                    original: None,
                }),
                ..choice("builtin:features.yaml", "features")
            }],
            user: Vec::new(),
            locked: true,
            question: Some(choice("raid.yaml", "raid")),
            panel_off: false,
            embedded: "Desktop".into(),
        };
        assert_eq!(
            serde_json::to_value(&list).unwrap(),
            serde_json::json!({
                "active": null,
                "app": "Enshrouded",
                "waiting": {
                    "key": "mine/", "label": "mine/",
                    "game": "", "applications": [], "problem": null,
                },
                "builtin": [{
                    "key": "builtin:features.yaml", "label": "features",
                    "game": "WoW", "applications": ["Enshrouded"],
                    "problem": { "message": "it lacks `id`", "original": null },
                }],
                "user": [],
                "locked": true,
                "question": {
                    "key": "raid.yaml", "label": "raid",
                    "game": "", "applications": [], "problem": null,
                },
                "panelOff": false,
                "embedded": "Desktop",
            })
        );
    }

    #[test]
    fn a_template_is_chosen_from_the_window() {
        let (root, folders) = template_folders(
            "chosen",
            &[("keys/template.yaml", KEYS_TEMPLATE)],
            &[
                ("keys.yaml", KEYS_TEMPLATE),
                ("mine.yaml", FOLDERS_TEMPLATE),
            ],
        );
        let mut panel = picked_panel(PANEL_SIZE);
        let ids = |panel: &PickPanel| -> Vec<String> {
            let components = panel.render().view.page.components;
            components.iter().map(|c| c.id.clone()).collect()
        };
        let before = ids(&panel);

        for (key, label) in [("keys.yaml", "keys"), ("builtin:keys/", "keys/")] {
            assert_eq!(
                said(pick_template(&folders, &mut no_app(), &mut panel, key)),
                Ok(Picked::Put)
            );
            assert_eq!(panel.template_name(), Some(key));
            assert_ne!(ids(&panel), before, "the panel shows its buttons");
            assert_eq!(saved_last(&panel).as_deref(), Some(key));
            let list = list_for(&folders, &panel);
            assert_eq!(list.active, Some(choice(key, label)));
            assert_eq!(list.waiting, None);
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// `answer`, with why it was refused said in English.
    fn said<T>(answer: Result<T, TemplateRefusal>) -> Result<T, String> {
        answer.map_err(|refusal| UiLanguage::English.explain(&Failure::Template(&refusal)))
    }

    #[test]
    fn a_template_that_does_not_load_is_refused_with_its_reason() {
        let ten = ten_columns_template();
        let (root, folders) = template_folders(
            "refused",
            &[],
            &[
                ("broken.yaml", SHARED_CELL),
                ("mine.yaml", FOLDERS_TEMPLATE),
                ("ten.yaml", &ten),
            ],
        );
        let mut panel = picked_panel(SMALL_DISPLAY);
        let shown = panel.render().generation;
        assert_eq!(
            said(pick_template(
                &folders,
                &mut no_app(),
                &mut panel,
                "broken.yaml"
            )),
            Err(
                "`broken` did not load: components `a` and `b` share a cell on page main"
                    .to_string()
            )
        );
        // One that loads, but does not fit the panel.
        let too_wide = said(pick_template(
            &folders,
            &mut no_app(),
            &mut panel,
            "ten.yaml",
        ))
        .unwrap_err();
        assert!(
            too_wide.starts_with("`ten` does not fit this display: "),
            "{too_wide}"
        );

        // The panel keeps its own, as it was, and so does what is saved.
        assert_eq!(panel.render().generation, shown);
        assert_eq!(saved_last(&panel).as_deref(), Some("mine.yaml"));
        let list = list_for(&folders, &panel);
        assert_eq!(list.active, Some(choice("mine.yaml", "mine")));
        assert_eq!(list.waiting, None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_key_that_is_not_listed_is_refused() {
        let (root, folders) = template_folders(
            "not-listed",
            &[("features.yaml", KEYS_TEMPLATE)],
            &[
                ("keys.yaml", KEYS_TEMPLATE),
                ("mine.yaml", FOLDERS_TEMPLATE),
            ],
        );
        // Templates that load, out of both folders.
        std::fs::write(root.join("outside.yaml"), KEYS_TEMPLATE).unwrap();
        std::fs::create_dir(root.join("outside")).unwrap();
        std::fs::write(root.join("outside/template.yaml"), KEYS_TEMPLATE).unwrap();
        let absolute = root.join("outside.yaml").display().to_string();
        let mut panel = picked_panel(PANEL_SIZE);

        assert_eq!(
            said(pick_template(
                &folders,
                &mut no_app(),
                &mut panel,
                "gone.yaml"
            )),
            Err("`gone` is no longer in its folder".to_string())
        );
        for key in [
            "../outside.yaml",
            "../outside/",
            "builtin:../outside.yaml",
            "builtin:../user/keys.yaml",
            "../user/keys.yaml",
            "./keys.yaml",
            absolute.as_str(),
            // Each is in the other folder.
            "builtin:keys.yaml",
            "features.yaml",
            // Neither the label nor the id of the tray.
            "keys",
            "template:keys.yaml",
            "builtin:",
            "..",
            "",
        ] {
            let refused = said(pick_template(&folders, &mut no_app(), &mut panel, key));
            assert!(
                matches!(&refused, Err(why) if why.ends_with("is no longer in its folder")),
                "{key}: {refused:?}"
            );
            assert_eq!(panel.template_name(), Some("mine.yaml"), "{key}");
            assert_eq!(saved_last(&panel).as_deref(), Some("mine.yaml"), "{key}");
        }

        // One taken away while the window showed it.
        std::fs::remove_file(root.join("user/keys.yaml")).unwrap();
        assert_eq!(
            said(pick_template(
                &folders,
                &mut no_app(),
                &mut panel,
                "keys.yaml"
            )),
            Err("`keys` is no longer in its folder".to_string())
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_template_that_waits_for_its_display_is_told() {
        let ten = ten_columns_template();
        let (root, folders) = template_folders(
            "waits",
            &[("keys/template.yaml", KEYS_TEMPLATE)],
            &[("mine.yaml", FOLDERS_TEMPLATE), ("ten.yaml", &ten)],
        );
        let mut panel = picked_panel(PANEL_SIZE);
        assert_eq!(
            said(pick_template(
                &folders,
                &mut no_app(),
                &mut panel,
                "ten.yaml"
            )),
            Ok(Picked::Put)
        );
        assert_eq!(list_for(&folders, &panel).waiting, None);

        // Its display goes away: the panel shows one that fits, and the
        // chosen one waits, by its name alone.
        panel
            .show_for_display(
                SMALL_DISPLAY,
                Some("builtin:keys/"),
                &folders.read("builtin:keys/").unwrap(),
            )
            .expect("the default keys fit");
        let list = list_for(&folders, &panel);
        assert_eq!(list.active, Some(choice("builtin:keys/", "keys/")));
        assert_eq!(list.waiting, Some(choice("ten.yaml", "ten")));
        assert_eq!(names_of(list).user[1], choice("ten.yaml", "ten (invalid)"));

        // It waits too with the embedded template on the panel, and once it
        // has left its folder.
        std::fs::remove_file(root.join("user/ten.yaml")).unwrap();
        let embedded = template_list_of(
            &folders,
            &[],
            OnPanel {
                last: Some("ten.yaml"),
                ..OnPanel::default()
            },
            SMALL_DISPLAY,
            UiLanguage::English,
        );
        assert_eq!(embedded.active, None);
        assert_eq!(embedded.waiting, Some(choice("ten.yaml", "ten")));

        // Another one chosen takes its place, and nothing waits.
        assert_eq!(
            said(pick_template(
                &folders,
                &mut no_app(),
                &mut panel,
                "mine.yaml"
            )),
            Ok(Picked::Put)
        );
        let list = list_for(&folders, &panel);
        assert_eq!(list.active, Some(choice("mine.yaml", "mine")));
        assert_eq!(list.waiting, None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_list_says_which_app_put_the_template() {
        let (root, folders) = template_folders(
            "app",
            &[],
            &[
                ("mine.yaml", FOLDERS_TEMPLATE),
                ("mist.yaml", FOLDERS_TEMPLATE),
            ],
        );
        let list = |active, app| {
            template_list_of(
                &folders,
                &[],
                OnPanel {
                    active: Some(active),
                    last: Some("mine.yaml"),
                    app,
                    ..OnPanel::default()
                },
                PANEL_SIZE,
                UiLanguage::English,
            )
        };

        let with = list("mist.yaml", Some("Enshrouded"));
        assert_eq!(with.active, Some(choice("mist.yaml", "mist")));
        assert_eq!(with.app.as_deref(), Some("Enshrouded"));
        assert_eq!(serde_json::to_value(&with).unwrap()["app"], "Enshrouded");
        // With the template the user chose, it is the application's too.
        assert_eq!(
            list("mine.yaml", Some("Enshrouded")).app.as_deref(),
            Some("Enshrouded")
        );
        assert_eq!(list("mine.yaml", None).app, None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_pick_from_the_window_asks_in_an_app() {
        let (root, folders) = template_folders(
            "window-asks",
            &[],
            &[
                ("broken.yaml", SHARED_CELL),
                ("keys.yaml", KEYS_TEMPLATE),
                ("mine.yaml", FOLDERS_TEMPLATE),
            ],
        );
        let mut panel = picked_panel(PANEL_SIZE);
        let mut follow = in_game("mine.yaml");
        let shown = panel.render().generation;

        // Refused as without an application, and nothing is asked.
        for (key, why) in [
            ("gone.yaml", "`gone` is no longer in its folder"),
            (
                "broken.yaml",
                "`broken` did not load: components `a` and `b` share a cell on page main",
            ),
        ] {
            assert_eq!(
                said(pick_template(&folders, &mut follow, &mut panel, key)),
                Err(why.to_string())
            );
            assert_eq!(follow.question(), None, "{key}");
        }

        assert_eq!(
            said(pick_template(
                &folders,
                &mut follow,
                &mut panel,
                "keys.yaml"
            )),
            Ok(Picked::Asked)
        );
        assert_eq!(
            follow.question().map(|q| q.asked.as_str()),
            Some("keys.yaml")
        );
        assert_eq!(
            said(pick_template(
                &folders,
                &mut follow,
                &mut panel,
                "mine.yaml"
            )),
            Ok(Picked::Same)
        );
        assert_eq!(follow.question(), None);
        assert_eq!(panel.template_name(), Some("mine.yaml"));
        assert_eq!(panel.render().generation, shown);
        assert_eq!(saved_last(&panel).as_deref(), Some("mine.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_locked_panel_refuses_a_pick_from_the_window() {
        let (root, folders) = template_folders(
            "window-locked",
            &[],
            &[
                ("keys.yaml", KEYS_TEMPLATE),
                ("mine.yaml", FOLDERS_TEMPLATE),
            ],
        );
        for (mut follow, unlocked) in [
            (no_app(), Picked::Put),
            (in_game("mine.yaml"), Picked::Asked),
        ] {
            let mut panel = picked_panel(PANEL_SIZE);
            let lock = |panel: &mut PickPanel| {
                let seen = panel.render().view.key;
                panel.press("lock", &seen, false, Gesture::Tap).unwrap();
            };
            lock(&mut panel);
            assert!(panel.is_locked());
            let shown = panel.render().generation;

            assert_eq!(
                said(pick_template(
                    &folders,
                    &mut follow,
                    &mut panel,
                    "keys.yaml"
                )),
                Err("The panel is locked: unlock it to change its template".to_string())
            );
            assert_eq!(panel.template_name(), Some("mine.yaml"));
            assert_eq!(panel.render().generation, shown);
            assert!(panel.is_locked());
            assert_eq!(panel.last_template(), Some("mine.yaml"));
            assert_eq!(saved_last(&panel).as_deref(), Some("mine.yaml"));
            assert_eq!(follow.question(), None);

            lock(&mut panel);
            assert_eq!(
                said(pick_template(
                    &folders,
                    &mut follow,
                    &mut panel,
                    "keys.yaml"
                )),
                Ok(unlocked)
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_list_says_what_the_panel_asks_and_whether_it_is_locked() {
        let (root, folders) = template_folders(
            "asks",
            &[("keys/template.yaml", KEYS_TEMPLATE)],
            &[("mine.yaml", FOLDERS_TEMPLATE)],
        );
        let list = |locked, question| {
            let mine = Some("mine.yaml");
            template_list_of(
                &folders,
                &[],
                OnPanel {
                    active: mine,
                    last: mine,
                    app: Some("Enshrouded"),
                    locked,
                    off: false,
                    question,
                },
                PANEL_SIZE,
                UiLanguage::English,
            )
        };
        let expected = |locked, question| TemplateListDto {
            active: Some(choice("mine.yaml", "mine")),
            app: Some("Enshrouded".into()),
            waiting: None,
            builtin: vec![choice("builtin:keys/", "keys/")],
            user: vec![choice("mine.yaml", "mine")],
            locked,
            question,
            panel_off: false,
            embedded: "Desktop".into(),
        };
        assert_eq!(names_of(list(false, None)), expected(false, None));
        assert_eq!(names_of(list(true, None)), expected(true, None));
        assert_eq!(
            names_of(list(false, Some("builtin:keys/"))),
            expected(false, Some(choice("builtin:keys/", "keys/")))
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// `REPEAT_TEMPLATE` on the panel in place of another one that looks the
    /// same, with the UI still showing that one. `quit` is in its sidebar.
    fn unseen_panel() -> (RepeatPanel, Arc<RecordingBackground>) {
        let (panel, background) = repeat_panel();
        let yaml = format!(
            "{REPEAT_TEMPLATE}    - {{ id: quit, position: {{ row: 1, col: 0 }}, action: \"app.quit\", label: \"Quit\" }}\n"
        );
        panel
            .lock()
            .unwrap()
            .switch_template("new.yaml", &TemplatePackage::single_file(yaml))
            .unwrap();
        (panel, background)
    }

    fn press_on<'a>(component_id: &'a str, view_key: &'a str, gesture: Gesture) -> ButtonInput<'a> {
        ButtonInput::Press {
            component_id,
            view_key,
            touch: false,
            gesture,
            confirmed: false,
        }
    }

    #[test]
    fn a_press_on_a_template_not_yet_seen_does_nothing() {
        // Buttons both have, one only the old one had, and a view only the
        // old one had.
        for (id, seen, gesture) in [
            ("plain", "root/main", Gesture::Tap),
            ("zoom", "root/main", Gesture::Down),
            ("lock", "root/main", Gesture::Tap),
            ("quit", "root/main", Gesture::Tap),
            ("gone", "root/main", Gesture::Tap),
            ("plain", "root/gone", Gesture::Tap),
        ] {
            let (panel, background) = unseen_panel();
            let before = serde_json::to_value(panel.lock().unwrap().render()).unwrap();

            let answer = answer_button(&panel, &PressGate::new(), press_on(id, seen, gesture))
                .unwrap_or_else(|why| panic!("{id} on {seen}: {why}"))
                .expect("the gate is open");

            // The view of the new one, as it was.
            assert_eq!(serde_json::to_value(&answer.view).unwrap(), before, "{id}");
            assert_eq!(answer.view.transition, "none", "{id}");
            assert!(!answer.quit && !answer.lock_changed, "{id}");
            assert!(!answer.settings_changed, "{id}");
            assert_eq!(answer.launch, None, "{id}");
            let panel = panel.lock().unwrap();
            assert_eq!(panel.input().recorded(), vec![], "{id}");
            assert_eq!(background.started().len(), 0, "{id}");
            assert!(!panel.is_locked(), "{id}");
            // Its view went with the answer.
            assert!(panel.is_seen(), "{id}");
        }
    }

    #[test]
    fn the_press_after_the_new_view_counts() {
        const M: ScanCode = ScanCode(50);
        let sent = |panel: &RepeatPanel| panel.lock().unwrap().input().recorded();
        let tap_of_m = vec![KeyEvent::down(M), KeyEvent::up(M)];

        // The view came with the answer to the first press…
        let (panel, _) = unseen_panel();
        tap(&panel, "plain").unwrap();
        assert_eq!(sent(&panel), vec![]);
        tap(&panel, "plain").unwrap();
        assert_eq!(sent(&panel), tap_of_m);

        // …or the panel asked for it before any.
        let (panel, _) = unseen_panel();
        panel.lock().unwrap().mark_seen();
        tap(&panel, "plain").unwrap();
        assert_eq!(sent(&panel), tap_of_m);
    }

    #[test]
    fn a_release_does_not_look_at_whether_the_template_was_seen() {
        let (panel, _) = unseen_panel();
        let release = ButtonInput::Release {
            component_id: "zoom",
        };
        let answer = answer_button(&panel, &PressGate::new(), release).unwrap();
        assert!(answer.is_some());
        assert!(!panel.lock().unwrap().is_seen());
        // So the press after it is still one on the old one.
        tap(&panel, "plain").unwrap();
        assert_eq!(panel.lock().unwrap().input().recorded(), vec![]);
    }

    // --- What closes Plinth from the panel ---

    /// Every way a tap of the panel can quit, in a template in Spanish: `quit` in the sidebar, `bye`
    /// on the page, `adios` only in Spanish, and `always` through the lock too. No other gesture and no
    /// state can.
    const QUIT_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: plain, position: { row: 0, col: 0 }, keys: "m", label: "Plain" }
      - { id: bye, position: { row: 0, col: 1 }, action: "app.quit", label: "Bye" }
      - { id: adios, position: { row: 0, col: 2 }, keys: "m", label: "Bye", languages: { es: { action: "app.quit" } } }
      - { id: always, position: { row: 0, col: 3 }, action: "app.quit", label: "Bye", disabled_when_locked: false }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: quit, position: { row: 1, col: 0 }, action: "app.quit", label: "Quit" }
"#;

    fn quit_panel() -> RepeatPanel {
        let mut panel = Panel::new(
            &TemplatePackage::single_file(QUIT_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        let spanish = LanguageTag::parse("es").unwrap();
        panel.set_languages(vec![spanish.clone()], Some(spanish));
        Mutex::new(panel)
    }

    /// A tap on `id` seen on the view `seen`, with or without the answer to the question.
    fn tap_seen(panel: &RepeatPanel, id: &str, seen: &str, confirmed: bool) -> Answer {
        let input = ButtonInput::Press {
            component_id: id,
            view_key: seen,
            touch: true,
            gesture: Gesture::Tap,
            confirmed,
        };
        answer_button(panel, &PressGate::new(), input)
            .unwrap_or_else(|why| panic!("{id}: {why}"))
            .expect("the gate is open")
    }

    #[test]
    fn a_quit_without_its_answer_closes_nothing() {
        for id in ["quit", "bye", "adios", "always"] {
            let panel = quit_panel();
            let seen = panel.lock().unwrap().render().view.key;
            let before = serde_json::to_value(panel.lock().unwrap().render()).unwrap();
            let sent = panel.lock().unwrap().input().recorded();

            // It is no error: the view, as it was.
            let answer = tap_seen(&panel, id, &seen, false);
            assert!(!answer.quit, "{id} closes with no answer");
            assert_eq!(serde_json::to_value(&answer.view).unwrap(), before, "{id}");
            assert!(!answer.settings_changed && !answer.lock_changed, "{id}");
            assert_eq!(answer.launch, None, "{id}");
            assert_eq!(panel.lock().unwrap().input().recorded(), sent, "{id}");
        }
        for id in ["quit", "bye", "adios", "always"] {
            let panel = quit_panel();
            let seen = panel.lock().unwrap().render().view.key;
            assert!(tap_seen(&panel, id, &seen, true).quit, "{id}");
        }
    }

    /// The panel still draws the lock on and Rust has let it go: the view is of the same key, so the
    /// press is taken as one made now.
    #[test]
    fn a_quit_drawn_with_the_lock_on_closes_nothing() {
        let panel = quit_panel();
        let seen = panel.lock().unwrap().render().view.key;
        assert!(tap_seen(&panel, "lock", &seen, false).view.locked);
        assert!(!tap_seen(&panel, "quit", &seen, false).quit);
        assert!(!tap_seen(&panel, "lock", &seen, false).view.locked);
        assert_eq!(panel.lock().unwrap().render().view.key, seen);

        assert!(!tap_seen(&panel, "quit", &seen, false).quit);
        assert!(tap_seen(&panel, "quit", &seen, true).quit);
    }

    #[test]
    fn the_mark_does_not_open_the_lock() {
        let panel = quit_panel();
        let seen = panel.lock().unwrap().render().view.key;
        // It marks no other press: the lock goes on as with a tap alone, and quits nothing.
        let locked = tap_seen(&panel, "lock", &seen, true);
        assert!(locked.view.locked && !locked.quit);
        for id in ["quit", "bye", "adios"] {
            assert!(!tap_seen(&panel, id, &seen, true).quit, "{id}");
        }
        assert!(panel.lock().unwrap().is_locked());
        // One the template lets through the lock still quits, with its answer.
        assert!(!tap_seen(&panel, "always", &seen, false).quit);
        assert!(tap_seen(&panel, "always", &seen, true).quit);
        // Nor does it make a key quit, or a view that has gone count.
        assert!(!tap_seen(&panel, "plain", &seen, true).quit);
        assert!(!tap_seen(&panel, "always", "root/gone", true).quit);
        // Nor a press on a template that was not on screen.
        let (panel, _) = unseen_panel();
        assert!(!tap_seen(&panel, "quit", "root/main", true).quit);
    }

    /// What ends the process, by file: the panel only with its answer, the tray and the settings with
    /// nothing left to save, and the end of a test. One more is a way out nobody has looked at.
    #[test]
    fn every_way_out_is_known() {
        let exits = |source: &str| -> Vec<String> {
            let lines: Vec<&str> = source.lines().map(str::trim).collect();
            let product = lines.iter().position(|line| *line == "mod tests {");
            let lines = &lines[..product.unwrap_or(lines.len())];
            let ends = |line: &str| line.contains("app.exit(") || line.contains(".request_exit(");
            (0..lines.len())
                .filter(|&at| ends(lines[at]))
                .map(|at| match (lines[at], lines[at - 1]) {
                    ("app.exit(0);", before) if before.starts_with("if ") => before.to_string(),
                    (line, _) => line.to_string(),
                })
                .collect()
        };
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = BTreeMap::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|extension| extension == "rs") {
                let ways = exits(&std::fs::read_to_string(&path).unwrap());
                if !ways.is_empty() {
                    let name = path.file_name().unwrap().to_string_lossy().into_owned();
                    found.insert(name, ways);
                }
            }
        }
        let known = |name: &str, way: &str| (name.to_string(), vec![way.to_string()]);
        assert_eq!(
            found,
            BTreeMap::from([
                known(
                    "commands.rs",
                    "if answer.quit && !asks_first(&app, AfterClose::Quit) {"
                ),
                known("editor.rs", "AfterClose::Quit => app.exit(0),"),
                known("test_mode.rs", "app.exit(0);"),
                known("tray.rs", "if !asks_first(app, AfterClose::Quit) {"),
            ])
        );
    }

    /// What the interface asks for by a name nobody answers fails only once it is
    /// open.
    #[test]
    fn what_the_panel_asks_for_is_there() {
        let api = include_str!("../../../ui/src/adapters/panelApi.ts");
        let run = include_str!("lib.rs");
        let handler = run.split("generate_handler![").nth(1).unwrap();
        let handler = handler.split(']').next().unwrap();
        let there: Vec<&str> = handler
            .split(',')
            .filter_map(|command| Some(command.trim().rsplit_once("::")?.1))
            .collect();
        let asked: Vec<&str> = api
            .split("invoke")
            .skip(1)
            .filter_map(|call| call.split_once("(\"")?.1.split('"').next())
            .collect();
        assert!(asked.contains(&"widget_looks"), "{asked:?}");
        for command in asked {
            assert!(there.contains(&command), "`{command}` is not a command");
        }
    }
}
