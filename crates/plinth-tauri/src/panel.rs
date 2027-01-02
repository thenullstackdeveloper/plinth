//! The panel's state and behaviour, free of Tauri: a template, its runtime
//! state and the ports it dispatches through. The Tauri commands only translate
//! to and from this type, so everything here is testable with the fakes of
//! `plinth-application`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use plinth_application::ports::KeyStateReader;
use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion, MovingPictures};
use plinth_application::usecases::{
    can_unlock, check_held, image_id, loop_failed, release_repeat, stop_repeats, watches_held_keys,
};
use plinth_application::{
    ask_widgets, check_colours, check_widgets, look_key, navigate, press, query_render_state_with,
    read_for_widgets, read_sources, reading_now, release_all, ActionKind, ActiveView, AppError,
    Background, Clock, ColourNote, ComponentView, ConfigStore, CursorKeeper, GameKeybindProvider,
    GestureView, InputSender, Launchers, NoBackground, NoCursorKeeper, NoLaunchers, NoReadings,
    NoWidgets, NotingStops, Outcome, PageView, PluginPrefs, Prefs, Shape, Stopped, StoreError,
    SystemReadings, UprightBar, WidgetNote, WidgetUnit, WidgetValueView, WidgetView, Widgets,
    ASK_EVERY,
};
use plinth_domain::template::LoopEffect;
use plinth_domain::{
    Action, AppAction, BarShape, Component, ComponentId, Effects, Gesture, GestureTimes,
    HoldEffect, ImageAsset, ImageOrigin, ImageRef, InvalidViewId, LanguageTag, LauncherName, Level,
    LongPressEffect, NavIntent, NavTransition, PageTransition, PanelSize, PressEffect, Refusal,
    Room, RuntimeState, SidebarSide, Template, Values, ViewKey, WidgetName,
};
use plinth_infra::key_state::NullKeyState;
use plinth_infra::launchers::{LaunchersFileError, LAUNCHERS_FILE};
use plinth_infra::template_dir::TemplatePackage;
use plinth_infra::template_fs::{FsTemplateSource, Loaded};
use plinth_infra::template_text::EditLanguages;
use serde::{Deserialize, Serialize};

use crate::commands::TemplateErrorPayload;
use crate::data_uri;
use crate::device_fit::Fit;
use crate::readings::{ForWidgets, LastRead, Schedule};
use crate::say::{Failure, ReasonDto, UiLanguage};
use crate::templates::{Refusal as NotShown, TemplateRefusal};
use crate::window::{monitor_of, MonitorInfo};

/// A template of one page with one button.
#[cfg(test)]
pub const ONE_BUTTON_TEMPLATE: &str = include_str!("../tests/fixtures/templates/one-button.yaml");

/// A template of three pages, with folders and every button of the sidebar.
#[cfg(test)]
pub const FOLDERS_TEMPLATE: &str = include_str!("../tests/fixtures/templates/folders.yaml");

/// A template of three pages of plain keys, with no folders.
#[cfg(test)]
pub const KEYS_TEMPLATE: &str = include_str!("../tests/fixtures/templates/keys.yaml");

/// The template the panel opens with when no template of the folders reads
/// and loads: the built-in `desktop/` without its icons, since a template of
/// a single file cannot bring images.
pub const DESKTOP_FALLBACK_TEMPLATE: &str = include_str!("../templates/desktop-fallback.yaml");

/// The size of the panel as a window, and with no display chosen. It is
/// also the reference size: the templates Plinth ships and the format's
/// reference templates must fit it. A template is checked against the size
/// the panel has (see `window::panel_size`).
pub const PANEL_SIZE: PanelSize = PanelSize {
    width: 900,
    height: 300,
};

/// A change of view the UI asks for: the swipes' next and previous page,
/// or any other move through the pages and folders. Mirrors `NavIntent`; a
/// page or folder id in transport form (`main`, `tools`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NavIntentDto {
    NextPage,
    PrevPage,
    GoToPage { page: String },
    OpenFolder { folder: String },
    Back,
    Home,
}

impl NavIntentDto {
    /// The intent, or `PanelError::BadView` for an id that does not parse.
    pub fn to_intent(&self) -> Result<NavIntent, PanelError> {
        let invalid = PanelError::BadView;
        Ok(match self {
            NavIntentDto::NextPage => NavIntent::NextPage,
            NavIntentDto::PrevPage => NavIntent::PrevPage,
            NavIntentDto::GoToPage { page } => NavIntent::GoToPage(page.parse().map_err(invalid)?),
            NavIntentDto::OpenFolder { folder } => {
                NavIntent::OpenFolder(folder.parse().map_err(invalid)?)
            }
            NavIntentDto::Back => NavIntent::Back,
            NavIntentDto::Home => NavIntent::Home,
        })
    }
}

/// A gesture other than the tap, as the UI names it in `press`:
/// `"longPress"`, `"doubleTap"`, or `"down"`, the pointer going down on a
/// button that `repeats`. A tap sends none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GestureDto {
    LongPress,
    DoubleTap,
    Down,
}

impl From<GestureDto> for Gesture {
    fn from(gesture: GestureDto) -> Self {
        match gesture {
            GestureDto::LongPress => Gesture::LongPress,
            GestureDto::DoubleTap => Gesture::DoubleTap,
            GestureDto::Down => Gesture::Down,
        }
    }
}

/// How the UI names a change of view, in `RenderView.transition`.
pub fn transition_name(transition: NavTransition) -> &'static str {
    match transition {
        NavTransition::None => "none",
        NavTransition::Next => "next",
        NavTransition::Prev => "prev",
        NavTransition::Push => "push",
        NavTransition::Pop => "pop",
        NavTransition::Replace => "replace",
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PanelError {
    #[error("action: {0}")]
    Action(AppError),
    /// A view the UI names that no template can have.
    #[error("view: {0}")]
    BadView(InvalidViewId),
    /// The lock or a page edge refused the request. Not an error for the user.
    #[error("blocked: {0}")]
    Blocked(Refusal),
}

impl PanelError {
    /// Why it failed, for the user, in `language`.
    pub fn reason(&self, language: UiLanguage) -> String {
        let technical = |why: String| language.explain(&Failure::Technical(&why));
        match self {
            Self::Action(AppError::Input(error)) => language.explain(&Failure::Press(error)),
            Self::Action(error) => technical(error.to_string()),
            Self::BadView(error) => technical(error.to_string()),
            Self::Blocked(refusal) => technical(refusal.to_string()),
        }
    }
}

/// Something that did not load when Plinth started. It is kept as it is and
/// said when it is asked for, in the language of then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupError {
    /// The last template.
    Template(TemplateRefusal),
    /// The user's launchers.
    Launchers(LaunchersFileError),
    /// A template called `name` that was not all deleted, once the settings where it was
    /// asked for were closed; `deleting`, the applications that still have it, if it is gone.
    NotDeleted {
        name: String,
        reason: ReasonDto,
        deleting: Vec<String>,
    },
}

impl From<TemplateRefusal> for StartupError {
    fn from(refusal: TemplateRefusal) -> Self {
        Self::Template(refusal)
    }
}

impl StartupError {
    /// What the error card says of it, in `language`.
    pub fn card(&self, language: UiLanguage) -> TemplateErrorPayload {
        match self {
            Self::Template(refusal) => {
                let reason = refusal.reason(language);
                TemplateErrorPayload {
                    name: refusal.shown(language).to_string(),
                    message: reason.message,
                    original: reason.original,
                    deleting: None,
                }
            }
            Self::Launchers(error) => TemplateErrorPayload {
                name: LAUNCHERS_FILE.to_string(),
                message: language.explain(&Failure::LaunchersIgnored(error)),
                original: None,
                deleting: None,
            },
            Self::NotDeleted {
                name,
                reason,
                deleting,
            } => TemplateErrorPayload {
                name: name.clone(),
                message: reason.message.clone(),
                original: reason.original.clone(),
                deleting: Some(deleting.clone()),
            },
        }
    }
}

/// Not saved, they are only not remembered on the next launch, so it is logged and
/// the panel keeps working.
fn log_unsaved(why: Option<StoreError>) {
    if let Some(e) = why {
        eprintln!("plinth: could not save the preferences: {e}");
    }
}

/// The panel's error for `e`.
fn map_app_error(e: AppError) -> PanelError {
    match e {
        AppError::Refused(refusal) => PanelError::Blocked(refusal),
        other => PanelError::Action(other),
    }
}

/// What the UI renders. Serializable here because the core DTOs cannot depend
/// on `serde` (see `scripts/fitness.sh`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderView {
    /// How many templates the panel has loaded: a new one is a new
    /// generation, never a change of page.
    pub generation: u64,
    /// The language the template is shown in, `null` when nothing says it.
    pub language: Option<String>,
    /// The view on screen: its key, where it sits and its page.
    pub view: ViewDto,
    /// How this view came from the one before, as Rust decided it: `"none"`,
    /// `"next"`, `"prev"`, `"push"`, `"pop"` or `"replace"`.
    pub transition: &'static str,
    pub locked: bool,
    /// Whether a swipe now would change page, as the template's
    /// `swipe_disabled_when_locked` and the lock decide it: the UI drags and
    /// swipes only when it is `true`.
    pub can_swipe: bool,
    pub sidebar: Vec<ComponentDto>,
    /// Whether the sidebar draws its indicator strip: the template, as it
    /// was loaded and not as the launchers filter it, has more than one page
    /// at the root or a folder.
    pub sidebar_indicator: bool,
    /// `"left"` or `"right"`, or `"top"` or `"bottom"` on a device held upright.
    pub sidebar_side: &'static str,
    /// The name of the template's theme, `default` when it names none. The
    /// UI writes it on the panel for tests only; `theme` carries its values.
    pub theme_name: String,
    /// CSS custom property → value, for every design token; an object in JSON.
    pub theme: BTreeMap<String, String>,
    /// How long the change of page takes, in milliseconds.
    pub page_transition_ms: u16,
    /// The template's change of page, press feedback and long-press feedback.
    pub effects: EffectsDto,
    /// How long a press is held before it is a long press, and how soon a
    /// second tap makes a double tap.
    pub gestures: GesturesDto,
    /// The square keys the page area holds at the panel's size.
    pub grid: GridDto,
    /// How the panel moves, as the user chose it: `"always"`, `"system"` or
    /// `"reduced"`, as [`motion_name`] names it. The UI slides and zooms or
    /// fades as it says, and asks the system only with `"system"`.
    pub motion: &'static str,
    /// How much the pictures move, as the user chose it: `"quality"`,
    /// `"balanced"` or `"performance"`, as [`moving_pictures_name`] names it.
    /// The UI paints each image, its `-balanced` or its `-still` as it says.
    pub moving_pictures: &'static str,
    /// Whether the mouse is kept off the panel, as last chosen, whether or
    /// not it acts now: the UI shows the mouse button pressed while it is
    /// `true`.
    pub mouse_guard: bool,
    /// The one image behind the whole panel, pages and sidebar alike: a key
    /// of `template_images`. Left out when the template has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_background_id: Option<String>,
}

/// Where the view on screen sits: its deck (`root` or a folder's name), its
/// page's place in it, from 0, how many pages the deck has, the open folders
/// on the way to it (outermost first, none at the root) and the page's
/// `name`, `null` without one.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationDto {
    pub deck: String,
    pub page_index: usize,
    pub page_count: usize,
    pub trail: Vec<CrumbDto>,
    pub page_name: Option<String>,
}

/// One open folder of a location: its id, and the name the strip shows,
/// its `name` or, without one, its id. Rust resolves which.
#[derive(Debug, Serialize)]
pub struct CrumbDto {
    pub id: String,
    pub name: String,
}

/// The view on screen: its key in transport form (`root/main`), where it sits
/// and its page. The UI only sends the key back.
#[derive(Debug, Serialize)]
pub struct ViewDto {
    pub key: String,
    pub location: LocationDto,
    pub page: PageViewDto,
}

/// What a panel command answers: the view to draw, whether the app must
/// quit, the launcher it must open once the panel is let go, and whether a
/// setting Plinth settings shows changed. A press or a swipe the lock or the
/// view refused is not an error: its answer is the unchanged view.
#[derive(Debug)]
pub struct Answer {
    pub view: RenderView,
    pub quit: bool,
    pub launch: Option<LauncherName>,
    /// Whether the press changed the mouse guard or where the sidebar goes, so
    /// Plinth settings reads them again.
    pub settings_changed: bool,
    /// Whether the press locked the panel or unlocked it.
    pub lock_changed: bool,
}

impl Answer {
    /// The answer of a press that did nothing but show `view`.
    pub fn unchanged(view: RenderView) -> Self {
        Self {
            view,
            quit: false,
            launch: None,
            settings_changed: false,
            lock_changed: false,
        }
    }
}

/// How large a button of the sidebar is at least, as a theme says it and as the
/// UI reads it.
const TOUCH_TARGET: &str = "size.touch-target.min";
const TOUCH_TARGET_VARIABLE: &str = "--plinth-size-touch-target-min";

/// How the UI names a layout, in `GridDto.mode` and in the settings.
pub fn layout_name(layout: Layout) -> &'static str {
    match layout {
        Layout::Fill => "fill",
        Layout::FixedKeys => "fixed",
    }
}

/// How the UI names a motion, in `RenderView.motion` and in the settings.
pub fn motion_name(motion: Motion) -> &'static str {
    match motion {
        Motion::Always => "always",
        Motion::System => "system",
        Motion::Reduced => "reduced",
    }
}

/// How the UI names how much the pictures move, in
/// `RenderView.moving_pictures` and in the settings.
pub fn moving_pictures_name(moving: MovingPictures) -> &'static str {
    match moving {
        MovingPictures::Quality => "quality",
        MovingPictures::Balanced => "balanced",
        MovingPictures::Performance => "performance",
    }
}

/// The keys of a page: as many square keys of side `key_size` as fit the
/// page area, in `cols` columns and `rows` rows. With `mode` `"fixed"` the UI
/// draws them all; with `"fill"` it stretches the page's own grid over the
/// area, and `key_size` is the smallest a key can get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridDto {
    pub cols: u32,
    pub rows: u32,
    /// The side of a key, in logical pixels: the key size in use
    /// ([`Panel::key_in_use`]) or the theme's `size.button.min`, whichever is
    /// larger.
    pub key_size: u16,
    /// How the page lays its buttons out: `"fill"` or `"fixed"`.
    pub mode: &'static str,
}

/// The template's effects, by their name in the catalogue.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectsDto {
    /// `"slide"`, `"fade"` or `"none"`.
    pub page_transition: &'static str,
    /// `"lighten"`, `"sink"` or `"none"`.
    pub press: &'static str,
    /// `"fill"`, `"pulse"` or `"none"`.
    pub long_press: &'static str,
    /// `"glow"` or `"none"`.
    pub hold: &'static str,
    /// `"pulse"`, `"glow"` or `"none"`.
    #[serde(rename = "loop")]
    pub loop_effect: &'static str,
}

/// The template's gesture times, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GesturesDto {
    /// How long a press is held before it is a long press.
    pub long_press_ms: u64,
    /// How soon after a tap a second one makes a double tap.
    pub double_tap_ms: u64,
}

impl From<GestureTimes> for GesturesDto {
    fn from(times: GestureTimes) -> Self {
        let ms =
            |duration: std::time::Duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
        Self {
            long_press_ms: ms(times.long_press()),
            double_tap_ms: ms(times.double_tap()),
        }
    }
}

/// A gesture of a button other than the tap: only whether it would do what
/// it says now, never what it sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GestureStateDto {
    /// Whether the gesture now would do what it says: false when the lock
    /// or the view would refuse it. The UI then draws no long-press effect.
    pub enabled: bool,
}

impl From<GestureView> for GestureStateDto {
    fn from(view: GestureView) -> Self {
        Self {
            enabled: view.enabled,
        }
    }
}

impl From<Effects> for EffectsDto {
    fn from(effects: Effects) -> Self {
        Self {
            page_transition: match effects.page_transition {
                PageTransition::Slide => "slide",
                PageTransition::Fade => "fade",
                PageTransition::None => "none",
            },
            press: match effects.press {
                PressEffect::Lighten => "lighten",
                PressEffect::Sink => "sink",
                PressEffect::None => "none",
            },
            long_press: match effects.long_press {
                LongPressEffect::Fill => "fill",
                LongPressEffect::Pulse => "pulse",
                LongPressEffect::None => "none",
            },
            hold: match effects.hold {
                HoldEffect::Glow => "glow",
                HoldEffect::None => "none",
            },
            loop_effect: match effects.loop_effect {
                LoopEffect::Pulse => "pulse",
                LoopEffect::Glow => "glow",
                LoopEffect::None => "none",
            },
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageViewDto {
    pub components: Vec<ComponentDto>,
    pub rows: u32,
    pub cols: u32,
    /// The page's background, its own or the template's default: a key of
    /// `template_images`. Left out when the page has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentDto {
    pub id: String,
    /// The component's cell, zero-based; the UI places it at `row + 1`.
    pub row: u16,
    pub col: u16,
    /// The rows and the columns it covers from there. Each is left out when
    /// it is 1, as in the sidebar.
    #[serde(skip_serializing_if = "is_one")]
    pub row_span: u16,
    #[serde(skip_serializing_if = "is_one")]
    pub col_span: u16,
    pub label: Option<String>,
    /// The smaller line under the label, in the template's language and
    /// with its value written in; never the button's name. Left out when
    /// the button has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sublabel: Option<String>,
    /// `"game"`, `"app"`, `"keys"`, `"steps"` or `"hold"`, or `"none"` for
    /// a button with no tap, which only shows and is not pressed.
    pub action_kind: &'static str,
    /// The app action a component triggers (`"toggle_lock"`, …), or `None`
    /// for a game action. Lets the UI tell the lock button apart.
    pub app_action: Option<&'static str>,
    /// The image that fills the button: a key of `template_images`, never
    /// the image itself. Left out when the button has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_id: Option<String>,
    /// The icon next to the label, a key of `template_images` too. Left out
    /// when the button has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_id: Option<String>,
    /// The icon is one Plinth brings, by name: the UI draws it as a mask in
    /// the colour of the button's text. Left out for an icon from a file, or
    /// none, which keeps its own colours.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub icon_mask: bool,
    /// The label is hidden from view but stays the button's name. Left out
    /// when it is shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_label: bool,
    /// The button's own colours: CSS custom property → value, like `theme`,
    /// with only the tokens its `style` gives. Left out when it has none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub style: BTreeMap<String, String>,
    /// The button's long press: whether it would do what it says now. Left
    /// out when the button has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long_press: Option<GestureStateDto>,
    /// The button's double tap: whether it would do what it says now. Left
    /// out when the button has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub double_tap: Option<GestureStateDto>,
    /// Whether a tap now would do what the key says: false when the lock
    /// or the view would refuse it. Always present.
    pub enabled: bool,
    /// What the button keeps running now, such as `{ "kind": "hold" }` or
    /// `{ "kind": "loop", "everyMs": 1000 }`. Left out when nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<ActiveDto>,
    /// Whether the button sends its keys while the pointer stays on it (a
    /// `repeat`): the UI presses it with `"down"` as the pointer goes down
    /// and calls `release_press` as it lifts. Left out when it does not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeats: bool,
    /// The widget the button shows. Left out when it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget: Option<WidgetDto>,
}

/// The widgets there are, as the user has them on a panel.
pub struct ChosenWidgets {
    pub all: Arc<dyn Widgets>,
    /// Those that are asked nothing: the user turned them off, or they stopped.
    pub off: BTreeSet<WidgetName>,
    /// The user's own settings of each.
    pub mine: BTreeMap<WidgetName, Values>,
}

/// What a widget shows now: what its brain answered, already checked, and how its
/// drawing is painted. The colours of its key are in the button's `style`, and its
/// picture in `image_id`, as those of any other button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetDto {
    /// Its drawing: a key of `widget_looks`. Empty for a widget nobody has.
    pub look: String,
    /// Where the drawing goes: `"square"`, beside the text or over it, or
    /// `"wide"`, under it.
    pub shape: &'static str,
    /// Whether the edge of the key beats in the alarm.
    pub beats: bool,
    /// `"ok"`, `"warn"` or `"alarm"`.
    pub level: &'static str,
    /// What the brain tells its drawing, by name.
    pub numbers: BTreeMap<String, i32>,
    /// The parts of the drawing, by name, each as CSS writes it.
    pub parts: BTreeMap<String, String>,
    /// `null` for a value not read yet, or that cannot be read.
    pub value: Option<WidgetValueDto>,
    /// The value is hidden from view.
    pub hide_value: bool,
}

/// The value of a widget: its number, as the language of the template writes it,
/// and its unit, `"percent"` or `"gb"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetValueDto {
    pub text: String,
    pub unit: &'static str,
}

/// `level` as the UI knows it.
pub(crate) fn level_name(level: Level) -> &'static str {
    match level {
        Level::Ok => "ok",
        Level::Warn => "warn",
        Level::Alarm => "alarm",
    }
}

impl From<WidgetView> for WidgetDto {
    fn from(view: WidgetView) -> Self {
        WidgetDto {
            look: view.look,
            shape: match view.shape {
                Shape::Square => "square",
                Shape::Wide => "wide",
            },
            beats: view.beats,
            level: level_name(view.level),
            numbers: view
                .numbers
                .into_iter()
                .map(|(name, number)| (name.as_str().to_string(), number))
                .collect(),
            parts: view
                .parts
                .into_iter()
                .map(|(name, value)| (name.as_str().to_string(), value))
                .collect(),
            value: view
                .value
                .map(|WidgetValueView { text, unit }| WidgetValueDto {
                    text,
                    unit: match unit {
                        WidgetUnit::Percent => "percent",
                        WidgetUnit::Gigabytes => "gb",
                    },
                }),
            hide_value: view.hide_value,
        }
    }
}

/// What a button keeps running, by its `kind`, and for a loop or a repeat
/// how often a round starts, so the UI can beat with it: never its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ActiveDto {
    /// It holds a key down until its next gesture.
    Hold,
    /// It runs a loop until its next gesture, a round every `every_ms`.
    Loop {
        #[serde(rename = "everyMs")]
        every_ms: u64,
    },
    /// It repeats while the pointer stays on it, its keys every `every_ms`.
    Repeat {
        #[serde(rename = "everyMs")]
        every_ms: u64,
    },
}

impl ActiveDto {
    /// What `view` says `component` keeps running; the period of a loop or
    /// a repeat is that of the one the button has, on any gesture (`build`
    /// allows one).
    fn of(view: ActiveView, component: Option<&Component>) -> Self {
        let every_ms = || component.and_then(every_ms_of).unwrap_or(0);
        match view {
            ActiveView::Holding => ActiveDto::Hold,
            ActiveView::Looping => ActiveDto::Loop {
                every_ms: every_ms(),
            },
            ActiveView::Repeating => ActiveDto::Repeat {
                every_ms: every_ms(),
            },
        }
    }
}

/// How often a round of the loop or the repeat of `component` starts, in
/// milliseconds, if it has one.
fn every_ms_of(component: &Component) -> Option<u64> {
    let ms = |every: std::time::Duration| u64::try_from(every.as_millis()).unwrap_or(u64::MAX);
    component.actions().find_map(|(_, action)| match action {
        Action::Loop(looped) => Some(ms(looped.every)),
        Action::Repeat(repeat) => Some(ms(repeat.every)),
        Action::App(_)
        | Action::Game(_)
        | Action::Keys(_)
        | Action::Sequence(_)
        | Action::Hold(_) => None,
    })
}

/// Does `put` to `panel`, and says too whether that unlocked it.
pub(crate) fn unlocking<I, P, C, S, T>(
    panel: &mut Panel<I, P, C, S>,
    put: impl FnOnce(&mut Panel<I, P, C, S>) -> T,
) -> (T, bool)
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let was_locked = panel.is_locked();
    let done = put(panel);
    (done, was_locked && !panel.is_locked())
}

pub struct Panel<I, P, C, S>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    /// The template as it was loaded: what every fit check goes on, so a
    /// template that fits keeps fitting whatever launchers show.
    full_template: Template,
    /// What was not read of what `full_template` changes of its widgets.
    widget_notes: Vec<(WidgetName, WidgetNote)>,
    /// The template on screen: `full_template` in the language it takes
    /// for `languages` (`Template::language_for`), with only the launchers
    /// `launchers` shows (`Template::shown`). The view, the presses and the
    /// navigation go on it.
    template: Template,
    /// The languages of the user interface, the one the user prefers first;
    /// none, so every button is its own, until the composition root sets
    /// them. Every template is shown in them.
    languages: Vec<LanguageTag>,
    /// The first language of the system, the one of the keys of every
    /// template (`Template::keys_language_for`). The one the user chooses
    /// does not change it.
    keys: Option<LanguageTag>,
    /// The language the template on screen is read in, if anything says it
    /// (`Template::spoken_language`).
    spoken: Option<LanguageTag>,
    /// The language Plinth speaks, English until the composition root sets
    /// it: the one the numbers of a template go in when nothing says the
    /// template's.
    own_language: LanguageTag,
    /// The language the user chose; `None` follows the system. It is kept
    /// with the other preferences, and `languages` starts with it.
    language: Option<LanguageTag>,
    /// The launchers the buttons open; `NoLaunchers`, which shows none,
    /// until the composition root sets the user's.
    launchers: Arc<dyn Launchers>,
    /// What did not load when Plinth started, until the UI asks for it once
    /// (`take_startup_errors`): it is not listening yet then.
    startup_errors: Vec<StartupError>,
    /// The template on screen, by file name; `None` for the embedded one.
    template_name: Option<String>,
    /// The template the user last chose, as saved in the prefs. It only
    /// changes on a switch, so a fallback at startup never overwrites it.
    last_template: Option<String>,
    /// Whether the template on screen is there for the application in use,
    /// and not because the user chose it; or, once that one is left, because
    /// the user's could not come back.
    for_app: bool,
    /// Whether the displays asked for another template while the panel was
    /// locked.
    held_back: bool,
    /// How each template was when an application took its place, by its key,
    /// to find it so when it comes back. Forgotten when Plinth ends, when the
    /// panel takes another size, and when the display it is on goes.
    left: BTreeMap<String, RuntimeState>,
    /// Whether the template on screen is to start over the next time it comes
    /// by itself, so how it is left now does not count.
    starts_over: bool,
    /// The system's name for the display the panel is on, as last read.
    monitor: Option<String>,
    /// Whether the UI has asked for the view of the template on screen. Until
    /// then a press was made on the one before.
    seen: bool,
    /// Where the panel goes, as the user chose it in the settings.
    display: DisplayPrefs,
    /// The side of a page key the user chose, even where the template on
    /// screen does not fit it: see [`Panel::key_in_use`].
    key_size: KeySize,
    /// How the page lays out its buttons, as the user chose it.
    layout: Layout,
    /// How the panel moves, as the user chose it.
    motion: Motion,
    /// How much the pictures move, as the user chose it.
    moving_pictures: MovingPictures,
    /// Whether the panel is shown on this computer, as the user chose it.
    on_screen: bool,
    /// Whether the mouse is kept off the panel, as the user chose it.
    keep_mouse_off: bool,
    /// Whether the windows of other applications are kept off the panel, as
    /// the user chose it.
    keep_windows_off: bool,
    /// Where the sidebar goes on a device held upright, as it was saved. The
    /// panel of this computer does not use it.
    upright_bar: UprightBar,
    /// `keep_mouse_off`, while the panel is shown ([`Panel::set_guards`]).
    /// Shared with what keeps the mouse off, which reads it on its own thread.
    mouse_guard: Arc<AtomicBool>,
    /// `keep_windows_off` in the same way.
    window_guard: Arc<AtomicBool>,
    /// The room the panel has, in logical pixels. The template on screen
    /// always fits it, with `Small` keys at least.
    room: Room,
    state: RuntimeState,
    /// How many templates the panel has loaded, the first one included. It
    /// is part of every image id, so an id never outlives its template.
    generation: u64,
    /// Image id → `data:` URI of the template on screen, encoded once when it
    /// loads; the slowed ones, when they are chosen.
    images: BTreeMap<String, String>,
    provider: P,
    input: I,
    clock: C,
    config: S,
    /// Puts the pointer back after a touch; `NoCursorKeeper` until the
    /// composition root sets the platform's.
    cursor: Arc<dyn CursorKeeper>,
    /// Runs the buttons' loops; `NoBackground`, which runs none, until the
    /// composition root sets the app's.
    background: Arc<dyn Background>,
    /// Tells whether the key of a `hold` is still down; `NullKeyState`,
    /// always down, until the composition root sets the platform's.
    key_state: Arc<dyn KeyStateReader>,
    /// Wakes the thread that watches the held keys, after a press that
    /// leaves one down to watch; does nothing until the composition root
    /// sets it.
    held_waker: Arc<dyn Fn() + Send + Sync>,
    /// Reads what the buttons show; `NoReadings`, which reads nothing,
    /// until the composition root sets the platform's.
    readings: Arc<dyn SystemReadings>,
    /// The widgets the buttons show; `NoWidgets`, which has none, until the
    /// composition root sets those of Plinth.
    widgets: Arc<dyn Widgets>,
    /// The widgets that are asked nothing: the user turned them off, or they stopped.
    off: BTreeSet<WidgetName>,
    /// The user's own settings of the widgets.
    mine: BTreeMap<WidgetName, Values>,
    /// What the widgets were told last of the system.
    last_read: LastRead,
    /// The widgets that stopped as this panel asked them, until somebody takes them.
    stopped: Vec<(WidgetName, Stopped)>,
    /// When each button on screen that shows a source or a widget is read next.
    schedule: Schedule,
}

impl<I, P, C, S> Panel<I, P, C, S>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    pub fn new(
        package: &TemplatePackage,
        provider: P,
        input: I,
        clock: C,
        config: S,
        size: PanelSize,
    ) -> Result<Self, NotShown> {
        let source = FsTemplateSource::new(provider.catalog()).map_err(NotShown::DidNotLoad)?;
        let Loaded {
            template,
            widget_notes,
            ..
        } = source.load_noting(package).map_err(NotShown::DidNotLoad)?;
        // Saved preferences win over the template; none yet means first launch.
        let saved = config.load().ok();
        let key_size = saved
            .as_ref()
            .map(|prefs| prefs.key_size)
            .unwrap_or_default();
        template
            .check_fit_keys(size, KeySize::Small.px())
            .map_err(|e| NotShown::DoesNotFit(Box::new(e)))?;
        let layout = saved.as_ref().map(|prefs| prefs.layout).unwrap_or_default();
        let motion = saved.as_ref().map(|prefs| prefs.motion).unwrap_or_default();
        let moving_pictures = saved
            .as_ref()
            .map(|prefs| prefs.moving_pictures)
            .unwrap_or_default();
        // On at the first launch, before there are prefs to say otherwise.
        let on = |choice: fn(&Prefs) -> bool| saved.as_ref().map(choice).unwrap_or(true);
        let on_screen = on(|prefs| prefs.panel_on_screen);
        let keep_mouse_off = on(|prefs| prefs.keep_mouse_off);
        let keep_windows_off = on(|prefs| prefs.keep_windows_off);
        let upright_bar = saved
            .as_ref()
            .map(|prefs| prefs.upright_bar)
            .unwrap_or_default();
        let side = saved
            .as_ref()
            .map(|prefs| prefs.sidebar_side)
            .unwrap_or(template.sidebar().default_side);
        let display = saved
            .as_ref()
            .map(|prefs| prefs.display.clone())
            .unwrap_or_default();
        let language = saved.as_ref().and_then(|prefs| prefs.language.clone());
        let last_template = saved.and_then(|prefs| prefs.last_template);
        let generation = 1;
        let images = encode_images(&template, generation, moving_pictures);
        let launchers: Arc<dyn Launchers> = Arc::new(NoLaunchers);
        let languages = Vec::new();
        let own_language = LanguageTag::english();
        let (shown, spoken) = shown_with(
            &template,
            &languages,
            None,
            &own_language,
            launchers.as_ref(),
        );
        // Home is the first page left on screen, not the template's.
        let state = RuntimeState::new(side, shown.home().clone());
        let panel = Self {
            template: shown,
            full_template: template,
            widget_notes,
            languages,
            keys: None,
            spoken,
            own_language,
            language,
            launchers,
            startup_errors: Vec::new(),
            template_name: None,
            last_template,
            for_app: false,
            held_back: false,
            left: BTreeMap::new(),
            starts_over: false,
            monitor: None,
            seen: true,
            display,
            key_size,
            layout,
            motion,
            moving_pictures,
            on_screen,
            keep_mouse_off,
            keep_windows_off,
            upright_bar,
            mouse_guard: Arc::default(),
            window_guard: Arc::default(),
            room: Room::beside(size),
            state,
            generation,
            images,
            provider,
            input,
            clock,
            config,
            cursor: Arc::new(NoCursorKeeper),
            background: Arc::new(NoBackground),
            key_state: Arc::new(NullKeyState),
            held_waker: Arc::new(|| {}),
            readings: Arc::new(NoReadings),
            widgets: Arc::new(NoWidgets),
            off: BTreeSet::new(),
            mine: BTreeMap::new(),
            last_read: LastRead::default(),
            stopped: Vec::new(),
            schedule: Schedule::new(),
        };
        panel.set_guards();
        Ok(panel)
    }

    /// Names the template the panel was opened with (its key, see
    /// `templates::parse_template_key`).
    pub fn named(mut self, name: Option<String>) -> Self {
        self.template_name = name;
        self
    }

    /// The key of the template on screen, if it came from a templates folder.
    pub fn template_name(&self) -> Option<&str> {
        self.template_name.as_deref()
    }

    /// The template on screen as it was loaded, before any language or
    /// launcher is applied: what Plinth settings checks.
    pub fn loaded_template(&self) -> &Template {
        &self.full_template
    }

    /// What is wrong with what the template on screen says of its widgets: what was
    /// not read of it, and what the widgets there are do not take.
    pub fn widget_notes(&self) -> Vec<(WidgetName, WidgetNote)> {
        let read = self.widget_notes.iter().cloned();
        read.chain(check_widgets(&self.full_template, self.widgets.as_ref()))
            .collect()
    }

    /// The colours it writes for its widgets that are not told from their keys, or
    /// cannot be measured.
    pub fn widget_colours(&self) -> Vec<(WidgetName, ColourNote)> {
        check_colours(&self.full_template, self.widgets.as_ref())
    }

    /// Replaces the template with `package`, chosen by the user as `name`.
    /// On success the panel starts over on page 0, unlocked, on the same
    /// side, with new image ids, and the choice is saved; a template that
    /// does not load or does not fit the panel's room changes nothing.
    pub fn switch_template(
        &mut self,
        name: &str,
        package: &TemplatePackage,
    ) -> Result<(), NotShown> {
        let source =
            FsTemplateSource::new(self.provider.catalog()).map_err(NotShown::DidNotLoad)?;
        let loaded = source.load_noting(package).map_err(NotShown::DidNotLoad)?;
        loaded
            .template
            .check_fit_in(self.room, KeySize::Small.px())
            .map_err(|e| NotShown::DoesNotFit(Box::new(e)))?;
        self.put_template(loaded, Some(name));
        self.left.remove(name);
        self.last_template = Some(name.to_string());
        self.save_prefs();
        Ok(())
    }

    /// Puts on screen the template there is, as `package` has it now that the
    /// user changed it. The panel stays on its page, with the folders that were
    /// open, locked if it was and its button to unlock it can still be got to
    /// ([`can_unlock`]), and the buttons with two states as they were;
    /// what was held goes up and the loops stop. If the view it was on, or one
    /// it would go back to, is gone, it starts over. One that does not load or
    /// does not fit gives `Err` and changes nothing.
    pub fn put_edited(&mut self, package: &TemplatePackage) -> Result<(), NotShown> {
        self.put_again(self.template_name.clone(), package)
    }

    /// `package`, the template `to`, is a copy of `from` that takes its place:
    /// on screen, if `from` is there ([`Panel::put_edited`]); as the one the
    /// user chose, if it was `from`, or none and the one on screen is not there
    /// for an application, or always with `is_choice`; and in what is remembered of `from` for when it
    /// comes back. One that cannot be on screen changes nothing there, and the
    /// rest does.
    pub fn take_copy(
        &mut self,
        from: Option<&str>,
        to: &str,
        package: &TemplatePackage,
        is_choice: bool,
    ) -> Result<(), NotShown> {
        let (unsaved, put) = self.become_copy(from, to, package, is_choice);
        log_unsaved(unsaved);
        put
    }

    /// [`Panel::take_copy`], and why the preferences do not say `to`, if they had
    /// to and could not be saved. The panel has it as the user's choice all the
    /// same, so the next time they are saved they do.
    pub fn become_copy(
        &mut self,
        from: Option<&str>,
        to: &str,
        package: &TemplatePackage,
        is_choice: bool,
    ) -> (Option<StoreError>, Result<(), NotShown>) {
        let is_shown = self.template_name() == from;
        let first = self.last_template.is_none() && is_shown && !self.for_app;
        let mut unsaved = None;
        if is_choice || first || (from.is_some() && self.last_template() == from) {
            self.last_template = Some(to.to_string());
            unsaved = self.config.save(&self.prefs()).err();
        }
        if let Some(left) = from.and_then(|from| self.left.remove(from)) {
            self.left.insert(to.to_string(), left);
        }
        let put = match is_shown {
            true => self.put_again(Some(to.to_string()), package),
            false => Ok(()),
        };
        (unsaved, put)
    }

    /// Puts `package` on screen, named `name`, in the place of the template
    /// there, of which it is another version.
    fn put_again(
        &mut self,
        name: Option<String>,
        package: &TemplatePackage,
    ) -> Result<(), NotShown> {
        let source =
            FsTemplateSource::new(self.provider.catalog()).map_err(NotShown::DidNotLoad)?;
        let loaded = source.load_noting(package).map_err(NotShown::DidNotLoad)?;
        loaded
            .template
            .check_fit_in(self.room, KeySize::Small.px())
            .map_err(|e| NotShown::DoesNotFit(Box::new(e)))?;
        let (for_app, held_back, starts_over) = (self.for_app, self.held_back, self.starts_over);
        let mut back = self.state.at_rest();
        let locked = self.state.is_locked();
        self.put_template(loaded, name.as_deref());
        // It is the same one: why it is there does not change.
        (self.for_app, self.held_back, self.starts_over) = (for_app, held_back, starts_over);
        if locked {
            back.toggle_lock();
            self.state.toggle_lock();
        }
        let fresh = std::mem::replace(&mut self.state, back);
        if self.leads_to_a_gone_view() {
            self.state = fresh;
        }
        self.unlock_if_stuck();
        Ok(())
    }

    /// Unlocks the panel if, from where it is and with what it shows now, nobody
    /// could get to a button that does it ([`can_unlock`]). For when what it shows
    /// changes under the lock.
    fn unlock_if_stuck(&mut self) {
        if self.is_locked() && !can_unlock(&self.state, &self.template, &self.provider) {
            self.state.toggle_lock();
        }
    }

    /// The template the user last chose, as saved in the prefs. It can
    /// differ from the one on screen (see [`Panel::show_for_display`]).
    pub fn last_template(&self) -> Option<&str> {
        self.last_template.as_deref()
    }

    /// Whether the template on screen is there for the application in use.
    pub fn is_for_app(&self) -> bool {
        self.for_app
    }

    /// Says whether the template on screen is there for the application in
    /// use; every other one that comes up is not.
    pub fn set_for_app(&mut self, for_app: bool) {
        self.for_app = for_app;
    }

    /// Whether the displays asked for another template while the panel was
    /// locked, so they have to be followed again once it is not.
    pub fn is_held_back(&self) -> bool {
        self.held_back
    }

    pub fn set_held_back(&mut self, held_back: bool) {
        self.held_back = held_back;
    }

    /// Whether the panel is locked: its template does not change then.
    pub fn is_locked(&self) -> bool {
        self.state.is_locked()
    }

    /// Takes `size` and the template `name` for the displays connected now,
    /// without saving anything. With the template on screen, it only checks
    /// that it fits `size` and keeps the page and the lock. With another
    /// one, it loads `package` and puts it on screen as a switch would: page
    /// 0, unlocked, new image ids; but the template the user chose stays the
    /// saved one, so it comes back when its display does. A template that
    /// does not load or does not fit `size` gives `Err` and changes nothing.
    pub fn show_for_display(
        &mut self,
        size: PanelSize,
        name: Option<&str>,
        package: &TemplatePackage,
    ) -> Result<(), NotShown> {
        if name == self.template_name() {
            return self.set_size(size);
        }
        self.show_with_room(Room::beside(size), name, package)
    }

    /// [`Panel::show_for_display`] for a device, with the room `fit` gives.
    /// Turned round, it keeps the page and the lock, and how the other
    /// templates were left: it is the same screen.
    pub fn show_in(
        &mut self,
        fit: Fit,
        name: Option<&str>,
        package: &TemplatePackage,
    ) -> Result<(), NotShown> {
        if name == self.template_name() {
            self.check_room(fit.room)?;
            self.room = fit.room;
            return Ok(());
        }
        self.show_with_room(fit.room, name, package)
    }

    /// Whether the template on screen fits `room` with `Small` keys.
    fn check_room(&self, room: Room) -> Result<(), NotShown> {
        self.full_template
            .check_fit_in(room, KeySize::Small.px())
            .map_err(|e| NotShown::DoesNotFit(Box::new(e)))
    }

    /// Puts `package`, another template, named `name`, on screen in `room`.
    fn show_with_room(
        &mut self,
        room: Room,
        name: Option<&str>,
        package: &TemplatePackage,
    ) -> Result<(), NotShown> {
        let source =
            FsTemplateSource::new(self.provider.catalog()).map_err(NotShown::DidNotLoad)?;
        let loaded = source.load_noting(package).map_err(NotShown::DidNotLoad)?;
        loaded
            .template
            .check_fit_in(room, KeySize::Small.px())
            .map_err(|e| NotShown::DoesNotFit(Box::new(e)))?;
        for key in [self.template_name.clone(), name.map(str::to_string)] {
            key.and_then(|key| self.left.remove(&key));
        }
        self.put_template(loaded, name);
        self.take_room(room);
        Ok(())
    }

    /// Notes the display the panel is on, with `monitors` connected now. If
    /// the one it was on is gone, nothing is as it was left, whatever the
    /// size: a window has the same one on every display.
    pub fn follow_monitor(&mut self, monitors: &[MonitorInfo]) {
        let is_on = |on: &String| monitors.iter().any(|m| m.id.as_ref() == Some(on));
        if self.monitor.as_ref().is_some_and(|on| !is_on(on)) {
            self.left.clear();
        }
        self.monitor = monitor_of(&self.display, monitors).and_then(|m| m.id.clone());
    }

    /// Takes `room`. With another one nothing is as it was left.
    fn take_room(&mut self, room: Room) {
        if room != self.room {
            self.left.clear();
        }
        self.room = room;
    }

    /// [`Panel::show_for_display`] in the room there is, for the application
    /// in use or for leaving it: the template that goes is remembered as it
    /// is, and the one that comes is as it was left, on the page and with the
    /// folders that were open. Nothing that ran starts again. One with a view
    /// that is no longer there starts over.
    pub fn show_for_app(
        &mut self,
        name: Option<&str>,
        package: &TemplatePackage,
    ) -> Result<(), NotShown> {
        if name == self.template_name() {
            return Ok(());
        }
        let leaving = self.template_name.clone().filter(|_| !self.starts_over);
        let leaving = leaving.map(|key| (key, self.state.at_rest()));
        let back = name.and_then(|name| self.left.get(name).cloned());
        self.show_with_room(self.room, name, package)?;
        if let Some((key, state)) = leaving {
            self.left.insert(key, state);
        }
        if let Some(back) = back {
            let back = back.on_side(self.state.sidebar_side());
            let fresh = std::mem::replace(&mut self.state, back);
            if self.leads_to_a_gone_view() {
                self.state = fresh;
            }
        }
        Ok(())
    }

    /// Forgets how the template `name` was left: it starts over. If it is the
    /// one on screen it stays as it is, and starts over once it is back.
    pub fn forget_left(&mut self, name: &str) {
        self.left.remove(name);
        if self.template_name() == Some(name) {
            self.starts_over = true;
        }
    }

    /// The template `key` is no more: it is not what the user chose, nor is it
    /// remembered how it was left.
    pub fn forget_template(&mut self, key: &str) {
        self.forget_left(key);
        if self.last_template() == Some(key) {
            self.last_template = None;
            self.save_prefs();
        }
    }

    /// Whether the UI has asked for the view of the template on screen. If
    /// not, whoever presses sees the one before.
    pub fn is_seen(&self) -> bool {
        self.seen
    }

    /// The UI has the view of the template on screen.
    pub fn mark_seen(&mut self) {
        self.seen = true;
    }

    /// The UI asks for the view while it shows the template of generation
    /// `shown`, or to show whatever there is. In the first case it leaves
    /// the view of another template aside, so that one is not seen yet.
    pub fn view_asked(&mut self, shown: Option<u64>) {
        if shown.is_none_or(|shown| shown == self.generation) {
            self.mark_seen();
        }
    }

    /// Puts `loaded`, a template named `name`, on screen: page 0, unlocked, on the
    /// same side, with new image ids, nothing read and every button that
    /// shows a source due at once. What the template before kept running
    /// is stopped first: its buttons are gone.
    fn put_template(&mut self, loaded: Loaded, name: Option<&str>) {
        let Loaded {
            template,
            widget_notes,
            ..
        } = loaded;
        self.release_all();
        self.for_app = false;
        self.held_back = false;
        self.starts_over = false;
        self.seen = false;
        self.schedule.clear();
        self.generation += 1;
        self.images = encode_images(&template, self.generation, self.moving_pictures);
        (self.template, self.spoken) = shown_with(
            &template,
            &self.languages,
            self.keys.as_ref(),
            &self.own_language,
            self.launchers.as_ref(),
        );
        self.full_template = template;
        self.widget_notes = widget_notes;
        self.state = RuntimeState::new(self.state.sidebar_side(), self.template.home().clone());
        self.template_name = name.map(str::to_string);
    }

    /// Stops everything the buttons keep running: every held key goes up
    /// and every loop stops. A key that does not go up only goes to the log:
    /// what was running is forgotten all the same.
    pub fn release_all(&mut self) {
        if let Err(e) = release_all(
            &mut self.state,
            &self.input,
            &self.clock,
            self.background.as_ref(),
        ) {
            eprintln!("plinth: could not release every key: {e}");
        }
    }

    /// Where the panel goes, as last chosen.
    pub fn display(&self) -> &DisplayPrefs {
        &self.display
    }

    /// The languages `template` is shown in here: the one of its texts and the
    /// one of its keys, those it takes for the user.
    pub fn languages_of(&self, template: &Template) -> EditLanguages {
        EditLanguages {
            texts: template.language_for(&self.languages),
            keys: template.keys_language_for(self.keys.as_ref()),
        }
    }

    /// The size the panel has, which every template is checked against.
    pub fn size(&self) -> PanelSize {
        self.room.panel
    }

    /// The room the panel has: its size, and how its sidebar goes. Only on a
    /// device is it in a row.
    pub fn room(&self) -> Room {
        self.room
    }

    /// Takes `bar` as where the sidebar goes on a device held upright and saves
    /// it with the other preferences.
    pub fn set_upright_bar(&mut self, bar: UprightBar) {
        self.upright_bar = bar;
        self.save_prefs();
    }

    /// The side of a page key, as last chosen. The panel may be using a
    /// smaller one: see [`Panel::key_in_use`].
    pub fn key_size(&self) -> KeySize {
        self.key_size
    }

    /// Whether the template on screen, every page and folder of it, fits the
    /// panel's room with keys of `key`. It asks the template as it was
    /// loaded, so the answer does not change with the launchers installed.
    pub fn fits_key(&self, key: KeySize) -> bool {
        self.full_template.check_fit_in(self.room, key.px()).is_ok()
    }

    /// The side of a page key the panel uses now, one for the whole template.
    /// With `Fixed keys`, the largest that fits up to the one the user chose;
    /// with `Fill screen`, which sizes the keys itself, always `Small`. It is
    /// never saved, so the chosen one comes back where it fits.
    pub fn key_in_use(&self) -> KeySize {
        match self.layout {
            Layout::Fill => KeySize::Small,
            Layout::FixedKeys => [KeySize::Large, KeySize::Medium]
                .into_iter()
                .find(|&key| key.px() <= self.key_size.px() && self.fits_key(key))
                .unwrap_or(KeySize::Small),
        }
    }

    /// Whether the theme of the template on screen asks for keys as large as
    /// `Large` ones: the three key sizes then give the same keys.
    pub fn template_sets_keys(&self) -> bool {
        self.full_template.key_px(KeySize::Small.px()) >= u32::from(KeySize::Large.px())
    }

    /// How the page lays out its buttons, as last chosen.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// How the panel moves, as last chosen.
    pub fn motion(&self) -> Motion {
        self.motion
    }

    /// Takes `size` as the panel's size if the template on screen fits it
    /// with `Small` keys. If it does not, it gives `check_fit_keys`'s reason
    /// and the size stays as it was.
    pub fn set_size(&mut self, size: PanelSize) -> Result<(), NotShown> {
        let room = Room::beside(size);
        self.check_room(room)?;
        self.take_room(room);
        Ok(())
    }

    /// Takes `key` as the side of a page key the user chose and saves it with
    /// the other preferences. It is never refused: where the template on
    /// screen does not fit it, the panel uses a smaller one
    /// ([`Panel::key_in_use`]).
    pub fn set_key_size(&mut self, key: KeySize) {
        self.key_size = key;
        self.save_prefs();
    }

    /// Takes `layout` as how the page lays out its buttons and saves it with
    /// the other preferences. It is never refused: the template on screen
    /// fits `Small` keys, which is enough for both layouts.
    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.save_prefs();
    }

    /// Takes `motion` as how the panel moves and saves it with the other
    /// preferences. It is never refused: it changes how the panel moves, not
    /// what it holds.
    pub fn set_motion(&mut self, motion: Motion) {
        self.motion = motion;
        self.save_prefs();
    }

    /// How much the pictures move, as last chosen.
    pub fn moving_pictures(&self) -> MovingPictures {
        self.moving_pictures
    }

    /// Takes `to` as how much the pictures move and saves it with the other
    /// preferences. With another choice the slowed ones go; those that
    /// Balanced needs are made apart ([`slow_pictures`]).
    pub fn set_moving_pictures(&mut self, to: MovingPictures) {
        self.moving_pictures = to;
        if to != MovingPictures::Balanced {
            self.images.retain(|id, _| !id.ends_with(SLOWED));
        }
        self.save_prefs();
    }

    /// The pictures to slow for what is chosen now, or `None` if none is
    /// needed or they are there.
    pub fn pictures_to_slow(&self) -> Option<PicturesToSlow> {
        let has_them = self.images.keys().any(|id| id.ends_with(SLOWED));
        (self.moving_pictures == MovingPictures::Balanced && !has_them)
            .then(|| PicturesToSlow::of(&self.full_template, self.generation))
    }

    /// Takes `slowed` among the images, and says whether there is any more
    /// now. Those of a template that is gone, or that are not wanted any
    /// more, are left out.
    pub fn put_slowed(&mut self, slowed: SlowedPictures) -> bool {
        if slowed.generation != self.generation || self.moving_pictures != MovingPictures::Balanced
        {
            return false;
        }
        let before = self.images.len();
        self.images.extend(slowed.images);
        self.images.len() > before
    }

    /// Whether the mouse is kept off the panel, as last chosen.
    pub fn keep_mouse_off(&self) -> bool {
        self.keep_mouse_off
    }

    /// Takes `on` as whether the mouse is kept off the panel and saves it
    /// with the other preferences. It is never refused: what keeps the
    /// mouse off follows the switch on its own.
    pub fn set_keep_mouse_off(&mut self, on: bool) {
        self.keep_mouse_off = on;
        self.set_guards();
        self.save_prefs();
    }

    /// Whether the windows of other applications are kept off the panel, as
    /// last chosen.
    pub fn keep_windows_off(&self) -> bool {
        self.keep_windows_off
    }

    /// Takes `on` as whether the windows of other applications are kept off
    /// the panel and saves it with the other preferences. It is never
    /// refused, as [`Panel::set_keep_mouse_off`].
    pub fn set_keep_windows_off(&mut self, on: bool) {
        self.keep_windows_off = on;
        self.set_guards();
        self.save_prefs();
    }

    /// Puts the switches of the guards where the choices say. With the panel
    /// off this computer both are off, and the choices stay: its window keeps
    /// its place while it is hidden, and the guards only look at that.
    fn set_guards(&self) {
        let keeps = |choice: bool| choice && self.on_screen;
        self.mouse_guard
            .store(keeps(self.keep_mouse_off), Ordering::Relaxed);
        self.window_guard
            .store(keeps(self.keep_windows_off), Ordering::Relaxed);
    }

    /// Whether the panel is shown on this computer, as last chosen.
    pub fn is_on_screen(&self) -> bool {
        self.on_screen
    }

    /// Takes `on` as whether the panel is shown on this computer and saves it
    /// with the other preferences. Taken off, it lets go of everything its
    /// buttons keep running and is unlocked, since the button that would do it
    /// is not in sight; and no press starts anything until it is back
    /// ([`Panel::answer_press`]). It is never refused. If it could not be saved
    /// it says why: it holds until Plinth closes.
    pub fn set_on_screen(&mut self, on: bool) -> Option<StoreError> {
        self.on_screen = on;
        self.set_guards();
        if !on {
            self.release_all();
            if self.state.is_locked() {
                self.state.toggle_lock();
            }
        }
        self.config.save(&self.prefs()).err()
    }

    /// The side the sidebar is on now.
    pub fn sidebar_side(&self) -> SidebarSide {
        self.state.sidebar_side()
    }

    /// Takes `side` as the side of the sidebar and saves it with the other
    /// preferences. It is never refused, and the side it already has changes
    /// nothing.
    pub fn set_sidebar_side(&mut self, side: SidebarSide) {
        if self.state.sidebar_side() != side {
            self.state.switch_sidebar();
        }
        self.save_prefs();
    }

    /// The switch what keeps the mouse off the panel reads, shared with the
    /// panel, which changes it.
    pub fn mouse_guard_switch(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.mouse_guard)
    }

    /// The switch what keeps the windows off the panel reads, shared with the
    /// panel, which changes it.
    pub fn window_guard_switch(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.window_guard)
    }

    /// Takes the user's choice of display and saves it with the other
    /// preferences.
    pub fn set_display(&mut self, display: DisplayPrefs) {
        self.display = display;
        self.save_prefs();
    }

    /// Sets what puts the pointer back after a touch.
    pub fn set_cursor_keeper(&mut self, keeper: Arc<dyn CursorKeeper>) {
        self.cursor = keeper;
    }

    /// Takes `launchers` as what the buttons open, and shows the template
    /// with only the launchers it shows, without the pages and folders left
    /// with nothing (`Template::shown`), as [`Panel::refresh_shown`] does.
    /// Returns whether what is on screen changed.
    pub fn set_launchers(&mut self, launchers: Arc<dyn Launchers>) -> bool {
        self.launchers = launchers;
        self.refresh_shown()
    }

    /// Takes `texts`, the languages for the texts with the one the user
    /// prefers first, and shows the template, and every template after it, in
    /// the one it takes for them (`Template::language_for`), as
    /// [`Panel::refresh_shown`] does. Returns whether what is on screen
    /// changed.
    pub fn set_languages(&mut self, texts: Vec<LanguageTag>, keys: Option<LanguageTag>) -> bool {
        self.languages = texts;
        self.keys = keys;
        self.refresh_shown()
    }

    /// Takes `language` as the one Plinth speaks, which is the one of the
    /// numbers a template reads when nothing says the template's. Returns
    /// whether what is on screen changed.
    pub fn set_own_language(&mut self, language: LanguageTag) -> bool {
        self.own_language = language;
        self.refresh_shown()
    }

    /// Takes `chosen` as the language of Plinth and its templates, `None` for
    /// the system's, and shows the template in `texts`, the languages it
    /// comes to ([`Panel::set_languages`]). It is saved first: if it cannot
    /// be, nothing changes and it says why. Returns whether what is on screen
    /// changed.
    pub fn choose_language(
        &mut self,
        chosen: Option<LanguageTag>,
        texts: Vec<LanguageTag>,
    ) -> Result<bool, StoreError> {
        let mut prefs = self.prefs();
        prefs.language.clone_from(&chosen);
        self.config.save(&prefs)?;
        self.language = chosen;
        Ok(self.set_languages(texts, self.keys.clone()))
    }

    /// Shows the template again with the panel's languages and launchers.
    /// The lock, unless nobody could take it off any more, the sidebar side,
    /// what the buttons keep running and the readings of the buttons that stay,
    /// stay; the panel stays on its view, or goes home if that view is gone, or
    /// one it would go back to. Returns whether what is on screen changed.
    fn refresh_shown(&mut self) -> bool {
        let (shown, spoken) = shown_with(
            &self.full_template,
            &self.languages,
            self.keys.as_ref(),
            &self.own_language,
            self.launchers.as_ref(),
        );
        // Another language is a change though every text reads the same: it
        // is what a screen reader reads them in.
        if shown == self.template && spoken == self.spoken {
            return false;
        }
        self.template = shown;
        self.spoken = spoken;
        // A button that is gone cannot stop what it runs: everything stops.
        let gone = self
            .state
            .active()
            .keys()
            .any(|id| self.template.find_component(id).is_none());
        if gone {
            self.release_all();
        }
        if self.leads_to_a_gone_view() {
            let mut state =
                RuntimeState::new(self.state.sidebar_side(), self.template.home().clone());
            if self.state.is_locked() {
                state.toggle_lock();
            }
            for (id, activity) in self.state.active() {
                state.set_active(id.clone(), activity.clone());
            }
            for (id, reading) in self.state.readings() {
                if self.template.find_component(id).is_some() {
                    state.set_reading(id.clone(), reading.clone());
                }
            }
            for (id, (ask, answer)) in self.state.widgets() {
                if self.template.find_component(id).is_some() {
                    state.set_widget(id.clone(), ask.clone(), answer.clone());
                }
            }
            self.state = state;
        }
        self.unlock_if_stuck();
        true
    }

    /// Whether a view the panel is on, or would go back to, is not in the
    /// template on screen: the one on screen, the page of each folder open
    /// under it and the page of the root under them.
    fn leads_to_a_gone_view(&self) -> bool {
        let mut nav = self.state.nav().clone();
        loop {
            if self.template.visible(&nav.current()).is_none() {
                return true;
            }
            // `Back` closes the top folder; at the root it is an edge.
            if nav.apply(&NavIntent::Back, &self.template).is_err() {
                return false;
            }
        }
    }

    /// Keeps what did not load when Plinth started, in the order to tell it.
    pub fn set_startup_errors(&mut self, errors: Vec<StartupError>) {
        self.startup_errors = errors;
    }

    /// Keeps `error` after what is kept already ([`Panel::set_startup_errors`]).
    pub fn add_startup_error(&mut self, error: StartupError) {
        self.startup_errors.push(error);
    }

    /// What did not load when Plinth started, once: a second call gives
    /// nothing.
    pub fn take_startup_errors(&mut self) -> Vec<StartupError> {
        std::mem::take(&mut self.startup_errors)
    }

    /// What the buttons open, to open one once the panel is let go.
    pub fn launchers(&self) -> Arc<dyn Launchers> {
        Arc::clone(&self.launchers)
    }

    /// Sets what runs the buttons' loops.
    pub fn set_background(&mut self, background: Arc<dyn Background>) {
        self.background = background;
    }

    /// What runs the buttons' loops, to stop them all at the end without
    /// the panel (see `release_on_exit`).
    pub fn background(&self) -> Arc<dyn Background> {
        Arc::clone(&self.background)
    }

    /// Forgets the loop of `id`, which stopped by itself after a send that
    /// failed, as `loop_failed` does. Returns whether it was running, which
    /// changes the view.
    pub fn loop_failed(&mut self, id: &ComponentId) -> bool {
        loop_failed(&mut self.state, id)
    }

    /// The pointer that went down on `component_id` lifted, left it or was
    /// cancelled: its repeat stops, as `release_repeat` says, and the view
    /// after. Anything else the button runs stays.
    pub fn answer_release(&mut self, component_id: &str) -> RenderView {
        release_repeat(
            &ComponentId::new(component_id),
            &mut self.state,
            self.background.as_ref(),
        );
        self.render()
    }

    /// Stops every repeat, as `stop_repeats` does, for a lift the UI may
    /// have lost. Returns whether one ran, which changes the view.
    pub fn stop_repeats(&mut self) -> bool {
        stop_repeats(&mut self.state, self.background.as_ref())
    }

    /// Sets what reads what the buttons show.
    pub fn set_readings(&mut self, readings: Arc<dyn SystemReadings>) {
        self.readings = readings;
        self.last_read = LastRead::default();
    }

    /// The widgets there are and what the user has of them, to look at them once the
    /// panel is let go.
    pub fn chosen_widgets(&self) -> ChosenWidgets {
        ChosenWidgets {
            all: Arc::clone(&self.widgets),
            off: self.off.clone(),
            mine: self.mine.clone(),
        }
    }

    /// Sets the widgets there are.
    pub fn set_widgets(&mut self, widgets: Arc<dyn Widgets>) {
        self.widgets = widgets;
    }

    /// Takes what the user chose of the plugins: from now on the brains of those that are off,
    /// or stopped, are asked nothing and their buttons show a dash, and the others are asked
    /// again at once, with what was read last. Returns whether what a button shows may change.
    pub fn set_plugin_prefs(&mut self, prefs: &PluginPrefs) -> bool {
        let (mut off, mut mine) = (BTreeSet::new(), BTreeMap::new());
        for (name, one) in &prefs.plugins {
            if one.off || one.stopped.is_some() {
                off.insert(name.clone());
            }
            if !one.settings.is_empty() {
                mine.insert(name.clone(), one.settings.clone());
            }
        }
        let is_another = |name: &WidgetName| {
            self.off.contains(name) != off.contains(name) || self.mine.get(name) != mine.get(name)
        };
        let buttons = self.template.components();
        let with_widget = buttons.filter_map(|one| Some((&one.id, &one.widget.as_ref()?.name)));
        let changed: Vec<(ComponentId, bool)> = with_widget
            .filter(|(_, name)| is_another(name))
            .map(|(id, name)| (id.clone(), off.contains(name)))
            .collect();
        (self.off, self.mine) = (off, mine);
        for (id, is_off) in &changed {
            if *is_off {
                self.state.forget_widget(id);
            }
        }
        let ids: Vec<ComponentId> = changed.into_iter().map(|(id, _)| id).collect();
        self.schedule.again(&ids);
        !ids.is_empty()
    }

    /// The widgets that stopped as this panel asked them, each with why, once.
    pub fn take_stopped(&mut self) -> Vec<(WidgetName, Stopped)> {
        std::mem::take(&mut self.stopped)
    }

    /// The drawing of each look of the widgets the template on screen uses, as
    /// SVG, by its key: `performance-meter/radar`. What `widget_looks` answers.
    pub fn widget_looks(&self) -> BTreeMap<String, String> {
        let buttons = self.full_template.containers();
        let used = buttons.flat_map(|container| container.components());
        let names: BTreeSet<_> = used
            .filter_map(|button| Some(&button.widget.as_ref()?.name))
            .collect();
        let mut looks = BTreeMap::new();
        for card in names.into_iter().filter_map(|name| self.widgets.card(name)) {
            for look in &card.looks {
                if let Some(drawing) = self.widgets.look(&card.name, &look.id) {
                    looks.insert(look_key(&card.name, &look.id), drawing.to_string());
                }
            }
        }
        looks
    }

    /// [`Panel::read_due_while`] with all the time there is.
    pub fn read_due(&mut self, now: Instant) -> bool {
        self.read_due_while(now, &mut || true)
    }

    /// Reads the sources of the buttons of the view on screen, its page and
    /// the sidebar, that are due at `now` ([`Schedule::due`]), as
    /// `read_sources` does, and asks their widgets, as `ask_widgets` does, while
    /// `go_on` says so: those there is no time for are due again in the next look.
    /// They are told what was read for them in the last [`ASK_EVERY`]
    /// ([`ForWidgets`]), and one that is off is asked nothing.
    /// A button of `self.toggle` is never due: it has
    /// no refresh ([`plinth_domain::Show::every`]), it changes on a tap.
    /// Returns whether what a button shows changed, which changes the view.
    /// It never sends anything.
    pub fn read_due_while(&mut self, now: Instant, go_on: &mut dyn FnMut() -> bool) -> bool {
        let visible: Vec<(ComponentId, Duration)> = self
            .template
            .visible(&self.state.nav().current())
            .map(|visible| {
                visible
                    .containers()
                    .iter()
                    .flat_map(|container| container.components().iter())
                    .filter_map(|c| {
                        let every = match &c.show {
                            Some(show) => show.every()?,
                            None => {
                                let used = c.widget.as_ref()?;
                                (!self.off.contains(&used.name)).then_some(ASK_EVERY)?
                            }
                        };
                        Some((c.id.clone(), every))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let due = self.schedule.due(now, &visible);
        if due.is_empty() {
            return false;
        }
        let changed = read_sources(
            &due,
            &self.template,
            &mut self.state,
            self.readings.as_ref(),
        );
        let widgets = NotingStops::new(self.widgets.as_ref());
        let system = ForWidgets::new(self.readings.as_ref(), &mut self.last_read, now);
        let readings = read_for_widgets(&due, &self.template, &widgets, &system);
        let asked = ask_widgets(
            &due,
            &self.template,
            &mut self.state,
            &readings,
            &widgets,
            &self.mine,
            go_on,
        );
        self.stopped.extend(widgets.stopped());
        self.schedule.again(&asked.left);
        changed || asked.changed
    }

    /// Sets what reads whether the key of a `hold` is still down.
    pub fn set_key_state(&mut self, reader: Arc<dyn KeyStateReader>) {
        self.key_state = reader;
    }

    /// Sets what wakes the thread that watches the held keys.
    pub fn set_held_waker(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.held_waker = waker;
    }

    /// Reads whether the keys the buttons hold are still down, and forgets
    /// the ones the user let go on the keyboard, as `check_held` does: their
    /// key is never sent, only the modifiers Plinth put down around it go
    /// up. Returns whether it forgot one, which changes the view. A modifier
    /// that does not go up only goes to the log: the hold is forgotten all
    /// the same.
    pub fn check_held(&mut self) -> bool {
        match check_held(
            &mut self.state,
            &self.template,
            self.key_state.as_ref(),
            &self.input,
        ) {
            Ok(changed) => changed,
            Err(e) => {
                eprintln!("plinth: could not release the modifiers of a key let go: {e}");
                true
            }
        }
    }

    /// Whether a button holds a key whose release on the keyboard it
    /// watches: what keeps the watching thread awake.
    pub fn watches_held_keys(&self) -> bool {
        watches_held_keys(&self.state, &self.template)
    }

    /// A press on `component_id` by `gesture`, made on the view `seen` (its
    /// key in transport form); a key that does not parse is
    /// `PanelError::Action`. A press made with a finger (`touch`) first puts
    /// the pointer back where it was, before any key goes out, even if the
    /// press is then refused: the finger moved the pointer all the same. A
    /// press that switched the side or the mouse guard saves it. With the sidebar
    /// in a row, what it switches is whether it is over the page or under it.
    pub fn press(
        &mut self,
        component_id: &str,
        seen: &str,
        touch: bool,
        gesture: Gesture,
    ) -> Result<Outcome, PanelError> {
        if touch {
            self.cursor.restore();
        }
        let bar_before = self.bar_choices();
        let seen: ViewKey = seen.parse().map_err(PanelError::BadView)?;
        let pressed = press(
            &ComponentId::new(component_id),
            gesture,
            &seen,
            &self.template,
            &mut self.state,
            &self.input,
            &self.provider,
            &self.clock,
            self.background.as_ref(),
        );
        // Also if it failed later: a macro may have switched it already.
        if self.room.bar == BarShape::Row && self.state.sidebar_side() != bar_before.0 {
            self.state.switch_sidebar();
            self.upright_bar = match self.upright_bar {
                UprightBar::Top => UprightBar::Bottom,
                UprightBar::Bottom => UprightBar::Top,
            };
        }
        let outcome = pressed.map_err(map_app_error)?;
        if outcome.toggle_mouse_guard {
            // Saves the side with it, if it changed too.
            self.set_keep_mouse_off(!self.keep_mouse_off());
        } else if self.bar_choices() != bar_before {
            self.save_prefs();
        }
        if self.watches_held_keys() {
            (self.held_waker)();
        }
        Ok(outcome)
    }

    /// Where the user put the sidebar, beside the page and on a device held
    /// upright.
    fn bar_choices(&self) -> (SidebarSide, UprightBar) {
        (self.state.sidebar_side(), self.upright_bar)
    }

    /// Everything the user chose, as it is saved.
    fn prefs(&self) -> Prefs {
        Prefs {
            sidebar_side: self.state.sidebar_side(),
            last_template: self.last_template.clone(),
            display: self.display.clone(),
            key_size: self.key_size,
            layout: self.layout,
            motion: self.motion,
            moving_pictures: self.moving_pictures,
            keep_mouse_off: self.keep_mouse_off,
            keep_windows_off: self.keep_windows_off,
            panel_on_screen: self.on_screen,
            upright_bar: self.upright_bar,
            language: self.language.clone(),
        }
    }

    /// Saves everything the user chose ([`Panel::prefs`]). A failure only means they are not remembered on the next launch, so it
    /// is logged and the panel keeps working.
    fn save_prefs(&self) {
        log_unsaved(self.config.save(&self.prefs()).err());
    }

    /// Moves as `intent` says, through the lock first, and reports the
    /// transition.
    pub fn navigate(&mut self, intent: &NavIntentDto) -> Result<NavTransition, PanelError> {
        let intent = intent.to_intent()?;
        navigate(&mut self.state, &self.template, &intent).map_err(map_app_error)
    }

    /// Whether a press on `component_id` drops the others while it runs: its button's
    /// `blocks_other_presses`, `false` for an id the template does not have.
    pub fn blocks_other_presses(&self, component_id: &str) -> bool {
        self.template
            .find_component(&ComponentId::new(component_id))
            .is_some_and(|button| button.blocks_other_presses())
    }

    /// The `press` command's answer: the view after the press, how it came
    /// from the one before, whether the app must quit, and whether the press
    /// changed the sidebar's side or the mouse guard. A press the lock, the
    /// view or a gesture the button lacks refused answers with the unchanged
    /// view and `"none"`; any other error is no answer. So does one that comes as
    /// the panel is taken off this computer: nobody could let go of what it holds.
    pub fn answer_press(
        &mut self,
        component_id: &str,
        seen: &str,
        touch: bool,
        gesture: Gesture,
    ) -> Result<Answer, PanelError> {
        if !self.on_screen {
            return Ok(Answer::unchanged(self.render()));
        }
        let settings = |panel: &Self| (panel.bar_choices(), panel.keep_mouse_off());
        let before = settings(self);
        let was_locked = self.is_locked();
        match self.press(component_id, seen, touch, gesture) {
            Ok(outcome) => Ok(Answer {
                view: self.render_with(outcome.transition),
                quit: outcome.quit,
                launch: outcome.launch,
                settings_changed: settings(self) != before,
                lock_changed: self.is_locked() != was_locked,
            }),
            Err(PanelError::Blocked(_)) => Ok(Answer::unchanged(self.render())),
            Err(e) => Err(e),
        }
    }

    /// The `navigate` command's answer: the view after the swipe and its
    /// transition, the unchanged one and `"none"` if the lock or a page edge
    /// refused it.
    pub fn answer_navigate(&mut self, intent: &NavIntentDto) -> Result<RenderView, PanelError> {
        match self.navigate(intent) {
            Ok(transition) => Ok(self.render_with(transition)),
            Err(PanelError::Blocked(_)) => Ok(self.render()),
            Err(e) => Err(e),
        }
    }

    /// Image id → `data:` URI of every image of the template on screen. The
    /// UI asks for it once per template, and again when they are slowed;
    /// `render` only carries the ids.
    pub fn template_images(&self) -> BTreeMap<String, String> {
        self.images.clone()
    }

    /// The view with no change: what `render_state` answers.
    pub fn render(&self) -> RenderView {
        self.render_with(NavTransition::None)
    }

    /// The view on screen, reached by `transition`.
    fn render_with(&self, transition: NavTransition) -> RenderView {
        let state = query_render_state_with(
            &self.template,
            &self.state,
            self.generation,
            self.keep_mouse_off,
            self.widgets.as_ref(),
        );
        let dto = |view: ComponentView| self.component_dto(view);
        let page_dto = |page: PageView| PageViewDto {
            components: page.components.into_iter().map(dto).collect(),
            rows: page.rows,
            cols: page.cols,
            background_id: page.background_id,
        };
        let view = state.view;
        RenderView {
            generation: self.generation,
            language: self.spoken.as_ref().map(LanguageTag::to_string),
            view: ViewDto {
                key: view.key.to_wire(),
                location: LocationDto {
                    deck: view.key.deck().as_str().to_string(),
                    page_index: view.page_index,
                    page_count: view.page_count,
                    trail: view
                        .trail
                        .into_iter()
                        .map(|crumb| CrumbDto {
                            id: crumb.id.as_str().to_string(),
                            name: crumb.name,
                        })
                        .collect(),
                    page_name: view.page_name,
                },
                page: page_dto(view.page),
            },
            transition: transition_name(transition),
            locked: state.locked,
            can_swipe: state.can_swipe,
            sidebar: state.sidebar.into_iter().map(dto).collect(),
            sidebar_indicator: self.full_template.has_indicator(),
            sidebar_side: match (self.room.bar, state.sidebar_side, self.upright_bar) {
                (BarShape::Column, SidebarSide::Left, _) => "left",
                (BarShape::Column, SidebarSide::Right, _) => "right",
                (BarShape::Row, _, UprightBar::Top) => "top",
                (BarShape::Row, _, UprightBar::Bottom) => "bottom",
            },
            theme_name: self.template.theme_name().as_str().to_string(),
            theme: self.with_large_bar_buttons(
                state
                    .theme
                    .into_iter()
                    .map(|var| (var.name, var.value))
                    .collect(),
            ),
            page_transition_ms: state.page_transition_ms,
            effects: state.effects.into(),
            gestures: state.gestures.into(),
            grid: self.grid(),
            motion: motion_name(self.motion),
            moving_pictures: moving_pictures_name(self.moving_pictures),
            mouse_guard: self.keep_mouse_off(),
            panel_background_id: state.panel_background_id,
        }
    }

    /// `theme` with the buttons of the sidebar as large as the room asks, where
    /// the template asks for less.
    fn with_large_bar_buttons(
        &self,
        mut theme: BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        let asked = self.room.bar_button;
        if self.template.theme().px(TOUCH_TARGET).unwrap_or(0) < asked {
            theme.insert(TOUCH_TARGET_VARIABLE.into(), format!("{asked}px"));
        }
        theme
    }

    /// The square keys the page area holds in the panel's room, with the key
    /// size in use.
    fn grid(&self) -> GridDto {
        let key = self.key_in_use().px();
        // The strip is there or not as in the template as it was loaded.
        let capacity = self.full_template.key_capacity_in(self.room, key);
        GridDto {
            cols: capacity.cols,
            rows: capacity.rows,
            key_size: u16::try_from(self.template.key_px(key)).unwrap_or(u16::MAX),
            mode: layout_name(self.layout),
        }
    }

    pub fn input(&self) -> &I {
        &self.input
    }

    pub fn config(&self) -> &S {
        &self.config
    }

    pub fn clock(&self) -> &C {
        &self.clock
    }

    fn component_dto(&self, view: ComponentView) -> ComponentDto {
        // The button as it shows now: the tap of its face is the one pressed.
        let component = self
            .template
            .find_component(&ComponentId::new(view.id.as_str()))
            .map(|component| {
                let reading = reading_now(component, &self.state, self.keep_mouse_off);
                component.faced(reading.as_ref())
            });
        let component = component.as_ref();
        let app_action = component.and_then(|component| match &component.action {
            Some(Action::App(app)) => Some(app_action_name(app)),
            Some(
                Action::Game(_)
                | Action::Keys(_)
                | Action::Sequence(_)
                | Action::Hold(_)
                | Action::Loop(_)
                | Action::Repeat(_),
            )
            | None => None,
        });
        let repeats =
            component.is_some_and(|component| matches!(component.action, Some(Action::Repeat(_))));
        // The icon it shows now, its face's if the face changes it.
        let icon_mask = component
            .and_then(|component| component.visual.icon)
            .and_then(|icon| self.template.images().get(icon.0))
            .is_some_and(|asset| matches!(asset.origin, ImageOrigin::Library(_)));
        ComponentDto {
            id: view.id,
            row: view.row,
            col: view.col,
            row_span: view.row_span,
            col_span: view.col_span,
            label: view.label,
            sublabel: view.sublabel,
            action_kind: match view.action_kind {
                ActionKind::Game => "game",
                ActionKind::App => "app",
                ActionKind::Keys => "keys",
                ActionKind::Steps => "steps",
                ActionKind::Hold => "hold",
                ActionKind::None => "none",
            },
            app_action,
            image_id: view.image_id,
            icon_id: view.icon_id,
            icon_mask,
            hide_label: view.hide_label,
            style: view
                .style
                .into_iter()
                .map(|var| (var.name, var.value))
                .collect(),
            long_press: view.long_press.map(GestureStateDto::from),
            double_tap: view.double_tap.map(GestureStateDto::from),
            enabled: view.enabled,
            active: view.active.map(|active| ActiveDto::of(active, component)),
            repeats,
            widget: view.widget.map(WidgetDto::from),
        }
    }
}

/// Whether a span is the one cell a button covers when it says nothing.
fn is_one(span: &u16) -> bool {
    *span == 1
}

/// `template` with its texts in the language it takes for `languages` and its
/// keys in the one it takes for `keys`, with only the launchers `launchers`
/// shows, as the panel shows it; and the language it is
/// read in, if anything says it. Its numbers are written in that one, or else
/// in `own`, the one Plinth speaks.
fn shown_with(
    template: &Template,
    languages: &[LanguageTag],
    keys: Option<&LanguageTag>,
    own: &LanguageTag,
    launchers: &dyn Launchers,
) -> (Template, Option<LanguageTag>) {
    let texts = template.language_for(languages);
    let keys = template.keys_language_for(keys);
    let spoken = template.spoken_language(languages);
    let shown = template
        .in_language(texts.as_ref(), keys.as_ref())
        .writing_numbers_in(spoken.as_ref().unwrap_or(own))
        .shown(|name| launchers.shows(name));
    (shown, spoken)
}

/// What the id of an image has after it for its slowed one.
const SLOWED: &str = "-balanced";

/// The animated images of a template, to be slowed with the panel let go.
pub struct PicturesToSlow {
    generation: u64,
    /// Each with the id of its slowed one.
    images: Vec<(String, ImageAsset)>,
}

/// Those that could be slowed, as `data:` URIs by their ids.
pub struct SlowedPictures {
    generation: u64,
    images: BTreeMap<String, String>,
}

impl PicturesToSlow {
    fn of(template: &Template, generation: u64) -> Self {
        let images = template.images().iter().enumerate();
        let images = images
            .filter(|(_, asset)| asset.animated)
            .map(|(index, asset)| {
                let id = image_id(generation, ImageRef(index));
                (format!("{id}{SLOWED}"), asset.clone())
            })
            .collect();
        Self { generation, images }
    }

    pub fn make(self) -> SlowedPictures {
        let slowed = |(id, asset): (String, ImageAsset)| {
            Some((id, data_uri::slowed_of(asset.kind, &asset.bytes)?))
        };
        SlowedPictures {
            generation: self.generation,
            images: self.images.into_iter().filter_map(slowed).collect(),
        }
    }
}

/// Has the pictures of `panel` slowed by `make`, if what is chosen needs it,
/// and says whether the UI has to ask for the images again. The panel is let go
/// meanwhile, and answers with those it had.
pub fn slow_pictures<I, P, C, S>(
    panel: &Mutex<Panel<I, P, C, S>>,
    make: impl FnOnce(PicturesToSlow) -> SlowedPictures,
) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let lock = || panel.lock().unwrap_or_else(PoisonError::into_inner);
    let to_slow = lock().pictures_to_slow();
    let slowed = to_slow.map(make);
    slowed.is_some_and(|slowed| lock().put_slowed(slowed))
}

/// The images of `template` as `data:` URIs, by the ids `render` gives them.
/// An animated one also has a still one, by its id and `-still`: what the UI
/// paints in its place when the user reduces motion. It is the first frame of
/// a GIF, an APNG or a WebP, as a PNG, and an SVG held at its first instant.
/// One whose frames cannot be read has none, and stays animated. With Balanced
/// as how much they are `moving`, one that can be slowed also has a slowed one,
/// by its id and `-balanced`: as heavy as itself, so no other choice has it.
fn encode_images(
    template: &Template,
    generation: u64,
    moving: MovingPictures,
) -> BTreeMap<String, String> {
    let mut images = BTreeMap::new();
    for (index, asset) in template.images().iter().enumerate() {
        let id = image_id(generation, ImageRef(index));
        if asset.animated {
            let still = data_uri::still_of(asset.kind, &asset.bytes);
            images.extend(still.map(|uri| (format!("{id}-still"), uri)));
        }
        images.insert(id, data_uri::of(asset));
    }
    if moving == MovingPictures::Balanced {
        images.extend(PicturesToSlow::of(template, generation).make().images);
    }
    images
}

fn app_action_name(action: &AppAction) -> &'static str {
    match action {
        AppAction::Navigate(NavIntent::NextPage) => "next_page",
        AppAction::Navigate(NavIntent::PrevPage) => "prev_page",
        AppAction::Navigate(NavIntent::GoToPage(_)) => "go_to_page",
        AppAction::Navigate(NavIntent::OpenFolder(_)) => "open_folder",
        AppAction::Navigate(NavIntent::Back) => "back",
        AppAction::Navigate(NavIntent::Home) => "home",
        AppAction::ToggleLock => "toggle_lock",
        AppAction::SwitchSidebarSide => "switch_sidebar",
        AppAction::ToggleMouseGuard => "toggle_mouse_guard",
        AppAction::Quit => "quit",
        AppAction::Launch(_) => "launch",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device_desk::LOCK_IN_TOOLS;
    use crate::templates::{columns_template, ten_columns_template};
    use plinth_application::testing::{
        Entry, FakeClock, FakeInputSender, InMemoryConfigStore, RecordingBackground,
        ShowAllLaunchers, Timeline,
    };
    use plinth_application::{KeyEvent, StoreError, StoreProblem};
    use plinth_domain::{
        ActionCatalog, ActionId, BarShape, DomainError, FolderId, ImageKind, PageId, ScanCode,
    };
    use plinth_infra::image_still::first_frame_png;
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::launchers::{LaunchTarget, LauncherEntry, TableLaunchers};

    type TestPanel<S> = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, S>;

    /// A first launch with `Small` keys, 64px, the size `size.button.min`
    /// gives every key by default: the sizes the tests here were written for.
    fn small_keys() -> InMemoryConfigStore {
        InMemoryConfigStore::new(prefs(SidebarSide::Right, None))
    }

    fn panel() -> TestPanel<InMemoryConfigStore> {
        panel_with(ONE_BUTTON_TEMPLATE)
    }

    fn panel_with(template: &str) -> TestPanel<InMemoryConfigStore> {
        panel_with_config(template, small_keys())
    }

    fn panel_with_config<S: ConfigStore>(template: &str, config: S) -> TestPanel<S> {
        panel_of(&TemplatePackage::single_file(template), config)
    }

    fn panel_of<S: ConfigStore>(package: &TemplatePackage, config: S) -> TestPanel<S> {
        Panel::new(
            package,
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            config,
            PANEL_SIZE,
        )
        .expect("the template loads")
    }

    fn single(yaml: &str) -> TemplatePackage {
        TemplatePackage::single_file(yaml)
    }

    /// A press on `id`, made on the view on screen, as the UI sends it.
    fn press_here<S: ConfigStore>(
        panel: &mut TestPanel<S>,
        id: &str,
    ) -> Result<Outcome, PanelError> {
        let seen = panel.render().view.key;
        panel.press(id, &seen, false, Gesture::Tap)
    }

    /// The answer to a press on `id`, made on the view on screen.
    fn answer_here<S: ConfigStore>(
        panel: &mut TestPanel<S>,
        id: &str,
    ) -> Result<Answer, PanelError> {
        let seen = panel.render().view.key;
        panel.answer_press(id, &seen, false, Gesture::Tap)
    }

    /// The page on screen, as the UI reads it.
    fn shown<S: ConfigStore>(panel: &TestPanel<S>) -> serde_json::Value {
        serde_json::to_value(panel.render()).unwrap()["view"]["page"].clone()
    }

    /// Moves `n` pages on, as `n` swipes forward do.
    fn go_to<S: ConfigStore>(panel: &mut TestPanel<S>, n: usize) {
        for _ in 0..n {
            panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
        }
    }

    /// The error of the preferences for `why`.
    fn store_error(why: &str) -> StoreError {
        StoreError {
            file: "prefs.json",
            problem: StoreProblem::NotWritten(why.into()),
        }
    }

    /// A store that can neither read nor write: a first launch with a
    /// read-only config directory.
    struct FailingConfigStore;

    impl ConfigStore for FailingConfigStore {
        fn load(&self) -> Result<Prefs, StoreError> {
            Err(store_error("no prefs"))
        }

        fn save(&self, _prefs: &Prefs) -> Result<(), StoreError> {
            Err(store_error("read-only"))
        }
    }

    #[test]
    fn panel_press_world_map_emits_m() {
        let mut panel = panel();
        press_here(&mut panel, "volume_up").unwrap();
        assert_eq!(
            panel.input().recorded(),
            vec![KeyEvent::down(ScanCode(50)), KeyEvent::up(ScanCode(50))]
        );
    }

    #[test]
    fn press_unknown_component_is_an_error() {
        let mut panel = panel();
        assert!(matches!(
            press_here(&mut panel, "nope"),
            Err(PanelError::Action(_))
        ));
        assert!(panel.input().recorded().is_empty());
    }

    #[test]
    fn render_lists_the_only_button() {
        let view = panel().render();
        assert_eq!(view.view.location.page_index, 0);
        assert_eq!(view.view.location.page_count, 1);
        let components = &view.view.page.components;
        assert_eq!(components.len(), 1);
        assert_eq!(components[0].id, "volume_up");
        assert_eq!(components[0].label.as_deref(), Some("Volume up"));
        assert_eq!(components[0].action_kind, "keys");
    }

    #[test]
    fn render_view_serializes_in_camel_case() {
        let json = serde_json::to_value(panel().render()).unwrap();
        assert!(json["view"]["location"].get("pageIndex").is_some());
        assert!(json.get("mouseGuard").is_some());
        assert!(json["view"]["page"]["components"][0]
            .get("actionKind")
            .is_some());
    }

    #[test]
    fn demo_template_has_three_pages() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        let view = panel.render();
        assert_eq!(view.view.location.page_count, 3);
        let ids: Vec<&str> = view
            .view
            .page
            .components
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(ids, vec!["volume_up", "volume_down", "open_tools"]);
        // The last of the three is two swipes away, and there is no fourth.
        go_to(&mut panel, 2);
        assert_eq!(panel.render().view.location.page_index, 2);
        assert!(matches!(
            panel.navigate(&NavIntentDto::NextPage),
            Err(PanelError::Blocked(Refusal::Edge))
        ));
    }

    #[test]
    fn navigate_next_moves_to_page_1() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(panel.render().view.location.page_index, 1);
    }

    #[test]
    fn navigate_past_the_last_page_is_blocked() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        assert!(matches!(
            panel.navigate(&NavIntentDto::NextPage),
            Err(PanelError::Blocked(Refusal::Edge))
        ));
        assert_eq!(panel.render().view.location.page_index, 2);
    }

    #[test]
    fn render_includes_the_sidebar() {
        let view = panel_with(FOLDERS_TEMPLATE).render();
        let ids: Vec<&str> = view.sidebar.iter().map(|c| c.id.as_str()).collect();
        assert!(ids.contains(&"lock"));
        assert!(ids.contains(&"mouse"));
        assert_eq!(view.sidebar_side, "right");
        let lock = view.sidebar.iter().find(|c| c.id == "lock").unwrap();
        assert_eq!(lock.app_action, Some("toggle_lock"));
        let mouse = view.sidebar.iter().find(|c| c.id == "mouse").unwrap();
        assert_eq!(mouse.app_action, Some("toggle_mouse_guard"));
    }

    #[test]
    fn switch_side_moves_the_sidebar_and_saves_it() {
        let mut panel = panel_with(&with_switch_side(FOLDERS_TEMPLATE));
        press_here(&mut panel, "switch_side").unwrap();
        assert_eq!(panel.render().sidebar_side, "left");
        assert_eq!(
            panel.config().load().unwrap().sidebar_side,
            SidebarSide::Left
        );
    }

    #[test]
    fn saved_side_wins_over_the_template() {
        let config = InMemoryConfigStore::new(Prefs {
            sidebar_side: SidebarSide::Left,
            last_template: None,
            display: DisplayPrefs::default(),
            key_size: KeySize::Small,
            layout: Layout::default(),
            motion: Motion::default(),
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
        });
        let panel = panel_with_config(FOLDERS_TEMPLATE, config);
        assert_eq!(panel.render().sidebar_side, "left");
    }

    #[test]
    fn missing_prefs_fall_back_to_the_template() {
        let panel = panel_with_config(FOLDERS_TEMPLATE, FailingConfigStore);
        assert_eq!(panel.render().sidebar_side, "right");
    }

    #[test]
    fn failed_save_keeps_the_panel_working() {
        let mut panel = panel_with_config(&with_switch_side(FOLDERS_TEMPLATE), FailingConfigStore);
        assert!(press_here(&mut panel, "switch_side").is_ok());
        assert_eq!(panel.render().sidebar_side, "left");
    }

    #[test]
    fn navigate_is_blocked_when_locked() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        press_here(&mut panel, "lock").unwrap();
        assert!(matches!(
            panel.navigate(&NavIntentDto::NextPage),
            Err(PanelError::Blocked(Refusal::LockEngaged))
        ));
        assert_eq!(panel.render().view.location.page_index, 0);
    }

    /// The demo template with `swipe_disabled_when_locked: false` at its root.
    fn swipe_through_the_lock() -> String {
        format!("swipe_disabled_when_locked: false\n{FOLDERS_TEMPLATE}")
    }

    #[test]
    fn a_template_can_let_the_swipe_through_the_lock() {
        let mut panel = panel_with(&swipe_through_the_lock());
        press_here(&mut panel, "lock").unwrap();
        assert_eq!(json(panel.render())["canSwipe"], true);

        let view = json(panel.answer_navigate(&NavIntentDto::NextPage).unwrap());
        assert_eq!(view["view"]["location"]["pageIndex"], 1);
        assert_eq!(view["transition"], "next");
        assert_eq!(view["locked"], true);
        assert_eq!(view["canSwipe"], true);
    }

    #[test]
    fn the_lock_stops_the_swipe_by_default() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert_eq!(json(panel.render())["canSwipe"], true);
        press_here(&mut panel, "lock").unwrap();

        let view = json(panel.answer_navigate(&NavIntentDto::NextPage).unwrap());
        assert_eq!(view["view"]["location"]["pageIndex"], 0);
        assert_eq!(view["transition"], "none");
        assert_eq!(view["canSwipe"], false);
    }

    #[test]
    fn every_refusal_maps_to_blocked() {
        use Refusal::*;
        const REFUSALS: [Refusal; 6] = [
            LockEngaged,
            Edge,
            NotVisible,
            StaleView,
            NotAvailable,
            NoGesture,
        ];
        for (i, r) in REFUSALS.into_iter().enumerate() {
            // A new Refusal does not compile here until it has its place in REFUSALS.
            let place = match r {
                LockEngaged => 0,
                Edge => 1,
                NotVisible => 2,
                StaleView => 3,
                NotAvailable => 4,
                NoGesture => 5,
            };
            assert_eq!(place, i, "{r:?}");
            assert!(
                matches!(
                    map_app_error(AppError::Refused(r)),
                    PanelError::Blocked(got) if got == r
                ),
                "{r:?}"
            );
        }
    }

    #[test]
    fn app_actions_keep_their_1_0_names() {
        for (raw, name) in [
            ("app.next_page", "next_page"),
            ("app.prev_page", "prev_page"),
            ("app.go_to_page:world", "go_to_page"),
            ("app.toggle_lock", "toggle_lock"),
            ("app.switch_sidebar", "switch_sidebar"),
            ("app.quit", "quit"),
        ] {
            let Ok(Action::App(app)) = ActionCatalog::default().resolve(raw) else {
                panic!("`{raw}` is not an app action");
            };
            assert_eq!(app_action_name(&app), name, "`{raw}`");
        }
    }

    #[test]
    fn an_unbound_action_stays_an_action_error() {
        let error = map_app_error(AppError::Domain(DomainError::ActionNotBound(
            ActionId::new("demo.x"),
        )));
        assert!(
            error.reason(UiLanguage::English) == "action `demo.x` has no key bound to it",
            "{error:?}"
        );
    }

    #[test]
    fn swiping_back_on_the_first_page_is_an_edge() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert!(matches!(
            panel.navigate(&NavIntentDto::PrevPage),
            Err(PanelError::Blocked(Refusal::Edge))
        ));
        assert_eq!(panel.render().view.location.page_index, 0);
    }

    /// Two pages: `main` with a launcher button `notes`, a key `map` whose long press opens
    /// `music`, a button of `music` and one of `hidden`, over 2 rows and 3 columns; `more`
    /// with a key that holds W. The sidebar has a launcher button too.
    const LAUNCH_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
      - { id: map, position: { row: 0, col: 1 }, keys: "m", label: "Map", long_press: { action: "app.launch:music" } }
      - { id: hidden, position: { row: 1, col: 0 }, action: "app.launch:hidden", label: "Hidden" }
      - { id: music, position: { row: 1, col: 2 }, action: "app.launch:music", label: "Music" }
  - id: more
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "w", label: "Run" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: side, position: { row: 1, col: 0 }, action: "app.switch_sidebar", label: "Side" }
    - { id: side_notes, position: { row: 2, col: 0 }, action: "app.launch:notes", label: "Notes" }
"#;

    /// Launchers of `entries`, each a name and whether the user shows it, that open nothing.
    fn launchers_of(entries: &[(&str, bool)]) -> Arc<dyn Launchers> {
        let entries = entries
            .iter()
            .map(|(name, show)| LauncherEntry {
                name: LauncherName::new(name).unwrap(),
                target: LaunchTarget::Program(format!("{name}.exe")),
                args: Vec::new(),
                show: *show,
            })
            .collect();
        Arc::new(TableLaunchers::new(
            entries,
            Box::new(|_, _| Ok(())),
            Box::new(|_| true),
        ))
    }

    /// The ids of `components`, as the UI reads them.
    fn ids(components: &serde_json::Value) -> Vec<String> {
        components
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_hidden_launcher_is_not_in_the_view() {
        let mut panel = panel_with(LAUNCH_TEMPLATE);
        // With no launchers, none is on screen, and the page keeps its grid.
        let page = shown(&panel);
        assert_eq!(ids(&page["components"]), vec!["map"]);
        assert_eq!(
            (page["rows"].clone(), page["cols"].clone()),
            (2.into(), 3.into())
        );
        assert!(page["components"][0].get("longPress").is_none());
        assert_eq!(ids(&json(panel.render())["sidebar"]), vec!["lock", "side"]);

        // `notes` is shown, `hidden` is not, and `music` is not defined.
        assert!(panel.set_launchers(launchers_of(&[("notes", true), ("hidden", false)])));
        let page = shown(&panel);
        assert_eq!(ids(&page["components"]), vec!["notes", "map"]);
        assert_eq!(page["components"][0]["appAction"], "launch");
        assert_eq!(
            (page["rows"].clone(), page["cols"].clone()),
            (2.into(), 3.into())
        );
        assert!(page["components"][1].get("longPress").is_none());
        assert_eq!(
            ids(&json(panel.render())["sidebar"]),
            vec!["lock", "side", "side_notes"]
        );

        // What is not on screen cannot be pressed, by any gesture.
        assert!(matches!(
            press_here(&mut panel, "music"),
            Err(PanelError::Action(_))
        ));
        let seen = panel.render().view.key;
        assert!(matches!(
            panel.press("map", &seen, false, Gesture::LongPress),
            Err(PanelError::Blocked(Refusal::NoGesture))
        ));
        assert!(panel.input().recorded().is_empty());
    }

    #[test]
    fn the_view_says_whether_the_sidebar_has_its_indicator() {
        let indicator = |yaml: &str| json(panel_with(yaml).render())["sidebarIndicator"].clone();
        let pages = |more: &str| {
            format!(
                r#"schema_version: "1.0"
metadata: {{ game: "World of Warcraft", version: "1.0", author: "plinth" }}
pages:
  - id: main
    components:
      - {{ id: map, position: {{ row: 0, col: 0 }}, keys: "m", label: "Map" }}
{more}sidebar:
  default_side: right
  components:
    - {{ id: home, position: {{ row: 0, col: 0 }}, action: "app.home", label: "Home" }}
"#
            )
        };
        assert_eq!(indicator(&pages("")), false);
        let second = r#"  - id: more
    components:
      - { id: run, position: { row: 0, col: 0 }, keys: "w", label: "Run" }
"#;
        assert_eq!(indicator(&pages(second)), true);
        // A folder that only opens `notes`, which no launcher shows here: the
        // panel draws neither it nor the key that opens it, and the strip
        // stays, as the template was loaded with it.
        let folder = r#"      - { id: tools, position: { row: 0, col: 1 }, action: "app.open_folder:tools", label: "Tools" }
folders:
  - id: tools
    pages:
      - id: first
        components:
          - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
"#;
        let panel = panel_with(&pages(folder));
        assert_eq!(ids(&shown(&panel)["components"]), vec!["map"]);
        assert_eq!(json(panel.render())["sidebarIndicator"], true);
    }

    #[test]
    fn the_startup_errors_are_told_once_and_in_order() {
        let mut panel = panel_with(LAUNCH_TEMPLATE);
        assert_eq!(panel.take_startup_errors(), []);

        // The template first, though its name goes after in the alphabet.
        let template = StartupError::from(TemplateRefusal {
            name: "zeta".into(),
            title: None,
            why: crate::templates::Refusal::DidNotLoad(plinth_application::TemplateError::Number {
                field: "row".into(),
            }),
        });
        let launchers = StartupError::Launchers(LaunchersFileError::NotValid("x".into()));
        panel.set_startup_errors(vec![template.clone(), launchers.clone()]);
        assert_eq!(panel.take_startup_errors(), [template, launchers]);
        assert_eq!(panel.take_startup_errors(), []);
    }

    /// Kept with Plinth in one language, it is said in the one of when it is asked for.
    #[test]
    fn a_startup_error_is_said_in_the_language_of_when_it_is_told() {
        let error = StartupError::Launchers(LaunchersFileError::NotValid("x".into()));
        for (language, says) in [
            (
                UiLanguage::English,
                "launchers.json is not valid: x. No launcher",
            ),
            (
                UiLanguage::Spanish,
                "launchers.json no es válido: x. No se muestra",
            ),
        ] {
            let card = error.card(language);
            assert_eq!(card.name, "launchers.json");
            assert!(card.message.starts_with(says), "{}", card.message);
        }
    }

    /// The panel gets which applications still have it, or none if it is where it was: its card
    /// says of that one that it was not deleted, and not that it did not load. The rest say
    /// nothing of deleting.
    #[test]
    fn what_was_not_deleted_is_told_with_who_still_has_it() {
        for deleting in [vec![], vec!["Enshrouded".to_string()]] {
            let error = StartupError::NotDeleted {
                name: "Mist".into(),
                reason: ReasonDto {
                    message: "El disco está lleno".into(),
                    original: Some("The disk is full".into()),
                },
                deleting: deleting.clone(),
            };
            assert_eq!(
                serde_json::to_value(error.card(UiLanguage::Spanish)).unwrap(),
                serde_json::json!({
                    "name": "Mist", "message": "El disco está lleno", "original": "The disk is full",
                    "deleting": deleting,
                })
            );
        }
        let launchers = StartupError::Launchers(LaunchersFileError::NotValid("x".into()));
        let card = serde_json::to_value(launchers.card(UiLanguage::English)).unwrap();
        assert_eq!(card.get("deleting"), None, "{card}");
    }

    /// Refused with Plinth in English and asked for once it is in Spanish.
    #[test]
    fn a_refusal_kept_is_told_in_the_language_of_now() {
        let mut language = crate::say::Language {
            system: vec![LanguageTag::parse("en-US").unwrap()],
            chosen: None,
            offered: UiLanguage::ALL.to_vec(),
        };
        let mut panel = panel_with(LAUNCH_TEMPLATE);
        let gone = StartupError::from(TemplateRefusal {
            name: "raid".into(),
            title: None,
            why: crate::templates::Refusal::Gone,
        });
        assert_eq!(
            gone.card(language.ui()).message,
            "`raid` is no longer in its folder"
        );
        panel.set_startup_errors(vec![gone]);

        language.chosen = Some(LanguageTag::parse("es").unwrap());

        let told: Vec<TemplateErrorPayload> = panel
            .take_startup_errors()
            .iter()
            .map(|error| error.card(language.ui()))
            .collect();
        assert_eq!(
            told,
            [TemplateErrorPayload {
                name: "raid".into(),
                message: "`raid` ya no está en su carpeta".into(),
                original: None,
                deleting: None,
            }]
        );
    }

    /// The card gets both, so who asks for help has the words in English.
    #[test]
    fn the_card_of_a_template_has_its_reason_and_the_original() {
        let error = StartupError::from(TemplateRefusal {
            name: "raid".into(),
            title: None,
            why: crate::templates::Refusal::DidNotLoad(plinth_application::TemplateError::Number {
                field: "row".into(),
            }),
        });
        let card = |message: &str, original: Option<&str>| TemplateErrorPayload {
            name: "raid".into(),
            message: message.into(),
            original: original.map(str::to_string),
            deleting: None,
        };
        assert_eq!(
            error.card(UiLanguage::Spanish),
            card(
                "el campo numérico `row` no es válido",
                Some("invalid numeric field `row`")
            )
        );
        assert_eq!(
            error.card(UiLanguage::English),
            card("invalid numeric field `row`", None)
        );
    }

    #[test]
    fn new_launchers_keep_the_lock_and_the_page() {
        let mut panel = panel_with(LAUNCH_TEMPLATE);
        go_to(&mut panel, 1);
        press_here(&mut panel, "side").unwrap();
        press_here(&mut panel, "lock").unwrap();
        // A hold goes through the lock; the lock going on would let it go.
        press_here(&mut panel, "run").unwrap();
        let before = json(panel.render());
        let sent = panel.input().recorded();

        assert!(panel.set_launchers(launchers_of(&[("notes", true)])));

        let after = json(panel.render());
        assert_eq!(after["view"]["key"], "root/more");
        assert_eq!(after["locked"], true);
        assert_eq!(after["sidebarSide"], before["sidebarSide"]);
        assert_ne!(after["sidebarSide"], "right");
        assert_eq!(after["generation"], before["generation"]);
        assert_eq!(
            after["view"]["page"]["components"][0]["active"],
            serde_json::json!({ "kind": "hold" })
        );
        assert_eq!(ids(&after["sidebar"]), vec!["lock", "side", "side_notes"]);
        // Nothing was let go or sent.
        assert_eq!(panel.input().recorded(), sent);

        // The same launchers again change nothing on screen.
        assert!(!panel.set_launchers(launchers_of(&[("notes", true)])));
        assert_eq!(json(panel.render()), after);
    }

    /// Two pages: `main` with a key, `edit` with `select_all` (Ctrl+A, and
    /// Ctrl+E in Spanish) and `run`, which holds W and changes only its label
    /// in Spanish; the sidebar has the lock and the side.
    const LANGUAGE_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
  - id: edit
    components:
      - id: select_all
        position: { row: 0, col: 0 }
        keys: "ctrl+a"
        label: "Select all"
        languages:
          es: { keys: "ctrl+e", label: "Seleccionar todo" }
      - { id: run, position: { row: 0, col: 1 }, hold: "w", label: "Run", languages: { es: { label: "Correr" } } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: side, position: { row: 1, col: 0 }, action: "app.switch_sidebar", label: "Side" }
"#;

    fn languages(tags: &[&str]) -> Vec<LanguageTag> {
        tags.iter()
            .map(|tag| LanguageTag::parse(tag).unwrap())
            .collect()
    }

    /// The first of `tags`: the one of the keys, when `tags` are those of
    /// Windows.
    fn first(tags: &[&str]) -> Option<LanguageTag> {
        languages(tags).into_iter().next()
    }

    /// The labels of the page on screen, as the UI reads them.
    fn labels<S: ConfigStore>(panel: &TestPanel<S>) -> Vec<String> {
        shown(panel)["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["label"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn the_view_speaks_the_language_of_windows() {
        let mut panel = panel_with(LANGUAGE_TEMPLATE);
        go_to(&mut panel, 1);
        // Before the system's languages are known, every button is its own.
        assert_eq!(labels(&panel), vec!["Select all", "Run"]);

        assert!(panel.set_languages(languages(&["es-ES", "en-US"]), first(&["es-ES", "en-US"])));
        assert_eq!(labels(&panel), vec!["Seleccionar todo", "Correr"]);
        // The same languages again change nothing on screen.
        assert!(!panel.set_languages(languages(&["es-ES", "en-US"]), first(&["es-ES", "en-US"])));

        assert!(panel.set_languages(languages(&["en-US"]), first(&["en-US"])));
        assert_eq!(labels(&panel), vec!["Select all", "Run"]);

        // Another template is shown in the languages the panel keeps.
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        panel
            .switch_template("languages.yaml", &single(LANGUAGE_TEMPLATE))
            .unwrap();
        go_to(&mut panel, 1);
        assert_eq!(labels(&panel), vec!["Seleccionar todo", "Correr"]);

        // A template without languages is the same in any.
        let mut plain = panel_with(ONE_BUTTON_TEMPLATE);
        assert!(!plain.set_languages(languages(&["es-ES"]), first(&["es-ES"])));
    }

    /// A named page, a page without a name and a folder, each with a name
    /// in Spanish.
    const NAMES_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    name: "Main"
    languages: { es: { name: "Principal" } }
    components:
      - { id: open_tools, position: { row: 0, col: 0 }, action: "app.open_folder:tools", label: "Tools" }
folders:
  - id: tools
    name: "Tools"
    languages: { es: { name: "Banda" } }
    pages:
      - id: boss
        languages: { es: { name: "Jefe" } }
        components:
          - { id: raid_back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    #[test]
    fn the_trail_speaks_the_language() {
        let location = |panel: &TestPanel<InMemoryConfigStore>| {
            let location = &json(panel.render())["view"]["location"];
            (location["pageName"].clone(), location["trail"].clone())
        };
        for (system, main, tools, boss) in [
            ("es-ES", "Principal", "Banda", serde_json::json!("Jefe")),
            ("en-US", "Main", "Tools", serde_json::Value::Null),
        ] {
            let mut panel = panel_with(NAMES_TEMPLATE);
            panel.set_languages(languages(&[system]), first(&[system]));
            assert_eq!(
                location(&panel),
                (serde_json::json!(main), serde_json::json!([])),
                "{system}"
            );
            let raid_open = location_after(&mut panel, &["tools"]);
            assert_eq!(
                (raid_open["pageName"].clone(), raid_open["trail"].clone()),
                (boss, serde_json::json!([{ "id": "tools", "name": tools }])),
                "{system}"
            );
        }
    }

    #[test]
    fn a_press_sends_the_keys_of_the_language() {
        let ctrl = |key: u16| {
            vec![
                KeyEvent::down(ScanCode(29)),
                KeyEvent::down(ScanCode(key)),
                KeyEvent::up(ScanCode(key)),
                KeyEvent::up(ScanCode(29)),
            ]
        };
        let mut panel = panel_with(LANGUAGE_TEMPLATE);
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        go_to(&mut panel, 1);
        press_here(&mut panel, "select_all").unwrap();
        assert_eq!(panel.input().recorded(), ctrl(18));

        let mut panel = panel_with(LANGUAGE_TEMPLATE);
        panel.set_languages(languages(&["en-US"]), first(&["en-US"]));
        go_to(&mut panel, 1);
        press_here(&mut panel, "select_all").unwrap();
        assert_eq!(panel.input().recorded(), ctrl(30));
    }

    #[test]
    fn set_languages_keeps_the_lock_and_the_page() {
        let mut panel = panel_with(LANGUAGE_TEMPLATE);
        go_to(&mut panel, 1);
        press_here(&mut panel, "side").unwrap();
        press_here(&mut panel, "lock").unwrap();
        // A hold goes through the lock; the lock going on would let it go.
        press_here(&mut panel, "run").unwrap();
        let before = json(panel.render());
        let sent = panel.input().recorded();

        assert!(panel.set_languages(languages(&["es-ES"]), first(&["es-ES"])));

        let after = json(panel.render());
        assert_eq!(after["view"]["key"], "root/edit");
        assert_eq!(after["locked"], true);
        assert_eq!(after["sidebarSide"], before["sidebarSide"]);
        assert_ne!(after["sidebarSide"], "right");
        assert_eq!(after["generation"], before["generation"]);
        assert_eq!(
            after["view"]["page"]["components"][1]["active"],
            serde_json::json!({ "kind": "hold" })
        );
        assert_eq!(after["view"]["page"]["components"][1]["label"], "Correr");
        // Nothing was let go or sent.
        assert_eq!(panel.input().recorded(), sent);
    }

    /// `cpu` and `ram`, the memory in GB, with their texts in English and
    /// beside them the ones of `more`; `ram` reads the same in all of them.
    fn beside_template(more: &[&str]) -> String {
        let texts = |text: &str| -> String {
            let more: String = more
                .iter()
                .map(|language| format!(", {language}: \"{text}\""))
                .collect();
            format!("{{ en: \"{text}\"{more} }}")
        };
        format!(
            r#"schema_version: "1.0"
metadata: {{ game: "World of Warcraft", version: "1.0", author: "plinth" }}
pages:
  - id: main
    components:
      - {{ id: cpu, position: {{ row: 0, col: 0 }}, keys: "m", label: {} }}
      - {{ id: ram, position: {{ row: 0, col: 1 }}, label: {}, show: {{ source: system.memory, params: {{ unit: gb }} }} }}
sidebar:
  default_side: right
  components:
    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"#,
            texts("CPU"),
            texts("{value} GB"),
        )
    }

    /// 24 GB in use of 32.
    fn memory_in_use() -> Arc<plinth_application::testing::FakeReadings> {
        let readings = plinth_application::testing::FakeReadings::new();
        readings.set_memory(Some(plinth_domain::MemoryUse {
            total_bytes: 32 << 30,
            available_bytes: 8 << 30,
        }));
        Arc::new(readings)
    }

    /// `null` or a language, but always there.
    fn language_of<S: ConfigStore>(panel: &TestPanel<S>) -> serde_json::Value {
        let view = json(panel.render());
        view.get("language").expect("the view says it").clone()
    }

    #[test]
    fn the_view_says_the_language_of_the_template() {
        let mut panel = panel_with(&beside_template(&["es", "pt-BR"]));
        for (system, expected) in [
            (&["es-ES", "en-US"][..], "es"),
            (&["en-US", "es-ES"], "en"),
            (&["pt-PT"], "pt-BR"),
            // None of its own, so its English; and the next one of the user.
            (&["ja"], "en"),
            (&["ja", "es-MX"], "es"),
        ] {
            panel.set_languages(languages(system), first(system));
            assert_eq!(language_of(&panel), expected, "{system:?}");
        }
        // Another template says its own.
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        panel
            .switch_template("other.yaml", &single(&beside_template(&["fr"])))
            .unwrap();
        assert_eq!(language_of(&panel), "en");
    }

    #[test]
    fn a_template_that_does_not_say_its_language_has_none_in_the_view() {
        let mut panel = panel_with(LANGUAGE_TEMPLATE);
        panel.set_languages(languages(&["en-US", "es-ES"]), first(&["en-US", "es-ES"]));
        assert_eq!(language_of(&panel), serde_json::Value::Null);
        // It says the one it declares.
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        assert_eq!(language_of(&panel), "es");
    }

    #[test]
    fn another_language_is_a_change_though_every_text_reads_the_same() {
        // The memory is not read yet, so no label changes.
        let mut panel = panel_with(&beside_template(&["es", "ja"]));
        panel.set_languages(languages(&["en-US"]), first(&["en-US"]));
        assert!(panel.set_languages(languages(&["es-ES"]), first(&["es-ES"])));
        assert_eq!(language_of(&panel), "es");
        assert!(!panel.set_languages(languages(&["es-MX"]), first(&["es-MX"])));
        assert!(panel.set_languages(languages(&["en-GB"]), first(&["en-GB"])));
        // English and Japanese write a number the same way.
        assert!(panel.set_languages(languages(&["ja"]), first(&["ja"])));
        assert_eq!(language_of(&panel), "ja");
    }

    #[test]
    fn a_reading_is_written_in_the_language_of_the_template() {
        let mut panel = panel_with(&beside_template(&["es"]));
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        panel.set_readings(memory_in_use() as Arc<dyn SystemReadings>);
        assert!(panel.read_due(Instant::now()));
        assert_eq!(button_of(&panel, "ram")["label"], "24,0 GB");
        // The reading is kept, and written again.
        assert!(panel.set_languages(languages(&["en-US"]), first(&["en-US"])));
        assert_eq!(button_of(&panel, "ram")["label"], "24.0 GB");
    }

    #[test]
    fn a_reading_is_written_in_each_language_of_plinth() {
        let tags = UiLanguage::ALL.map(UiLanguage::tag);
        let mut panel = panel_with(&beside_template(&tags[1..]));
        panel.set_readings(memory_in_use() as Arc<dyn SystemReadings>);
        assert!(panel.read_due(Instant::now()));
        let mut said = Vec::new();
        for tag in tags {
            panel.set_languages(languages(&[tag]), first(&[tag]));
            assert_eq!(language_of(&panel), tag);
            said.push(button_of(&panel, "ram")["label"].clone());
        }
        let (dot, comma) = ("24.0 GB", "24,0 GB");
        assert_eq!(
            said,
            [dot, comma, comma, comma, comma, comma, comma, dot, dot, dot]
        );
    }

    /// Keys that change by language, on a template whose own texts are in a
    /// language it does not say, stay as they were.
    #[test]
    fn a_language_that_only_has_keys_still_changes_them() {
        let template = LANGUAGE_TEMPLATE
            .replace(", label: \"Seleccionar todo\"", "")
            .replace(", languages: { es: { label: \"Correr\" } }", "");
        assert!(!template.contains("Seleccionar") && !template.contains("Correr"));
        let mut panel = panel_with(&template);
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        go_to(&mut panel, 1);
        assert_eq!(labels(&panel), vec!["Select all", "Run"]);
        assert_eq!(language_of(&panel), serde_json::Value::Null);
        press_here(&mut panel, "select_all").unwrap();
        assert_eq!(
            panel.input().recorded(),
            vec![
                KeyEvent::down(ScanCode(29)),
                KeyEvent::down(ScanCode(18)),
                KeyEvent::up(ScanCode(18)),
                KeyEvent::up(ScanCode(29)),
            ]
        );
    }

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

    /// A panel of `RUNNING_TEMPLATE` in English, on its second page with both
    /// buttons running, and the background its loop is in.
    fn running<S: ConfigStore>(config: S) -> (TestPanel<S>, Arc<RecordingBackground>) {
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel_with_config(RUNNING_TEMPLATE, config);
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        panel.set_languages(languages(&["en-US"]), first(&["en-US"]));
        go_to(&mut panel, 1);
        press_here(&mut panel, "run").unwrap();
        press_here(&mut panel, "farm").unwrap();
        assert_eq!(panel.input().recorded(), vec![KeyEvent::down(W)]);
        assert_eq!(background.started().len(), 1);
        (panel, background)
    }

    /// What each button of the page on screen keeps running.
    fn kinds_running<S: ConfigStore>(panel: &TestPanel<S>) -> Vec<serde_json::Value> {
        shown(panel)["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["active"]["kind"].clone())
            .collect()
    }

    #[test]
    fn changing_the_language_keeps_what_runs() {
        let (mut panel, background) = running(small_keys());
        assert_eq!(labels(&panel), vec!["Run", "Farm"]);

        let changed = panel.choose_language(
            Some(LanguageTag::parse("es").unwrap()),
            languages(&["es", "en-US"]),
        );

        assert!(matches!(changed, Ok(true)), "{changed:?}");
        assert_eq!(labels(&panel), vec!["Correr", "Cosechar"]);
        assert_eq!(panel.render().view.location.page_index, 1);
        assert_eq!(kinds_running(&panel), vec!["hold", "loop"]);
        assert_eq!(panel.input().recorded(), vec![KeyEvent::down(W)]);
        assert_eq!(background.started().len(), 1);
        assert_eq!(background.stopped(), vec![]);
        assert_eq!(background.stops_of_all(), 0);
        assert_eq!(
            panel.config().load().unwrap(),
            Prefs {
                language: Some(LanguageTag::parse("es").unwrap()),
                ..prefs(SidebarSide::Right, None)
            }
        );

        // Back to the one of the system.
        let changed = panel.choose_language(None, languages(&["en-US"]));
        assert!(matches!(changed, Ok(true)), "{changed:?}");
        assert_eq!(labels(&panel), vec!["Run", "Farm"]);
        assert_eq!(kinds_running(&panel), vec!["hold", "loop"]);
        assert_eq!(panel.input().recorded(), vec![KeyEvent::down(W)]);
        assert_eq!(panel.config().load().unwrap().language, None);
    }

    #[test]
    fn a_language_that_changes_nothing_on_the_panel_is_saved_too() {
        let mut panel = panel();
        let changed = panel.choose_language(
            Some(LanguageTag::parse("es").unwrap()),
            languages(&["es", "en-US"]),
        );
        assert!(matches!(changed, Ok(false)), "{changed:?}");
        assert_eq!(
            panel.config().load().unwrap().language,
            Some(LanguageTag::parse("es").unwrap())
        );
    }

    #[test]
    fn a_language_that_cannot_be_saved_changes_nothing() {
        let (mut panel, background) = running(FailingConfigStore);
        let before = json(panel.render());

        let changed = panel.choose_language(
            Some(LanguageTag::parse("es").unwrap()),
            languages(&["es", "en-US"]),
        );

        assert!(
            matches!(&changed, Err(e) if e == &store_error("read-only")),
            "{changed:?}"
        );
        assert_eq!(json(panel.render()), before);
        assert_eq!(labels(&panel), vec!["Run", "Farm"]);
        assert_eq!(panel.input().recorded(), vec![KeyEvent::down(W)]);
        assert_eq!(background.stopped(), vec![]);
        // Nor does a template that comes later speak it.
        panel
            .switch_template("again.yaml", &single(RUNNING_TEMPLATE))
            .unwrap();
        go_to(&mut panel, 1);
        assert_eq!(labels(&panel), vec!["Run", "Farm"]);
    }

    #[test]
    fn the_chosen_language_is_saved_with_every_other_setting() {
        let saved = Prefs {
            language: Some(LanguageTag::parse("es").unwrap()),
            ..prefs(SidebarSide::Right, None)
        };
        let mut panel = panel_with_config(KEYS_TEMPLATE, InMemoryConfigStore::new(saved.clone()));

        panel.set_motion(Motion::Reduced);

        assert_eq!(
            panel.config().load().unwrap(),
            Prefs {
                motion: Motion::Reduced,
                ..saved
            }
        );
    }

    /// Every kind of tap and gesture with its keys by language: `edit` sends
    /// Ctrl+A, X on a long press and C on a double tap, and in Spanish
    /// Ctrl+E, Y and D; `run` holds W, and E in Spanish; `farm` loops F every
    /// second, and G in Spanish; `zoom` repeats Q, and R in Spanish.
    const KEYS_BY_LANGUAGE_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "Notepad", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - id: edit
        position: { row: 0, col: 0 }
        keys: { en: "ctrl+a", es: "ctrl+e" }
        long_press: { keys: { en: "x", es: "y" } }
        double_tap: { keys: { en: "c", es: "d" } }
        label: { en: "Select all", es: "Seleccionar todo" }
      - { id: run, position: { row: 0, col: 1 }, hold: { en: "w", es: "e" }, label: { en: "Run", es: "Correr" } }
      - { id: farm, position: { row: 0, col: 2 }, loop: { keys: { en: "f", es: "g" }, every_ms: 1000 }, label: { en: "Farm", es: "Cosechar" } }
      - { id: zoom, position: { row: 0, col: 3 }, repeat: { keys: { en: "q", es: "r" }, every_ms: 120 }, label: { en: "Zoom", es: "Acercar" } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    const E: ScanCode = ScanCode(18);

    /// A key pressed and let go.
    fn tap_of(code: u16) -> Vec<KeyEvent> {
        vec![KeyEvent::down(ScanCode(code)), KeyEvent::up(ScanCode(code))]
    }

    /// A key pressed and let go with Ctrl down.
    fn ctrl_tap_of(code: u16) -> Vec<KeyEvent> {
        vec![
            KeyEvent::down(ScanCode(29)),
            KeyEvent::down(ScanCode(code)),
            KeyEvent::up(ScanCode(code)),
            KeyEvent::up(ScanCode(29)),
        ]
    }

    /// What the button `id` sends by `gesture`, and nothing sent before.
    fn sent_by<S: ConfigStore>(
        panel: &mut TestPanel<S>,
        id: &str,
        gesture: Gesture,
    ) -> Vec<KeyEvent> {
        let before = panel.input().recorded().len();
        let seen = panel.render().view.key;
        panel.press(id, &seen, false, gesture).unwrap();
        panel.input().recorded().split_off(before)
    }

    /// The keys one round of each loop and repeat of `background` presses, in
    /// the order they started.
    fn rounds_of(background: &RecordingBackground) -> Vec<Vec<KeyEvent>> {
        background
            .started()
            .iter()
            .map(|(_, job)| {
                let input = FakeInputSender::new();
                plinth_application::plan::send_plan(&job.plan, &input, &FakeClock::new()).unwrap();
                input.recorded()
            })
            .collect()
    }

    #[test]
    fn the_keys_follow_windows_and_the_texts_the_language_chosen() {
        let (select_all, seleccionar) = ("Select all", "Seleccionar todo");
        for (texts, windows, label, [tap, long, double]) in [
            (&["en", "es-ES"][..], "es-ES", select_all, [18, 21, 32]),
            (&["es", "en-US"], "en-US", seleccionar, [30, 45, 46]),
            (&["es-ES"], "es-ES", seleccionar, [18, 21, 32]),
            (&["en-US"], "en-US", select_all, [30, 45, 46]),
            // Windows in one the template lacks: its texts go on to the next,
            // and its keys do not.
            (&["ja", "es-ES"], "ja", seleccionar, [30, 45, 46]),
        ] {
            let mut panel = panel_with(KEYS_BY_LANGUAGE_TEMPLATE);
            panel.set_languages(languages(texts), first(&[windows]));
            assert_eq!(labels(&panel)[0], label, "{texts:?}");
            assert_eq!(
                sent_by(&mut panel, "edit", Gesture::Tap),
                ctrl_tap_of(tap),
                "{texts:?}"
            );
            assert_eq!(
                sent_by(&mut panel, "edit", Gesture::LongPress),
                tap_of(long),
                "{texts:?}"
            );
            assert_eq!(
                sent_by(&mut panel, "edit", Gesture::DoubleTap),
                tap_of(double),
                "{texts:?}"
            );
        }
    }

    #[test]
    fn a_template_as_before_takes_its_keys_from_windows_too() {
        for (texts, windows, label, key) in [
            (&["en", "es-ES"][..], "es-ES", "Select all", 18),
            (&["es", "en-US"], "en-US", "Seleccionar todo", 30),
        ] {
            let mut panel = panel_with(LANGUAGE_TEMPLATE);
            panel.set_languages(languages(texts), first(&[windows]));
            go_to(&mut panel, 1);
            assert_eq!(labels(&panel)[0], label);
            assert_eq!(
                sent_by(&mut panel, "select_all", Gesture::Tap),
                ctrl_tap_of(key),
                "{texts:?}"
            );
        }
    }

    #[test]
    fn choosing_a_language_does_not_change_what_runs_nor_its_keys() {
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel_with(KEYS_BY_LANGUAGE_TEMPLATE);
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        assert_eq!(
            sent_by(&mut panel, "run", Gesture::Tap),
            vec![KeyEvent::down(E)]
        );
        press_here(&mut panel, "farm").unwrap();
        let seen = panel.render().view.key;
        panel.press("zoom", &seen, false, Gesture::Down).unwrap();
        // G for the loop and R for the repeat.
        assert_eq!(rounds_of(&background), vec![tap_of(34), tap_of(19)]);

        for (chosen, texts, label) in [
            (Some("en"), &["en", "es-ES"][..], "Run"),
            (None, &["es-ES"], "Correr"),
            (Some("en"), &["en", "es-ES"], "Run"),
        ] {
            let chosen = chosen.map(|raw| LanguageTag::parse(raw).unwrap());
            let changed = panel.choose_language(chosen, languages(texts));
            assert!(matches!(changed, Ok(true)), "{changed:?}");
            assert_eq!(labels(&panel)[1], label);
            // Nothing was let go, sent or stopped.
            assert_eq!(panel.input().recorded(), vec![KeyEvent::down(E)]);
            assert_eq!(background.started().len(), 2);
            assert_eq!(background.stopped(), vec![]);
            assert_eq!(background.stops_of_all(), 0);
            assert_eq!(kinds_running(&panel)[1..], ["hold", "loop", "repeat"]);
        }

        // The key it held is the one it lets go, and the next is the same.
        assert_eq!(
            sent_by(&mut panel, "run", Gesture::Tap),
            vec![KeyEvent::up(E)]
        );
        assert_eq!(
            sent_by(&mut panel, "run", Gesture::Tap),
            vec![KeyEvent::down(E)]
        );
        // The loop too: stopped, and started again with G.
        press_here(&mut panel, "farm").unwrap();
        press_here(&mut panel, "farm").unwrap();
        assert_eq!(rounds_of(&background)[2..], [tap_of(34)]);
    }

    #[test]
    fn another_template_takes_the_keys_of_windows() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        panel
            .choose_language(
                Some(LanguageTag::parse("en").unwrap()),
                languages(&["en", "es-ES"]),
            )
            .unwrap();
        panel
            .switch_template("keys.yaml", &single(KEYS_BY_LANGUAGE_TEMPLATE))
            .unwrap();
        assert_eq!(labels(&panel)[0], "Select all");
        assert_eq!(sent_by(&mut panel, "edit", Gesture::Tap), ctrl_tap_of(18));
    }

    /// Three pages: `main` with a key, `apps` with only the launchers `notes`
    /// and `music`, `more` with a key; the sidebar has the lock and a button
    /// that opens the folder `tools`, whose one page goes back.
    const GONE_PAGE_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
  - id: apps
    components:
      - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
      - { id: music, position: { row: 0, col: 1 }, action: "app.launch:music", label: "Music" }
  - id: more
    components:
      - { id: run, position: { row: 0, col: 0 }, keys: "w", label: "Run" }
folders:
  - id: tools
    pages:
      - id: first
        components:
          - { id: tools_back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: tools, position: { row: 1, col: 0 }, action: "app.open_folder:tools", label: "Tools" }
"#;

    /// The key of the view on screen, its position and the pages of its
    /// deck: what the page dots show.
    fn dots<S: ConfigStore>(panel: &TestPanel<S>) -> (String, usize, usize) {
        let view = panel.render().view;
        (view.key, view.location.page_index, view.location.page_count)
    }

    #[test]
    fn the_page_dots_and_the_swipe_skip_a_gone_page() {
        let mut panel = panel_with(GONE_PAGE_TEMPLATE);
        // No launcher is shown, so `apps` has nothing and is not there.
        assert_eq!(dots(&panel), ("root/main".into(), 0, 2));
        let view = panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(view.view.key, "root/more");
        assert_eq!(view.transition, "next");
        assert_eq!(dots(&panel), ("root/more".into(), 1, 2));
        // `more` is the last page.
        let view = panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(view.view.key, "root/more");
        assert_eq!(view.transition, "none");
        let view = panel.answer_navigate(&NavIntentDto::PrevPage).unwrap();
        assert_eq!(view.view.key, "root/main");
        // Nothing can take the panel to it.
        assert!(matches!(
            panel.navigate(&NavIntentDto::GoToPage {
                page: "apps".into()
            }),
            Err(PanelError::Blocked(Refusal::NotAvailable))
        ));
        assert_eq!(dots(&panel), ("root/main".into(), 0, 2));

        // With `notes` shown, `apps` is back between them.
        assert!(panel.set_launchers(launchers_of(&[("notes", true)])));
        assert_eq!(dots(&panel), ("root/main".into(), 0, 3));
        panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(dots(&panel), ("root/apps".into(), 1, 3));
        assert_eq!(ids(&shown(&panel)["components"]), vec!["notes"]);
        // Its grid stays that of the template.
        assert_eq!(shown(&panel)["cols"], 2);
    }

    #[test]
    fn the_panel_opens_on_the_first_page_left() {
        // With no launcher shown, the first page, `apps`, is not there.
        let panel = panel_with(
            r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: apps
    components:
      - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#,
        );
        assert_eq!(dots(&panel), ("root/main".into(), 0, 1));
    }

    #[test]
    fn new_launchers_go_home_when_the_view_is_gone() {
        let mut panel = panel_with(GONE_PAGE_TEMPLATE);
        panel.set_launchers(launchers_of(&[("notes", true)]));
        go_to(&mut panel, 1);
        press_here(&mut panel, "lock").unwrap();
        assert_eq!(dots(&panel), ("root/apps".into(), 1, 3));

        assert!(panel.set_launchers(launchers_of(&[("notes", false)])));

        let after = json(panel.render());
        assert_eq!(after["view"]["key"], "root/main");
        assert_eq!(after["view"]["location"]["pageCount"], 2);
        assert_eq!(after["locked"], true);
    }

    /// [`LOCK_IN_TOOLS`], or `yaml`, locked in the folder, with `notes` shown.
    fn locked_in_tools(yaml: &str) -> TestPanel<InMemoryConfigStore> {
        let mut panel = panel_with(yaml);
        panel.set_launchers(launchers_of(&[("notes", true)]));
        press_here(&mut panel, "tools").unwrap();
        press_here(&mut panel, "lock").unwrap();
        assert!(panel.is_locked());
        panel
    }

    #[test]
    fn new_launchers_that_take_the_lock_away_unlock_the_panel() {
        let second = r#"{ id: lock2, position: { row: 1, col: 0 }, action: "app.toggle_lock", label: "Lock" }"#;
        let main = r#"label: "Map" }"#;
        let sidebar = LOCK_IN_TOOLS.replace("components: []", &format!("components: [{second}]"));
        let on_page = LOCK_IN_TOOLS.replace(main, &format!("{main}\n      - {second}"));
        for (what, yaml, stays) in [
            ("nowhere", LOCK_IN_TOOLS, false),
            ("in the sidebar", &sidebar, true),
            ("on the page it goes to", &on_page, true),
        ] {
            // On the view that goes, and on one that stays.
            for walks in [false, true] {
                let mut panel = locked_in_tools(yaml);
                if walks {
                    press_here(&mut panel, "out").unwrap();
                    let seen = panel.render().view.key;
                    panel
                        .press("notes", &seen, false, Gesture::LongPress)
                        .unwrap();
                    assert_eq!(view_key(&panel), "root/main");
                }
                // What shows the same changes nothing.
                assert!(!panel.set_launchers(launchers_of(&[("notes", true)])));
                assert!(panel.is_locked());

                assert!(panel.set_launchers(launchers_of(&[])));

                assert_eq!(view_key(&panel), "root/main", "{what}, {walks}");
                assert_eq!(panel.is_locked(), stays, "{what}, {walks}");
                assert_eq!(panel.render().locked, stays, "{what}, {walks}");
                // Back, they do not lock it.
                panel.set_launchers(launchers_of(&[("notes", true)]));
                assert_eq!(panel.is_locked(), stays, "{what}, {walks}");
            }
        }
    }

    /// The keys of another language can take away the way to the lock.
    #[test]
    fn other_keys_that_lead_nowhere_unlock_the_panel() {
        for (spanish, stays) in [(r#"keys: "x""#, false), (r#"label: "Ir""#, true)] {
            let yaml = format!(
                r#"schema_version: "1.0"
metadata: {{ game: "World of Warcraft", version: "1.0", author: "plinth" }}
pages:
  - id: main
    components:
      - {{ id: go, position: {{ row: 0, col: 0 }}, steps: [{{ keys: "m" }}, {{ action: "app.next_page" }}], disabled_when_locked: false, label: "Go", languages: {{ es: {{ {spanish} }} }} }}
  - id: more
    components:
      - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
      - {{ id: home, position: {{ row: 0, col: 1 }}, action: "app.go_to_page:main", disabled_when_locked: false, label: "Main" }}
sidebar: {{ default_side: right, components: [] }}
"#
            );
            let mut panel = panel_with(&yaml);
            go_to(&mut panel, 1);
            press_here(&mut panel, "lock").unwrap();
            press_here(&mut panel, "home").unwrap();

            assert!(panel.set_languages(languages(&["es-ES"]), first(&["es-ES"])));

            assert_eq!(view_key(&panel), "root/main");
            assert_eq!(panel.is_locked(), stays, "{spanish}");
        }
    }

    #[test]
    fn new_launchers_go_home_when_a_view_under_the_folder_is_gone() {
        let mut panel = panel_with(GONE_PAGE_TEMPLATE);
        panel.set_launchers(launchers_of(&[("notes", true)]));
        go_to(&mut panel, 1);
        press_here(&mut panel, "tools").unwrap();
        assert_eq!(panel.render().view.key, "tools/first");

        // The folder is still there, but the page it was opened over is not.
        assert!(panel.set_launchers(launchers_of(&[])));

        assert_eq!(dots(&panel), ("root/main".into(), 0, 2));
        // Going back from there is an edge, not a page that is gone.
        let view = panel.answer_navigate(&NavIntentDto::Back).unwrap();
        assert_eq!(view.view.key, "root/main");
    }

    /// A template of two pages, so its sidebar has the indicator strip, whose
    /// sidebar has `keys` keys and then a button of the launcher `x`.
    fn sidebar_with_a_launcher(keys: usize) -> String {
        let mut yaml = String::from(
            r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
  - id: more
    components:
      - { id: run, position: { row: 0, col: 0 }, keys: "w", label: "Run" }
sidebar:
  default_side: right
  components:
"#,
        );
        for row in 0..keys {
            yaml.push_str(&format!(
                "    - {{ id: s{row}, position: {{ row: {row}, col: 0 }}, keys: \"{row}\" }}\n"
            ));
        }
        yaml.push_str(&format!(
            "    - {{ id: x, position: {{ row: {keys}, col: 0 }}, action: \"app.launch:x\" }}\n"
        ));
        yaml
    }

    #[test]
    fn the_fit_is_checked_on_the_whole_template() {
        // With the strip, five buttons need the 300px of the window; four, 248px.
        let mut panel = panel_with(&sidebar_with_a_launcher(4));
        assert_eq!(
            ids(&json(panel.render())["sidebar"]),
            vec!["s0", "s1", "s2", "s3"]
        );
        let shorter = PanelSize {
            width: PANEL_SIZE.width,
            height: PANEL_SIZE.height - 1,
        };
        assert!(matches!(
            panel.set_size(shorter),
            Err(NotShown::DoesNotFit(_))
        ));
        assert_eq!(panel.size(), PANEL_SIZE);
        panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
        assert_eq!(
            panel.set_size(PANEL_SIZE).map_err(|e| e.to_string()),
            Ok(())
        );

        // Six do not fit, even with the launcher hidden.
        let six = Panel::new(
            &single(&sidebar_with_a_launcher(5)),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            small_keys(),
            PANEL_SIZE,
        );
        assert!(matches!(six, Err(NotShown::DoesNotFit(_))));
    }

    #[test]
    fn quit_press_reports_quit() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert_eq!(
            press_here(&mut panel, "quit").unwrap(),
            Outcome {
                transition: NavTransition::None,
                quit: true,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
    }

    #[test]
    fn quit_press_is_blocked_when_locked() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        press_here(&mut panel, "lock").unwrap();
        assert!(matches!(
            press_here(&mut panel, "quit"),
            Err(PanelError::Blocked(Refusal::LockEngaged))
        ));
    }

    // --- What the commands answer ---

    #[test]
    fn a_refused_call_answers_with_the_unchanged_view() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert!(!answer_here(&mut panel, "lock").unwrap().quit);

        let view = panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(view.view.location.page_index, 0);
        assert!(view.locked);

        let answer = answer_here(&mut panel, "quit").unwrap();
        assert!(!answer.quit);
        assert_eq!(answer.view.view.location.page_index, 0);
        assert!(answer.view.locked);
    }

    /// The JSON of a view, as the UI reads it.
    fn json(view: RenderView) -> serde_json::Value {
        serde_json::to_value(view).unwrap()
    }

    /// An answer's transition and the key of its view.
    fn moved(view: RenderView) -> (serde_json::Value, serde_json::Value) {
        let json = json(view);
        (json["transition"].clone(), json["view"]["key"].clone())
    }

    fn wire(transition: &str, key: &str) -> (serde_json::Value, serde_json::Value) {
        (transition.into(), key.into())
    }

    #[test]
    fn the_view_names_its_key_place_and_page() {
        let json = json(panel_with(FOLDERS_TEMPLATE).render());
        assert_eq!(json["generation"], 1);
        assert_eq!(json["view"]["key"], "root/world");
        assert_eq!(
            json["view"]["location"],
            serde_json::json!({
                "deck": "root", "pageIndex": 0, "pageCount": 3, "trail": [], "pageName": "World"
            })
        );
        let ids: Vec<&str> = json["view"]["page"]["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["volume_up", "volume_down", "open_tools"]);
        assert_eq!(json["transition"], "none");
    }

    #[test]
    fn a_navigation_answers_with_its_transition() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        let mut go = |intent: NavIntentDto| moved(panel.answer_navigate(&intent).unwrap());
        assert_eq!(go(NavIntentDto::NextPage), wire("next", "root/gear"));
        assert_eq!(go(NavIntentDto::PrevPage), wire("prev", "root/world"));
        // At the edge nothing moves.
        assert_eq!(go(NavIntentDto::PrevPage), wire("none", "root/world"));

        // Nor with the lock on.
        press_here(&mut panel, "lock").unwrap();
        let view = panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(moved(view), wire("none", "root/world"));
    }

    /// `main` opens `tools`, two pages, whose first page opens `marks`, one
    /// page. Every folder page has a way back.
    const NESTED_FOLDERS_TEMPLATE: &str = r#"
schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: open_tools, position: { row: 0, col: 0 }, action: "app.open_folder:tools", label: "Tools" }
folders:
  - id: tools
    pages:
      - id: p0
        components:
          - { id: raid_back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
          - { id: open_marks, position: { row: 0, col: 1 }, action: "app.open_folder:marks", label: "Marks" }
      - id: p1
        components:
          - { id: raid_home, position: { row: 0, col: 0 }, action: "app.home", label: "Home" }
  - id: marks
    pages:
      - id: p0
        components:
          - { id: marks_back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    #[test]
    fn a_folder_opens_moves_and_closes() {
        let mut panel = panel_with(NESTED_FOLDERS_TEMPLATE);
        let mut go = |intent: NavIntentDto| moved(panel.answer_navigate(&intent).unwrap());
        let open = |folder: &str| NavIntentDto::OpenFolder {
            folder: folder.into(),
        };

        assert_eq!(go(open("tools")), wire("push", "tools/p0"));
        assert_eq!(go(NavIntentDto::NextPage), wire("next", "tools/p1"));
        assert_eq!(go(open("marks")), wire("push", "marks/p0"));
        assert_eq!(go(NavIntentDto::Back), wire("pop", "tools/p1"));
        assert_eq!(go(NavIntentDto::PrevPage), wire("prev", "tools/p0"));
        // A swipe back on a folder's first page closes it.
        assert_eq!(go(NavIntentDto::PrevPage), wire("pop", "root/main"));
        go(open("tools"));
        assert_eq!(go(NavIntentDto::Home), wire("pop", "root/main"));
    }

    #[test]
    fn a_key_in_a_folder_answers_with_the_closed_view() {
        let marks_back = "          - { id: marks_back, position: { row: 0, col: 0 }, action: \"app.back\", label: \"Back\" }\n";
        let yaml = NESTED_FOLDERS_TEMPLATE.replace(
            marks_back,
            &format!(
                "{marks_back}{}",
                "          - { id: volume_up, position: { row: 0, col: 1 }, action: \"demo.open_map\", label: \"Map\" }\n",
            ),
        );
        assert_ne!(
            yaml, NESTED_FOLDERS_TEMPLATE,
            "the back button of `marks` moved"
        );
        let mut panel = panel_with(&yaml);
        for folder in ["tools", "marks"] {
            let intent = NavIntentDto::OpenFolder {
                folder: folder.into(),
            };
            panel.answer_navigate(&intent).unwrap();
        }

        let answer = panel
            .answer_press("volume_up", "marks/p0", false, Gesture::Tap)
            .unwrap();

        assert_eq!(
            panel.input().recorded(),
            vec![KeyEvent::down(ScanCode(50)), KeyEvent::up(ScanCode(50))]
        );
        assert!(!answer.quit);
        let mut closed = json(panel.render());
        closed["transition"] = "pop".into();
        assert_eq!(closed["view"]["key"], "tools/p0");
        assert_eq!(
            closed["view"]["location"],
            serde_json::json!({
                "deck": "tools",
                "pageIndex": 0,
                "pageCount": 2,
                "trail": [{ "id": "tools", "name": "tools" }],
                "pageName": null
            })
        );
        assert_eq!(json(answer.view), closed);
    }

    /// The location of `panel` after opening each of `folders` in turn.
    fn location_after<S: ConfigStore>(
        panel: &mut TestPanel<S>,
        folders: &[&str],
    ) -> serde_json::Value {
        for folder in folders {
            let intent = NavIntentDto::OpenFolder {
                folder: (*folder).into(),
            };
            panel.answer_navigate(&intent).unwrap();
        }
        json(panel.render())["view"]["location"].clone()
    }

    #[test]
    fn a_nested_folder_names_its_trail() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert_eq!(
            location_after(&mut panel, &["tools", "marks"]),
            serde_json::json!({
                "deck": "marks",
                "pageIndex": 0,
                "pageCount": 2,
                "trail": [{ "id": "tools", "name": "Tools" }, { "id": "marks", "name": "Marks" }],
                "pageName": "Party"
            })
        );
    }

    #[test]
    fn a_folder_without_name_shows_its_id() {
        let mut panel = panel_with(NESTED_FOLDERS_TEMPLATE);
        assert_eq!(
            location_after(&mut panel, &["tools", "marks"])["trail"],
            serde_json::json!([{ "id": "tools", "name": "tools" }, { "id": "marks", "name": "marks" }])
        );
    }

    /// The Mouse button of the templates these tests use, in row 1 of their sidebar, and the Home button of
    /// the demo's, which the page buttons replace.
    const FOLDERS_MOUSE: &str = "    - { id: mouse, position: { row: 1, col: 0 }, action: \"app.toggle_mouse_guard\", label: \"Mouse\", icon: \"lucide:mouse-pointer-ban\" }\n";
    const DEMO_HOME: &str =
        "    - { id: home, position: { row: 3, col: 0 }, action: \"app.home\", label: \"Home\" }\n";

    /// A Switch side button, which the side tests put where the Mouse button is.
    const SWITCH_SIDE: &str = "    - { id: switch_side, position: { row: 1, col: 0 }, action: \"app.switch_sidebar\", label: \"Switch side\" }\n";

    /// `yaml`, one of the templates these tests use, with a Switch side button where its Mouse button is.
    fn with_switch_side(yaml: &str) -> String {
        let with_side = yaml.replace(FOLDERS_MOUSE, SWITCH_SIDE);
        assert_ne!(with_side, yaml, "the mouse button moved");
        with_side
    }

    /// The demo with a Prev and a Next button in the sidebar, in rows 1 and 3, where its Mouse
    /// and Home are: its sidebar holds five buttons at most (`sidebar height`), and Back stays,
    /// the way out of its folders.
    fn page_buttons_template() -> String {
        let yaml = FOLDERS_TEMPLATE.replace(
            FOLDERS_MOUSE,
            "    - { id: prev_page, position: { row: 1, col: 0 }, action: \"app.prev_page\", label: \"Prev\" }\n",
        );
        assert_ne!(yaml, FOLDERS_TEMPLATE, "the demo's mouse button moved");
        let with_next = yaml.replace(
            DEMO_HOME,
            "    - { id: next_page, position: { row: 3, col: 0 }, action: \"app.next_page\", label: \"Next\" }\n",
        );
        assert_ne!(with_next, yaml, "the demo's home button moved");
        with_next
    }

    #[test]
    fn a_page_button_answers_with_its_transition() {
        let mut panel = panel_with(&page_buttons_template());
        let answer = panel
            .answer_press("next_page", "root/world", false, Gesture::Tap)
            .unwrap();
        assert_eq!(moved(answer.view), wire("next", "root/gear"));
        let answer = panel
            .answer_press("prev_page", "root/gear", false, Gesture::Tap)
            .unwrap();
        assert_eq!(moved(answer.view), wire("prev", "root/world"));
    }

    #[test]
    fn a_button_tells_whether_it_blocks_other_presses() {
        let yaml = FOLDERS_TEMPLATE.replace(
            FOLDERS_MOUSE,
            "    - { id: a, position: { row: 1, col: 0 }, keys: \"1\", label: \"A\" }\n",
        );
        assert_ne!(yaml, FOLDERS_TEMPLATE, "the demo's mouse button moved");
        let both = yaml.replace(
            DEMO_HOME,
            "    - { id: b, position: { row: 3, col: 0 }, keys: \"2\", label: \"B\", block_other_presses: false }\n",
        );
        assert_ne!(both, yaml, "the demo's home button moved");
        let panel = panel_with(&both);
        assert!(panel.blocks_other_presses("a"));
        assert!(!panel.blocks_other_presses("b"));
        assert!(!panel.blocks_other_presses("nope"));
    }

    /// Whether the key `id` of the view on screen or of the sidebar is
    /// available, as the answer says.
    fn enabled(panel: &TestPanel<InMemoryConfigStore>, id: &str) -> bool {
        let json = json(panel.render());
        let keys = json["view"]["page"]["components"].as_array().unwrap();
        let sidebar = json["sidebar"].as_array().unwrap();
        let key = keys
            .iter()
            .chain(sidebar)
            .find(|c| c["id"] == id)
            .unwrap_or_else(|| panic!("no key {id}"));
        key["enabled"]
            .as_bool()
            .expect("`enabled` is always present")
    }

    #[test]
    fn the_view_says_which_keys_are_available() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        for id in ["volume_up", "volume_down", "lock", "mouse", "quit"] {
            assert!(enabled(&panel, id), "{id} at the start");
        }

        press_here(&mut panel, "lock").unwrap();
        assert!(!enabled(&panel, "quit"), "quit with the lock on");
        for id in ["lock", "mouse", "volume_up"] {
            assert!(enabled(&panel, id), "{id} with the lock on");
        }

        let mut panel = panel_with(&page_buttons_template());
        assert_eq!(panel.render().view.key, "root/world");
        assert!(!enabled(&panel, "prev_page"), "prev_page on the first page");
        assert!(enabled(&panel, "next_page"), "next_page on the first page");
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(panel.render().view.key, "root/progress");
        assert!(!enabled(&panel, "next_page"), "next_page on the last page");
    }

    #[test]
    fn a_press_is_checked_against_the_view_it_was_seen_on() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        panel.navigate(&NavIntentDto::NextPage).unwrap();

        // `volume_up` was on the view the press was seen on, not on this one.
        let result = panel.press("volume_up", "root/world", false, Gesture::Tap);
        assert!(
            matches!(result, Err(PanelError::Blocked(Refusal::StaleView))),
            "{result:?}"
        );
        assert!(panel.input().recorded().is_empty());

        // Seen on the view on screen, which does not have it.
        let result = panel.press("volume_up", "root/gear", false, Gesture::Tap);
        assert!(
            matches!(result, Err(PanelError::Blocked(Refusal::NotVisible))),
            "{result:?}"
        );
        assert!(panel.input().recorded().is_empty());

        // The sidebar goes stale too.
        let result = panel.press("lock", "root/world", false, Gesture::Tap);
        assert!(
            matches!(result, Err(PanelError::Blocked(Refusal::StaleView))),
            "{result:?}"
        );
        assert_eq!(json(panel.render())["locked"], false);

        panel
            .press("browser", "root/gear", false, Gesture::Tap)
            .unwrap();
        assert!(!panel.input().recorded().is_empty());

        let result = panel.press("browser", "nonsense", false, Gesture::Tap);
        assert!(matches!(result, Err(PanelError::BadView(_))), "{result:?}");
    }

    /// A panel of `template` whose keys, waits and restores of the pointer
    /// all go to `timeline`.
    fn timeline_panel(
        template: &str,
        timeline: &Timeline,
    ) -> Panel<Timeline, StaticKeybindProvider, Timeline, InMemoryConfigStore> {
        let mut panel = Panel::new(
            &single(template),
            StaticKeybindProvider::demo(),
            timeline.clone(),
            timeline.clone(),
            small_keys(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        panel.set_cursor_keeper(Arc::new(timeline.clone()));
        panel
    }

    /// What the demo's Volume up sends: a tap of M.
    fn world_map_keys() -> Entry {
        Entry::Emit(vec![
            KeyEvent::down(ScanCode(50)),
            KeyEvent::up(ScanCode(50)),
        ])
    }

    #[test]
    fn a_touch_press_restores_the_cursor_before_the_keys() {
        let timeline = Timeline::new();
        let mut panel = timeline_panel(FOLDERS_TEMPLATE, &timeline);
        panel
            .answer_press("volume_up", "root/world", true, Gesture::Tap)
            .unwrap();
        assert_eq!(
            timeline.entries(),
            vec![Entry::RestoreCursor, world_map_keys()]
        );
    }

    #[test]
    fn a_mouse_press_never_restores_the_cursor() {
        let timeline = Timeline::new();
        let mut panel = timeline_panel(FOLDERS_TEMPLATE, &timeline);
        panel
            .answer_press("volume_up", "root/world", false, Gesture::Tap)
            .unwrap();
        assert_eq!(timeline.entries(), vec![world_map_keys()]);
    }

    #[test]
    fn a_refused_touch_press_still_restores() {
        // The demo with a button to the page `gear` in the sidebar, where
        // its Home is.
        let yaml = FOLDERS_TEMPLATE.replace(
            DEMO_HOME,
            "    - { id: go_gear, position: { row: 3, col: 0 }, action: \"app.go_to_page:gear\", label: \"Gear\" }\n",
        );
        assert_ne!(yaml, FOLDERS_TEMPLATE, "the demo's home button moved");
        let timeline = Timeline::new();
        let mut panel = timeline_panel(&yaml, &timeline);
        panel
            .answer_press("lock", "root/world", false, Gesture::Tap)
            .unwrap();
        timeline.clear();

        let answer = panel
            .answer_press("go_gear", "root/world", true, Gesture::Tap)
            .unwrap();

        // The lock refused it, but the finger moved the pointer all the same.
        assert_eq!(answer.view.view.key, "root/world");
        assert_eq!(timeline.entries(), vec![Entry::RestoreCursor]);
    }

    #[test]
    fn every_intent_reads_from_its_dto() {
        let intents = [
            NavIntent::NextPage,
            NavIntent::PrevPage,
            NavIntent::GoToPage(PageId::declared("p2").unwrap()),
            NavIntent::OpenFolder(FolderId::new("tools").unwrap()),
            NavIntent::Back,
            NavIntent::Home,
        ];
        for intent in intents {
            // A new intent does not compile here until it has its form.
            let form = match &intent {
                NavIntent::NextPage => serde_json::json!({ "kind": "nextPage" }),
                NavIntent::PrevPage => serde_json::json!({ "kind": "prevPage" }),
                NavIntent::GoToPage(_) => serde_json::json!({ "kind": "goToPage", "page": "p2" }),
                NavIntent::OpenFolder(_) => {
                    serde_json::json!({ "kind": "openFolder", "folder": "tools" })
                }
                NavIntent::Back => serde_json::json!({ "kind": "back" }),
                NavIntent::Home => serde_json::json!({ "kind": "home" }),
            };
            let dto: NavIntentDto = serde_json::from_value(form.clone()).unwrap();
            assert_eq!(dto.to_intent().unwrap(), intent, "{form}");
        }

        for form in [
            serde_json::json!({ "kind": "zoom" }),
            serde_json::json!({ "kind": "goToPage" }),
        ] {
            let read = serde_json::from_value::<NavIntentDto>(form.clone());
            assert!(read.is_err(), "{form}: {read:?}");
        }

        let bad = NavIntentDto::GoToPage {
            page: "Bad Id".into(),
        };
        let result = bad.to_intent();
        assert!(matches!(result, Err(PanelError::BadView(_))), "{result:?}");
    }

    #[test]
    fn every_transition_has_its_wire_name() {
        let transitions = [
            NavTransition::None,
            NavTransition::Next,
            NavTransition::Prev,
            NavTransition::Push,
            NavTransition::Pop,
            NavTransition::Replace,
        ];
        for (i, transition) in transitions.into_iter().enumerate() {
            // A new transition does not compile here until it has its place.
            let place = match transition {
                NavTransition::None => 0,
                NavTransition::Next => 1,
                NavTransition::Prev => 2,
                NavTransition::Push => 3,
                NavTransition::Pop => 4,
                NavTransition::Replace => 5,
            };
            assert_eq!(place, i, "{transition:?}");
        }
        assert_eq!(
            transitions.map(transition_name),
            ["none", "next", "prev", "push", "pop", "replace"]
        );
    }

    #[test]
    fn a_new_template_is_a_new_generation() {
        let mut panel = panel_with(KEYS_TEMPLATE).named(Some("first-keys.yaml".into()));
        panel.navigate(&NavIntentDto::NextPage).unwrap();

        panel
            .switch_template("folders.yaml", &single(FOLDERS_TEMPLATE))
            .unwrap();
        let switched = json(panel.render());
        assert_eq!(switched["generation"], 2);
        assert_eq!(switched["view"]["key"], "root/world");
        assert_eq!(switched["transition"], "none");

        // The same template for a display is not a new one.
        panel
            .show_for_display(PANEL_SIZE, Some("folders.yaml"), &single(FOLDERS_TEMPLATE))
            .unwrap();
        assert_eq!(json(panel.render())["generation"], 2);
    }

    #[test]
    fn quit_answers_quit() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert!(answer_here(&mut panel, "quit").unwrap().quit);
    }

    #[test]
    fn an_action_error_is_no_answer() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert!(matches!(
            answer_here(&mut panel, "nope"),
            Err(PanelError::Action(_))
        ));
    }
    // --- The default-keys template (literal keys) ---

    #[test]
    fn default_keys_template_has_three_pages() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        assert_eq!(panel.render().view.location.page_count, 3);
        let mut sizes = vec![panel.render().view.page.components.len()];
        for _ in 1..3 {
            go_to(&mut panel, 1);
            sizes.push(panel.render().view.page.components.len());
        }
        assert_eq!(sizes, vec![6, 6, 3]);
        assert_eq!(shown(&panel)["components"][2]["id"], "two_keys");
    }

    #[test]
    fn pressing_two_keys_emits_c_then_b() {
        // `two_keys` is on page 2: go there first. Navigating sends nothing.
        let mut panel = panel_with(KEYS_TEMPLATE);
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        press_here(&mut panel, "two_keys").unwrap();
        assert_eq!(
            panel.input().recorded(),
            vec![
                KeyEvent::down(ScanCode(46)),
                KeyEvent::up(ScanCode(46)),
                KeyEvent::down(ScanCode(48)),
                KeyEvent::up(ScanCode(48)),
            ]
        );
        assert_eq!(
            panel.clock().recorded_sleeps(),
            vec![std::time::Duration::from_millis(30)]
        );
    }

    #[test]
    fn a_press_on_another_page_is_blocked_and_sends_nothing() {
        // A tap on the page leaving the screen during the page transition.
        let mut panel = panel_with(KEYS_TEMPLATE);
        let result = press_here(&mut panel, "two_keys");
        assert!(
            matches!(result, Err(PanelError::Blocked(Refusal::NotVisible))),
            "{result:?}"
        );

        let answer = answer_here(&mut panel, "two_keys").unwrap();
        assert!(!answer.quit);
        assert_eq!(answer.view.view.location.page_index, 0);
        assert!(panel.input().recorded().is_empty());
        assert!(panel.clock().recorded_sleeps().is_empty());
    }

    #[test]
    fn pressing_bar_page_2_sends_shift_2() {
        // `bar_page_2` is on page 2: go there first. Navigating sends nothing.
        let mut panel = panel_with(KEYS_TEMPLATE);
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        press_here(&mut panel, "bar_page_2").unwrap();
        assert_eq!(
            panel.input().recorded(),
            vec![
                KeyEvent::down(ScanCode(42)),
                KeyEvent::down(ScanCode(3)),
                KeyEvent::up(ScanCode(3)),
                KeyEvent::up(ScanCode(42)),
            ]
        );
    }

    #[test]
    fn render_carries_grid_positions() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        let view = panel.render();
        let page = |view: RenderView| (view.view.page.rows, view.view.page.cols);
        let mut sizes = vec![page(panel.render())];
        for _ in 1..3 {
            go_to(&mut panel, 1);
            sizes.push(page(panel.render()));
        }
        assert_eq!(sizes, vec![(2, 3), (2, 3), (1, 3)]);
        let cells: Vec<(&str, u16, u16)> = view
            .view
            .page
            .components
            .iter()
            .map(|c| (c.id.as_str(), c.row, c.col))
            .collect();
        assert_eq!(
            cells,
            vec![
                ("action_1", 0, 0),
                ("action_2", 0, 1),
                ("action_3", 0, 2),
                ("action_4", 1, 0),
                ("action_5", 1, 1),
                ("action_6", 1, 2),
            ]
        );
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["view"]["page"]["rows"], 2);
        assert_eq!(json["view"]["page"]["components"][4]["col"], 1);
    }

    #[test]
    fn render_carries_spans() {
        // A 2×1 button over rows 0–1 of column 0, and two of one cell.
        let yaml = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\npages:\n  - id: main\n    components:\n      - { id: tall, position: { row: 0, col: 0, row_span: 2 }, keys: \"m\" }\n      - { id: wide, position: { row: 0, col: 1, col_span: 3 }, keys: \"m\" }\n      - { id: one, position: { row: 1, col: 1 }, keys: \"m\" }\nsidebar:\n  default_side: right\n  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\" }\n";
        let view = panel_with(yaml).render();
        let page = &view.view.page;
        assert_eq!((page.rows, page.cols), (2, 4));
        let spans: Vec<(&str, u16, u16)> = page
            .components
            .iter()
            .map(|c| (c.id.as_str(), c.row_span, c.col_span))
            .collect();
        assert_eq!(spans, vec![("tall", 2, 1), ("wide", 1, 3), ("one", 1, 1)]);
        assert_eq!((view.sidebar[0].row_span, view.sidebar[0].col_span), (1, 1));

        // A span of 1 is left out of the JSON, as the UI reads it.
        let json = serde_json::to_value(&view).unwrap();
        let components = &json["view"]["page"]["components"];
        assert_eq!(components[0]["rowSpan"], 2);
        assert!(components[0].get("colSpan").is_none());
        assert!(components[1].get("rowSpan").is_none());
        assert_eq!(components[1]["colSpan"], 3);
        for button in [&components[2], &json["sidebar"][0]] {
            assert!(button.get("rowSpan").is_none(), "{button}");
            assert!(button.get("colSpan").is_none(), "{button}");
        }
    }

    #[test]
    fn keys_component_renders_as_keys() {
        let view = panel_with(KEYS_TEMPLATE).render();
        let first = &view.view.page.components[0];
        assert_eq!(first.id, "action_1");
        assert_eq!(first.action_kind, "keys");
        assert_eq!(first.app_action, None);
    }
    #[test]
    fn steps_component_renders_as_steps() {
        let yaml = concat!(
            "schema_version: \"1\"\n",
            "metadata: { game: WoW, version: \"1\", author: dev }\n",
            "pages:\n",
            "  - id: main\n",
            "    components:\n",
            "      - id: combo\n",
            "        position: { row: 0, col: 0 }\n",
            "        steps: [{ keys: \"m\" }, { wait_ms: 100 }, { keys: \"b\" }]\n",
            "sidebar: { default_side: right, components: [] }\n",
        );
        let view = panel_with(yaml).render();
        let combo = &view.view.page.components[0];
        assert_eq!(combo.action_kind, "steps");
        assert_eq!(combo.app_action, None);
        assert!(combo.enabled);
    }

    // --- Switching templates and remembering the chosen one ---

    fn prefs(side: SidebarSide, last: Option<&str>) -> Prefs {
        Prefs {
            sidebar_side: side,
            last_template: last.map(str::to_string),
            display: DisplayPrefs::default(),
            key_size: KeySize::Small,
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

    #[test]
    fn switch_template_resets_page_and_lock_and_keeps_the_side() {
        let mut panel = panel_with(&with_switch_side(KEYS_TEMPLATE));
        press_here(&mut panel, "switch_side").unwrap();
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        press_here(&mut panel, "lock").unwrap();

        panel
            .switch_template("folders.yaml", &single(FOLDERS_TEMPLATE))
            .unwrap();

        let view = panel.render();
        assert_eq!(view.view.location.page_index, 0);
        assert!(!view.locked);
        assert_eq!(view.sidebar_side, "left");
        assert_eq!(view.view.page.components[0].action_kind, "keys");
        assert_eq!(panel.template_name(), Some("folders.yaml"));
    }

    #[test]
    fn switch_template_saves_last_template() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        panel
            .switch_template("folders.yaml", &single(FOLDERS_TEMPLATE))
            .unwrap();
        assert_eq!(
            panel.config().load().unwrap(),
            prefs(SidebarSide::Right, Some("folders.yaml"))
        );
    }

    #[test]
    fn switch_to_an_invalid_template_keeps_the_current_one() {
        let mut panel = panel_with(KEYS_TEMPLATE).named(Some("first-keys.yaml".into()));
        panel.navigate(&NavIntentDto::NextPage).unwrap();

        let result = panel.switch_template("broken.yaml", &single("pages: nope"));

        assert!(matches!(result, Err(NotShown::DidNotLoad(_))));
        assert_eq!(panel.template_name(), Some("first-keys.yaml"));
        assert_eq!(panel.render().view.location.page_index, 1);
        assert_eq!(panel.config().load().unwrap().last_template, None);
    }

    #[test]
    fn switching_side_keeps_the_chosen_template() {
        let config = InMemoryConfigStore::new(prefs(SidebarSide::Right, Some("mine.yaml")));
        let mut panel = panel_with_config(&with_switch_side(KEYS_TEMPLATE), config)
            .named(Some("first-keys.yaml".into()));
        press_here(&mut panel, "switch_side").unwrap();
        assert_eq!(
            panel.config().load().unwrap(),
            prefs(SidebarSide::Left, Some("mine.yaml"))
        );
    }

    fn display2_full_screen() -> DisplayPrefs {
        DisplayPrefs {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
        }
    }

    #[test]
    fn set_display_is_saved_with_the_other_prefs() {
        let config = InMemoryConfigStore::new(prefs(SidebarSide::Left, Some("mine.yaml")));
        let mut panel = panel_with_config(KEYS_TEMPLATE, config);

        panel.set_display(display2_full_screen());

        assert_eq!(panel.display(), &display2_full_screen());
        assert_eq!(
            panel.config().load().unwrap(),
            Prefs {
                sidebar_side: SidebarSide::Left,
                last_template: Some("mine.yaml".into()),
                display: display2_full_screen(),
                key_size: KeySize::Small,
                layout: Layout::default(),
                motion: Motion::default(),
                moving_pictures: MovingPictures::default(),
                keep_mouse_off: true,
                keep_windows_off: true,
                panel_on_screen: true,
                upright_bar: plinth_application::UprightBar::default(),
                language: None,
            }
        );
    }

    #[test]
    fn the_saved_display_is_loaded_at_start() {
        let config = InMemoryConfigStore::new(Prefs {
            display: display2_full_screen(),
            ..prefs(SidebarSide::Right, None)
        });
        let panel = panel_with_config(KEYS_TEMPLATE, config);
        assert_eq!(panel.display(), &display2_full_screen());
    }

    #[test]
    fn the_saved_motion_is_loaded_at_start() {
        let config = InMemoryConfigStore::new(Prefs {
            motion: Motion::Reduced,
            ..prefs(SidebarSide::Right, None)
        });
        let mut panel = panel_with_config(KEYS_TEMPLATE, config);
        assert_eq!(panel.motion(), Motion::Reduced);
        assert_eq!(panel.render().motion, "reduced");

        // Saving another preference keeps the choice instead of the default.
        panel.set_display(display2_full_screen());
        assert_eq!(panel.config().load().unwrap().motion, Motion::Reduced);
    }

    #[test]
    fn switching_side_keeps_the_display_prefs() {
        let mut panel = panel_with(&with_switch_side(KEYS_TEMPLATE));
        panel.set_display(display2_full_screen());

        press_here(&mut panel, "switch_side").unwrap();

        let saved = panel.config().load().unwrap();
        assert_eq!(saved.sidebar_side, SidebarSide::Left);
        assert_eq!(saved.display, display2_full_screen());
    }

    #[test]
    fn a_failed_save_does_not_undo_the_switch() {
        let mut panel = panel_with_config(KEYS_TEMPLATE, FailingConfigStore);
        assert!(panel
            .switch_template("folders.yaml", &single(FOLDERS_TEMPLATE))
            .is_ok());
        assert_eq!(panel.template_name(), Some("folders.yaml"));
    }
    #[test]
    fn render_view_carries_the_effects() {
        let effects = |panel: &TestPanel<InMemoryConfigStore>| {
            serde_json::to_value(panel.render()).unwrap()["effects"].clone()
        };
        // Every template shows a long press coming with the fill, a held
        // key with the glow and a loop with the pulse.
        assert_eq!(
            effects(&panel_with(ONE_BUTTON_TEMPLATE)),
            serde_json::json!({ "pageTransition": "slide", "press": "lighten", "longPress": "fill", "hold": "glow", "loop": "pulse" })
        );
        for (block, json) in [
            (
                "page_transition: fade, press: sink",
                serde_json::json!({ "pageTransition": "fade", "press": "sink", "longPress": "fill", "hold": "glow", "loop": "pulse" }),
            ),
            (
                "page_transition: none, press: none",
                serde_json::json!({ "pageTransition": "none", "press": "none", "longPress": "fill", "hold": "glow", "loop": "pulse" }),
            ),
            (
                "long_press: pulse",
                serde_json::json!({ "pageTransition": "slide", "press": "lighten", "longPress": "pulse", "hold": "glow", "loop": "pulse" }),
            ),
            (
                "press: sink, long_press: none",
                serde_json::json!({ "pageTransition": "slide", "press": "sink", "longPress": "none", "hold": "glow", "loop": "pulse" }),
            ),
            (
                "hold: none",
                serde_json::json!({ "pageTransition": "slide", "press": "lighten", "longPress": "fill", "hold": "none", "loop": "pulse" }),
            ),
            (
                "loop: glow",
                serde_json::json!({ "pageTransition": "slide", "press": "lighten", "longPress": "fill", "hold": "glow", "loop": "glow" }),
            ),
            (
                "hold: none, loop: none",
                serde_json::json!({ "pageTransition": "slide", "press": "lighten", "longPress": "fill", "hold": "none", "loop": "none" }),
            ),
        ] {
            let yaml = format!("{ONE_BUTTON_TEMPLATE}effects: {{ {block} }}\n");
            assert_eq!(effects(&panel_with(&yaml)), json, "{block}");
        }
    }

    /// The phase 1 template with `browser`, a key of B whose long press goes
    /// to the next page, a second page and a lock.
    fn with_a_long_press() -> TestPanel<InMemoryConfigStore> {
        panel_with(&ONE_BUTTON_TEMPLATE.replace(
            "    components:\n",
            "    components:\n      - { id: browser, position: { row: 0, col: 1 }, keys: \"b\", label: \"Browser\", long_press: { action: \"app.next_page\" } }\n",
        ).replace(
            "sidebar:",
            "  - id: more\n    components:\n      - { id: back, position: { row: 0, col: 0 }, action: \"app.prev_page\", label: \"Back\" }\nsidebar:",
        ).replace(
            "  components: []",
            "  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\", label: \"Lock\" }",
        ))
    }

    #[test]
    fn render_view_carries_the_gestures() {
        let mut panel = with_a_long_press();
        let json = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(
            json["gestures"],
            serde_json::json!({ "longPressMs": 400, "doubleTapMs": 300 })
        );
        // `browser` first, as the template lists it. Only a button with a long
        // press says so.
        let page = &json["view"]["page"]["components"];
        assert_eq!(page[0]["longPress"], serde_json::json!({ "enabled": true }));
        assert_eq!(page[1].get("longPress"), None, "{page}");
        // The lock stops the page change of the long press, not the key of the tap.
        press_here(&mut panel, "lock").unwrap();
        let page = &shown(&panel)["components"];
        assert_eq!(
            page[0]["longPress"],
            serde_json::json!({ "enabled": false })
        );
        assert_eq!(page[0]["enabled"], true);
    }

    #[test]
    fn render_view_carries_the_double_tap() {
        let mut panel = panel_with(&ONE_BUTTON_TEMPLATE.replace(
            "    components:\n",
            "    components:\n      - { id: browser, position: { row: 0, col: 1 }, keys: \"b\", label: \"Browser\", double_tap: { action: \"app.next_page\" } }\n",
        ).replace(
            "sidebar:",
            "  - id: more\n    components:\n      - { id: back, position: { row: 0, col: 0 }, action: \"app.prev_page\", label: \"Back\" }\nsidebar:",
        ).replace(
            "  components: []",
            "  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\", label: \"Lock\" }",
        ));
        let json = serde_json::to_value(panel.render()).unwrap();
        // Only a button with a double tap says so, and only that gesture.
        let page = &json["view"]["page"]["components"];
        assert_eq!(page[0]["doubleTap"], serde_json::json!({ "enabled": true }));
        assert_eq!(page[0].get("longPress"), None, "{page}");
        assert_eq!(page[1].get("doubleTap"), None, "{page}");
        // The lock stops the page change of the double tap, not the key of the tap.
        press_here(&mut panel, "lock").unwrap();
        let page = &shown(&panel)["components"];
        assert_eq!(
            page[0]["doubleTap"],
            serde_json::json!({ "enabled": false })
        );
        assert_eq!(page[0]["enabled"], true);
        // And it fires its own action: the next page, with no key sent.
        press_here(&mut panel, "lock").unwrap();
        let seen = panel.render().view.key;
        let answer = panel
            .answer_press("browser", &seen, false, Gesture::DoubleTap)
            .unwrap();
        assert_eq!(answer.view.transition, "next");
        assert!(panel.input().recorded().is_empty());
    }

    #[test]
    fn render_view_carries_the_template_gesture_times() {
        let yaml = format!(
            "{ONE_BUTTON_TEMPLATE}gestures: {{ long_press_ms: 800, double_tap_ms: 200 }}\n"
        );
        let json = serde_json::to_value(panel_with(&yaml).render()).unwrap();
        assert_eq!(
            json["gestures"],
            serde_json::json!({ "longPressMs": 800, "doubleTapMs": 200 })
        );
    }

    #[test]
    fn a_long_press_answers_with_its_own_action() {
        let mut panel = with_a_long_press();
        let seen = panel.render().view.key;
        let answer = panel
            .answer_press("browser", &seen, false, Gesture::LongPress)
            .unwrap();
        assert_eq!(answer.view.transition, "next");
        assert!(panel.input().recorded().is_empty());
        // A gesture the button lacks answers with the view, unchanged.
        let seen = panel.render().view.key;
        let answer = panel
            .answer_press("back", &seen, false, Gesture::LongPress)
            .unwrap();
        assert_eq!(answer.view.transition, "none");
        assert_eq!(answer.view.view.key, seen);
    }

    #[test]
    fn the_press_command_reads_its_gesture() {
        let read = |text: &str| serde_json::from_str::<GestureDto>(text).map(Gesture::from);
        assert_eq!(read("\"longPress\"").unwrap(), Gesture::LongPress);
        assert_eq!(read("\"doubleTap\"").unwrap(), Gesture::DoubleTap);
        assert_eq!(read("\"down\"").unwrap(), Gesture::Down);
        // A tap is a press without a gesture.
        assert!(read("\"tap\"").is_err());
    }

    // --- The theme, against the values the UI tests use ---

    /// The default theme the UI tests, stories and fake backend use, as
    /// `tests/generated.rs` writes it: its variables under `vars`.
    const DEFAULT_THEME_FIXTURE: &str =
        include_str!("../../../ui/src/testing/fixtures/themes/default.json");

    /// The variables of [`DEFAULT_THEME_FIXTURE`].
    fn default_theme_vars() -> serde_json::Value {
        fixture(DEFAULT_THEME_FIXTURE)["vars"].clone()
    }

    /// The theme of a template that overrides `color.button.background.rest`.
    const SLICE_THEME_FIXTURE: &str =
        include_str!("../../../ui/src/testing/fixtures/slice-theme.json");

    fn theme_json(panel: &TestPanel<InMemoryConfigStore>) -> serde_json::Value {
        serde_json::to_value(panel.render()).unwrap()["theme"].clone()
    }

    fn fixture(src: &str) -> serde_json::Value {
        serde_json::from_str(src).unwrap()
    }

    /// `actual` against the UI fixture `name`, embedded as `embedded`. With
    /// `PLINTH_UPDATE_FIXTURES=1` the file is rewritten with `actual`
    /// instead; any other run compares and never writes.
    fn assert_ui_fixture(name: &str, embedded: &str, actual: serde_json::Value) {
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../ui/src/testing/fixtures")
                .join(name);
            let text = serde_json::to_string_pretty(&actual).unwrap();
            std::fs::write(path, format!("{text}\n")).unwrap();
            return;
        }
        assert_eq!(actual, fixture(embedded), "{name}");
    }

    #[test]
    fn render_view_carries_the_default_theme_as_the_ui_fixture() {
        assert_eq!(theme_json(&panel_with(KEYS_TEMPLATE)), default_theme_vars());
    }

    #[test]
    fn theme_fixtures_resolve_every_token() {
        let default = default_theme_vars();
        let slice = fixture(SLICE_THEME_FIXTURE);
        let (default, slice) = (default.as_object().unwrap(), slice.as_object().unwrap());
        let catalog = plinth_infra::design_tokens::embedded_catalog().unwrap();
        // Every token of the catalog, and nothing else.
        let mut every_token: Vec<String> = catalog
            .specs()
            .iter()
            .map(|spec| plinth_application::theme_css::css_variable(&spec.path))
            .collect();
        every_token.sort();
        assert_eq!(default.keys().cloned().collect::<Vec<_>>(), every_token);
        // The slice theme is the default with one override, and nothing else.
        let mut expected = default.clone();
        expected.insert(
            "--plinth-color-button-background-rest".into(),
            "#1e1e2e".into(),
        );
        assert_eq!(slice, &expected);
    }

    #[test]
    fn themed_template_renders_the_ui_slice_fixture() {
        let themed =
            format!("{ONE_BUTTON_TEMPLATE}theme:\n  color.button.background.rest: \"#1e1e2e\"\n");
        assert_ui_fixture(
            "slice-theme.json",
            SLICE_THEME_FIXTURE,
            theme_json(&panel_with(&themed)),
        );
    }

    #[test]
    fn render_view_carries_the_page_transition_in_ms() {
        let json = |panel: &TestPanel<InMemoryConfigStore>| {
            serde_json::to_value(panel.render()).unwrap()["pageTransitionMs"].clone()
        };
        assert_eq!(json(&panel_with(ONE_BUTTON_TEMPLATE)), 200);
        let themed =
            format!("{ONE_BUTTON_TEMPLATE}theme:\n  motion.page-transition.duration: \"150ms\"\n");
        assert_eq!(json(&panel_with(&themed)), 150);
    }

    // --- Fitting the panel window ---

    /// The values the UI tests use for the largest theme that still fits.
    const MAX_THEME_FIXTURE: &str = include_str!("../../../ui/src/testing/fixtures/max-theme.json");

    /// Every size and space token at its maximum, as a template `theme` block.
    const MAX_THEME_BLOCK: &str = "theme:
  size.button.min: \"96px\"
  size.page.gap: \"16px\"
  size.panel.padding: \"24px\"
  size.page.padding: \"24px\"
  size.sidebar.width: \"240px\"
  size.sidebar.gap: \"16px\"
  size.sidebar.padding: \"24px\"
  size.button.border-width: \"4px\"
  size.button.radius: \"48px\"
  size.button.halo: \"24px\"
  size.button.backdrop-blur: \"24px\"
  font.label.size: \"48px\"
  font.label.weight: 900
  font.label.line-height: 1.6
  font.sublabel.size: \"24px\"
  motion.page-transition.duration: \"400ms\"
  motion.press-feedback.duration: \"200ms\"
";

    /// The default-keys template with six sidebar buttons: 2·8 + 24 +
    /// 6·(44 + 8) = 352px, taller than the panel.
    fn too_tall_template() -> String {
        let extra: String = (3..6)
            .map(|row| {
                format!(
                    "    - {{ id: extra_{row}, position: {{ row: {row}, col: 0 }}, action: \"app.next_page\", label: \"Extra\" }}\n"
                )
            })
            .collect();
        format!("{KEYS_TEMPLATE}{extra}")
    }

    #[test]
    fn panel_new_rejects_a_template_that_does_not_fit() {
        let result = Panel::new(
            &single(&too_tall_template()),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            small_keys(),
            PANEL_SIZE,
        );
        match result {
            Err(NotShown::DoesNotFit(error)) => assert_eq!(
                error.to_string(),
                "the theme does not fit the panel: sidebar height needs 352px but only 300px are available"
            ),
            Err(other) => panic!("expected a template error, got {other}"),
            Ok(_) => panic!("a template that does not fit must not open"),
        }
    }

    #[test]
    fn switch_to_a_template_that_does_not_fit_keeps_the_current_one() {
        let mut panel = panel_with(KEYS_TEMPLATE).named(Some("first-keys.yaml".into()));
        panel.navigate(&NavIntentDto::NextPage).unwrap();

        let result = panel.switch_template("tall.yaml", &single(&too_tall_template()));

        match result {
            Err(NotShown::DoesNotFit(error)) => assert_eq!(
                error.to_string(),
                "the theme does not fit the panel: sidebar height needs 352px but only 300px are available"
            ),
            other => panic!("expected a template error, got {other:?}"),
        }
        assert_eq!(panel.template_name(), Some("first-keys.yaml"));
        assert_eq!(panel.render().view.location.page_index, 1);
        assert_eq!(panel.render().sidebar.len(), 3);
        assert_eq!(panel.config().load().unwrap().last_template, None);
    }

    const SMALL_DISPLAY: PanelSize = PanelSize {
        width: 853,
        height: 480,
    };

    const LARGE_DISPLAY: PanelSize = PanelSize {
        width: 1706,
        height: 960,
    };

    fn template_error(result: Result<(), NotShown>) -> String {
        match result {
            Err(NotShown::DoesNotFit(error)) => error.to_string(),
            other => panic!("expected a template error, got {other:?}"),
        }
    }

    #[test]
    fn panel_new_checks_the_template_against_its_size() {
        let result = Panel::new(
            &single(&ten_columns_template()),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            small_keys(),
            SMALL_DISPLAY,
        );
        let message = template_error(result.map(|_| ()));
        assert!(message.contains("page grid width"), "{message}");
    }

    #[test]
    fn switching_checks_against_the_current_size() {
        let mut panel = panel_with(KEYS_TEMPLATE).named(Some("first-keys.yaml".into()));
        panel.set_size(SMALL_DISPLAY).unwrap();

        let message =
            template_error(panel.switch_template("ten.yaml", &single(&ten_columns_template())));

        assert!(message.contains("page grid width"), "{message}");
        assert_eq!(panel.template_name(), Some("first-keys.yaml"));
        assert_eq!(panel.render().view.page.cols, 3);
    }

    #[test]
    fn set_size_reports_an_active_template_that_no_longer_fits() {
        let mut panel = panel_with(&ten_columns_template());

        let message = template_error(panel.set_size(SMALL_DISPLAY));

        assert!(message.contains("page grid width"), "{message}");
        assert_eq!(panel.size(), PANEL_SIZE);
        assert!(panel.set_size(LARGE_DISPLAY).is_ok());
        assert_eq!(panel.size(), LARGE_DISPLAY);
    }

    /// Preferences with `key` as the saved key size, laid out as `layout`.
    fn keys_saved(layout: Layout, key: KeySize) -> InMemoryConfigStore {
        InMemoryConfigStore::new(Prefs {
            key_size: key,
            layout,
            ..prefs(SidebarSide::Right, None)
        })
    }

    /// A first launch whose saved key size is `Medium`, 80px.
    fn medium_keys() -> InMemoryConfigStore {
        keys_saved(Layout::Fill, KeySize::Medium)
    }

    /// The touch display, 1920×480 logical pixels: nine keys of 96px need
    /// 944px and there are 1792px next to the sidebar.
    const TOUCH_DISPLAY: PanelSize = PanelSize {
        width: 1920,
        height: 480,
    };

    #[test]
    fn render_view_carries_the_key_grid() {
        let grid = |template: &str, config: InMemoryConfigStore| {
            let panel = panel_with_config(template, config);
            serde_json::to_value(panel.render()).unwrap()["grid"].clone()
        };
        let medium_fixed = || keys_saved(Layout::FixedKeys, KeySize::Medium);
        assert_eq!(
            grid(KEYS_TEMPLATE, medium_fixed()),
            serde_json::json!({ "cols": 8, "rows": 3, "keySize": 80, "mode": "fixed" })
        );
        // `Small` keys hold more of them.
        assert_eq!(
            grid(KEYS_TEMPLATE, keys_saved(Layout::FixedKeys, KeySize::Small)),
            serde_json::json!({ "cols": 10, "rows": 4, "keySize": 64, "mode": "fixed" })
        );
        // With `Fill`, the grid is the one of `Small` keys whatever is saved.
        assert_eq!(
            grid(KEYS_TEMPLATE, medium_keys()),
            serde_json::json!({ "cols": 10, "rows": 4, "keySize": 64, "mode": "fill" })
        );
        // A theme whose `size.button.min`, 96px, is larger than the key size
        // keeps its keys, with its own gap, padding and sidebar:
        // (900 − 240 − 48 + 16) / 112 columns and (300 − 48 + 16) / 112 rows.
        let themed = format!("{KEYS_TEMPLATE}{MAX_THEME_BLOCK}");
        assert_eq!(
            grid(&themed, medium_fixed()),
            serde_json::json!({ "cols": 5, "rows": 2, "keySize": 96, "mode": "fixed" })
        );
        assert_eq!(
            grid(&themed, medium_keys()),
            serde_json::json!({ "cols": 5, "rows": 2, "keySize": 96, "mode": "fill" })
        );
    }

    #[test]
    fn render_view_carries_the_layout_mode() {
        // `Fill`, the default, stretches the page's grid over the page area.
        let fill = panel_with(KEYS_TEMPLATE);
        assert_eq!(fill.layout(), Layout::Fill);
        assert_eq!(fill.render().grid.mode, "fill");
        // `FixedKeys`, saved, lays it out on square keys.
        let fixed = panel_with_config(
            KEYS_TEMPLATE,
            InMemoryConfigStore::new(Prefs {
                layout: Layout::FixedKeys,
                ..prefs(SidebarSide::Right, None)
            }),
        );
        assert_eq!(fixed.layout(), Layout::FixedKeys);
        let json = serde_json::to_value(fixed.render()).unwrap();
        assert_eq!(json["grid"]["mode"], "fixed");
        // And it is saved again with the other preferences.
        let mut fixed = fixed;
        fixed.set_display(DisplayPrefs::default());
        assert_eq!(fixed.config().load().unwrap().layout, Layout::FixedKeys);
    }

    #[test]
    fn set_layout_is_saved_with_the_other_prefs() {
        let display = DisplayPrefs {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
        };
        let mut panel = panel_with_config(
            KEYS_TEMPLATE,
            InMemoryConfigStore::new(Prefs {
                display: display.clone(),
                ..medium_keys().load().unwrap()
            }),
        );

        panel.set_layout(Layout::FixedKeys);

        assert_eq!(panel.layout(), Layout::FixedKeys);
        assert_eq!(panel.render().grid.mode, "fixed");
        let saved = panel.config().load().unwrap();
        assert_eq!(saved.layout, Layout::FixedKeys);
        assert_eq!(saved.key_size, KeySize::Medium);
        assert_eq!(saved.display, display);
    }

    #[test]
    fn set_motion_is_saved_with_the_other_prefs() {
        let display = DisplayPrefs {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
        };
        let before = Prefs {
            display: display.clone(),
            layout: Layout::FixedKeys,
            ..medium_keys().load().unwrap()
        };
        let mut panel = panel_with_config(KEYS_TEMPLATE, InMemoryConfigStore::new(before.clone()));

        panel.set_motion(Motion::Reduced);

        assert_eq!(panel.motion(), Motion::Reduced);
        assert_eq!(
            panel.config().load().unwrap(),
            Prefs {
                motion: Motion::Reduced,
                ..before
            }
        );
    }

    #[test]
    fn set_moving_pictures_is_saved_with_the_other_prefs() {
        let before = Prefs {
            layout: Layout::FixedKeys,
            motion: Motion::System,
            ..medium_keys().load().unwrap()
        };
        let mut panel = panel_with_config(KEYS_TEMPLATE, InMemoryConfigStore::new(before.clone()));
        assert_eq!(panel.moving_pictures(), MovingPictures::Quality);

        for to in [
            MovingPictures::Balanced,
            MovingPictures::Performance,
            MovingPictures::Quality,
        ] {
            panel.set_moving_pictures(to);

            assert_eq!(panel.moving_pictures(), to);
            assert_eq!(
                panel.config().load().unwrap(),
                Prefs {
                    moving_pictures: to,
                    ..before.clone()
                }
            );
        }
    }

    #[test]
    fn the_saved_moving_pictures_are_those_of_the_panel_and_another_choice_keeps_them() {
        let config = InMemoryConfigStore::new(Prefs {
            moving_pictures: MovingPictures::Performance,
            ..medium_keys().load().unwrap()
        });
        let mut panel = panel_with_config(KEYS_TEMPLATE, config);

        // Another choice saves them all: this one is not lost with it.
        panel.set_motion(Motion::System);

        let saved = panel.config().load().unwrap();
        assert_eq!(saved.moving_pictures, MovingPictures::Performance);
        assert_eq!(panel.moving_pictures(), MovingPictures::Performance);
    }

    #[test]
    fn the_view_carries_the_moving_pictures() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        let said = |panel: &TestPanel<InMemoryConfigStore>| {
            serde_json::to_value(panel.render()).unwrap()["movingPictures"].clone()
        };
        assert_eq!(said(&panel), "quality");

        panel.set_moving_pictures(MovingPictures::Balanced);
        assert_eq!(said(&panel), "balanced");

        panel.set_moving_pictures(MovingPictures::Performance);
        assert_eq!(said(&panel), "performance");
    }

    /// The tape of Night Shift, of fifteen frames a second, and one that is as slow as it can be.
    fn tape_and_fire(name: &str) -> PathBuf {
        let tape = include_bytes!("../bundled-templates/desktop/images/media.webp").to_vec();
        let fire = include_bytes!("../tests/reference/full/images/fire.gif").to_vec();
        image_folder(name, &[("tape.webp", tape), ("fire.gif", fire)])
    }

    /// The ids of the slowed pictures the panel has.
    fn slowed_ids<S: ConfigStore>(panel: &TestPanel<S>) -> Vec<String> {
        let ids = panel.template_images().into_keys();
        ids.filter(|id| id.ends_with("-balanced")).collect()
    }

    #[test]
    fn other_moving_pictures_stop_nothing_and_only_balanced_makes_some() {
        let yaml = HOLD_TEMPLATE.replace(
            r#"{ id: map, position: { row: 0, col: 1 }, keys: "m", label: "Map" }"#,
            r#"{ id: farm, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm", image: "tape.webp" }"#,
        );
        assert!(yaml.contains("tape.webp"));
        let folder = tape_and_fire("moving-stops-nothing");
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel_of(&folder_package(&folder, yaml), small_keys());
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        press_here(&mut panel, "run").unwrap();
        press_here(&mut panel, "farm").unwrap();
        let down = [KeyEvent::down(SHIFT), KeyEvent::down(W)];
        assert_eq!(panel.input().recorded(), down);
        let (generation, images) = (panel.render().generation, panel.template_images());
        assert_eq!(slowed_ids(&panel), Vec::<String>::new());

        for (to, slowed) in [
            (MovingPictures::Balanced, vec!["t1i0-balanced"]),
            (MovingPictures::Performance, vec![]),
            (MovingPictures::Balanced, vec!["t1i0-balanced"]),
            (MovingPictures::Quality, vec![]),
        ] {
            panel.set_moving_pictures(to);
            let to_slow = panel.pictures_to_slow();
            assert_eq!(to_slow.is_some(), !slowed.is_empty(), "{to:?}");
            // Until they are made the panel has all it had.
            let mut there = panel.template_images();
            assert!(there == images, "{to:?}");
            if let Some(to_slow) = to_slow {
                assert!(panel.put_slowed(to_slow.make()), "{to:?}");
                assert!(panel.pictures_to_slow().is_none(), "made twice");
            }

            assert_eq!(panel.input().recorded(), down, "{to:?}");
            assert_eq!(background.started().len(), 1, "{to:?}");
            assert_eq!(background.stopped(), vec![], "{to:?}");
            for id in ["run", "farm"] {
                assert_ne!(button_of(&panel, id).get("active"), None, "{id}, {to:?}");
            }
            // The same template, with the same pictures and those of the choice.
            assert_eq!(panel.render().generation, generation, "{to:?}");
            assert_eq!(slowed_ids(&panel), slowed, "{to:?}");
            there = panel.template_images();
            there.retain(|id, _| !id.ends_with("-balanced"));
            assert!(there == images, "{to:?}");
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A panel with a picture that can be slowed, and Balanced just chosen.
    fn just_balanced(
        name: &str,
    ) -> (
        PathBuf,
        TemplatePackage,
        Mutex<TestPanel<InMemoryConfigStore>>,
    ) {
        let folder = tape_and_fire(name);
        let package = folder_package(&folder, image_template(&[("one", "tape.webp")]));
        let mut panel = panel_of(&package, small_keys());
        panel.set_moving_pictures(MovingPictures::Balanced);
        (folder, package, Mutex::new(panel))
    }

    #[test]
    fn the_pictures_are_slowed_with_the_panel_let_go() {
        let (folder, _, panel) = just_balanced("slowed-apart");
        let mut was_free = false;
        assert!(slow_pictures(&panel, |to_slow| {
            was_free = panel.try_lock().is_ok();
            to_slow.make()
        }));
        assert!(was_free, "nobody could press meanwhile");
        assert_eq!(slowed_ids(&panel.lock().unwrap()), ["t1i0-balanced"]);
        // They are there: nothing is made, nor sent, again.
        assert!(!slow_pictures(&panel, |_| panic!("made again")));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn pictures_slowed_too_late_are_left_out() {
        let (folder, package, panel) = just_balanced("slowed-late");
        // Another choice, meanwhile.
        assert!(!slow_pictures(&panel, |to_slow| {
            // Held, this would wait for ever.
            let mut panel = panel.try_lock().expect("the panel is let go");
            panel.set_moving_pictures(MovingPictures::Quality);
            to_slow.make()
        }));
        assert_eq!(slowed_ids(&panel.lock().unwrap()), Vec::<String>::new());
        // Another template: it came with its own.
        panel
            .lock()
            .unwrap()
            .set_moving_pictures(MovingPictures::Balanced);
        assert!(!slow_pictures(&panel, |to_slow| {
            // Held, this would wait for ever.
            let mut panel = panel.try_lock().expect("the panel is let go");
            panel.switch_template("again/", &package).unwrap();
            to_slow.make()
        }));
        assert_eq!(slowed_ids(&panel.lock().unwrap()), ["t2i0-balanced"]);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn with_nothing_to_slow_there_is_nothing_to_tell() {
        let folder = tape_and_fire("nothing-to-slow");
        let package = folder_package(&folder, image_template(&[("one", "fire.gif")]));
        let panel = Mutex::new(panel_of(&package, small_keys()));
        // With another choice nothing is even looked at.
        assert!(!slow_pictures(&panel, |_| panic!("made with Quality")));
        let mut chosen = panel.lock().unwrap();
        chosen.set_moving_pictures(MovingPictures::Balanced);
        drop(chosen);
        assert!(!slow_pictures(&panel, PicturesToSlow::make));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn set_keep_mouse_off_is_saved_with_the_other_prefs() {
        let display = DisplayPrefs {
            monitor: Some(r"\\.\DISPLAY2".into()),
            full_screen: true,
        };
        let before = Prefs {
            display: display.clone(),
            layout: Layout::FixedKeys,
            motion: Motion::Reduced,
            ..medium_keys().load().unwrap()
        };
        let mut panel = panel_with_config(KEYS_TEMPLATE, InMemoryConfigStore::new(before.clone()));
        let switch = panel.mouse_guard_switch();
        assert!(switch.load(Ordering::Relaxed));

        panel.set_keep_mouse_off(false);

        assert!(!panel.keep_mouse_off());
        assert!(!switch.load(Ordering::Relaxed));
        assert_eq!(
            panel.config().load().unwrap(),
            Prefs {
                keep_mouse_off: false,
                language: None,
                ..before.clone()
            }
        );

        panel.set_keep_mouse_off(true);

        assert!(panel.keep_mouse_off());
        assert!(switch.load(Ordering::Relaxed));
        assert_eq!(panel.config().load().unwrap(), before);
    }

    #[test]
    fn the_first_launch_keeps_the_mouse_off() {
        let panel = panel_with_config(FOLDERS_TEMPLATE, FailingConfigStore);
        assert!(panel.keep_mouse_off());
        assert!(panel.mouse_guard_switch().load(Ordering::Relaxed));
    }

    #[test]
    fn a_saved_false_starts_with_the_mouse_let_in() {
        let config = InMemoryConfigStore::new(Prefs {
            keep_mouse_off: false,
            language: None,
            ..prefs(SidebarSide::Right, None)
        });
        let panel = panel_with_config(KEYS_TEMPLATE, config);
        assert!(!panel.keep_mouse_off());
        assert!(!panel.mouse_guard_switch().load(Ordering::Relaxed));
    }

    #[test]
    fn set_keep_windows_off_is_saved_and_moves_the_switch() {
        let before = Prefs {
            display: DisplayPrefs {
                monitor: Some(r"\\.\DISPLAY2".into()),
                full_screen: true,
            },
            layout: Layout::FixedKeys,
            motion: Motion::Reduced,
            ..medium_keys().load().unwrap()
        };
        let mut panel = panel_with_config(KEYS_TEMPLATE, InMemoryConfigStore::new(before.clone()));
        let switch = panel.window_guard_switch();
        assert!(switch.load(Ordering::Relaxed));

        panel.set_keep_windows_off(false);

        assert!(!panel.keep_windows_off());
        assert!(!switch.load(Ordering::Relaxed));
        assert_eq!(
            panel.config().load().unwrap(),
            Prefs {
                keep_windows_off: false,
                ..before.clone()
            }
        );
        // The mouse is another choice, with a switch of its own.
        assert!(panel.keep_mouse_off());
        assert!(panel.mouse_guard_switch().load(Ordering::Relaxed));

        // What is saved after it keeps it.
        panel.set_motion(Motion::System);
        assert!(!panel.config().load().unwrap().keep_windows_off);
        panel.set_motion(Motion::Reduced);

        panel.set_keep_windows_off(true);

        assert!(panel.keep_windows_off());
        assert!(switch.load(Ordering::Relaxed));
        assert_eq!(panel.config().load().unwrap(), before);
    }

    #[test]
    fn the_first_launch_keeps_the_windows_off() {
        let panel = panel_with_config(FOLDERS_TEMPLATE, FailingConfigStore);
        assert!(panel.keep_windows_off());
        assert!(panel.window_guard_switch().load(Ordering::Relaxed));
    }

    #[test]
    fn a_saved_false_starts_with_the_windows_let_in() {
        let config = InMemoryConfigStore::new(Prefs {
            keep_windows_off: false,
            ..prefs(SidebarSide::Right, None)
        });
        let panel = panel_with_config(KEYS_TEMPLATE, config);
        assert!(!panel.keep_windows_off());
        assert!(!panel.window_guard_switch().load(Ordering::Relaxed));
        assert!(panel.keep_mouse_off());
    }

    // --- The panel taken off this computer ---

    #[test]
    fn turning_it_off_lets_everything_go() {
        let (mut panel, background) = running(small_keys());
        let before = panel.config().load().unwrap();
        let farm = vec![ComponentId::new("farm")];

        // On already: what runs goes on.
        panel.set_on_screen(true);
        assert!(panel.is_on_screen());
        assert_eq!(panel.input().recorded(), vec![KeyEvent::down(W)]);
        assert_eq!(background.stopped(), vec![]);
        assert_eq!(kinds_running(&panel), vec!["hold", "loop"]);

        panel.set_on_screen(false);

        assert!(!panel.is_on_screen());
        let let_go = vec![KeyEvent::down(W), KeyEvent::up(W)];
        assert_eq!(panel.input().recorded(), let_go);
        assert_eq!(background.stopped(), farm);
        assert_eq!(kinds_running(&panel), vec![serde_json::Value::Null; 2]);
        // It is where it was, and only this choice is saved.
        assert_eq!(panel.render().view.location.page_index, 1);
        assert_eq!(
            panel.config().load().unwrap(),
            Prefs {
                panel_on_screen: false,
                upright_bar: plinth_application::UprightBar::default(),
                ..before.clone()
            }
        );

        // Any other choice made meanwhile keeps it off.
        panel.set_motion(before.motion);
        assert!(!panel.config().load().unwrap().panel_on_screen);

        // Off again, or on again, sends nothing: what ran does not come back.
        panel.set_on_screen(false);
        panel.set_on_screen(true);
        assert!(panel.is_on_screen());
        assert_eq!(panel.input().recorded(), let_go);
        assert_eq!(background.started().len(), 1);
        assert_eq!(panel.config().load().unwrap(), before);
    }

    #[test]
    fn off_and_not_saved_it_lets_everything_go_and_says_why() {
        let (mut panel, background) = running(FailingConfigStore);

        assert!(panel.set_on_screen(false).is_some());

        assert_eq!(
            panel.input().recorded(),
            vec![KeyEvent::down(W), KeyEvent::up(W)]
        );
        assert_eq!(background.stopped(), vec![ComponentId::new("farm")]);
        // It holds until Plinth closes, as any other choice.
        assert!(!panel.is_on_screen());
        assert!(!panel.mouse_guard_switch().load(Ordering::Relaxed));
        assert!(panel.set_on_screen(true).is_some());
        assert!(panel.is_on_screen());

        let (mut panel, _) = running(small_keys());
        assert_eq!(panel.set_on_screen(false), None, "saved");
    }

    /// The button that unlocks it goes away with it.
    #[test]
    fn turning_it_off_unlocks_it() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        press_here(&mut panel, "lock").unwrap();
        // On already: it stays as it is.
        panel.set_on_screen(true);
        assert!(panel.is_locked());

        panel.set_on_screen(false);
        assert!(!panel.is_locked() && !panel.render().locked);
        assert_eq!(view_key(&panel), "root/third", "on its page");

        // Neither off again nor back does it lock.
        for on in [false, true, false, true] {
            panel.set_on_screen(on);
            assert!(!panel.is_locked(), "{on}");
        }
        assert_eq!(view_key(&panel), "root/third");
        press_here(&mut panel, "lock").unwrap();
        assert!(panel.is_locked(), "its button locks it as always");
    }

    #[test]
    fn off_a_press_that_was_waiting_starts_nothing() {
        let (mut panel, background) = running(small_keys());
        panel.set_on_screen(false);
        let let_go = panel.input().recorded();
        let seen = panel.render().view.key;

        for id in ["run", "farm"] {
            let answer = panel.answer_press(id, &seen, true, Gesture::Tap).unwrap();
            let json = |view: &RenderView| serde_json::to_value(view).unwrap();
            assert_eq!(json(&answer.view), json(&panel.render()), "{id}");
        }
        assert_eq!(panel.input().recorded(), let_go);
        assert_eq!(background.started().len(), 1);

        // Back, they work again.
        panel.set_on_screen(true);
        panel
            .answer_press("run", &seen, true, Gesture::Tap)
            .unwrap();
        assert_eq!(panel.input().recorded().last(), Some(&KeyEvent::down(W)));
    }

    /// Whether the mouse and the windows are kept off `panel` now, as what
    /// keeps them off reads it.
    fn kept_off<S: ConfigStore>(panel: &TestPanel<S>) -> (bool, bool) {
        (
            panel.mouse_guard_switch().load(Ordering::Relaxed),
            panel.window_guard_switch().load(Ordering::Relaxed),
        )
    }

    #[test]
    fn off_the_mouse_and_the_windows_are_let_in() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        // The guards took theirs when Plinth started.
        let (mouse, windows) = (panel.mouse_guard_switch(), panel.window_guard_switch());
        let read = || {
            (
                mouse.load(Ordering::Relaxed),
                windows.load(Ordering::Relaxed),
            )
        };
        assert_eq!(read(), (true, true));

        panel.set_on_screen(false);
        assert_eq!(read(), (false, false));
        // The choices are the same, for the settings, the panel and the file.
        assert!(panel.keep_mouse_off() && panel.keep_windows_off());
        assert!(panel.render().mouse_guard);
        let saved = panel.config().load().unwrap();
        assert!(saved.keep_mouse_off && saved.keep_windows_off);

        panel.set_on_screen(true);
        assert_eq!(read(), (true, true));

        // Changed while it is off, they wait for it to be back.
        panel.set_on_screen(false);
        panel.set_keep_mouse_off(false);
        panel.set_keep_windows_off(false);
        panel.set_keep_windows_off(true);
        assert_eq!(read(), (false, false));
        assert!(!panel.keep_mouse_off() && panel.keep_windows_off());
        panel.set_on_screen(true);
        assert_eq!(read(), (false, true));
        panel.set_keep_mouse_off(true);
        assert_eq!(read(), (true, true));
    }

    #[test]
    fn a_panel_saved_off_starts_off_with_the_mouse_and_the_windows_let_in() {
        let saved = |panel_on_screen| {
            InMemoryConfigStore::new(Prefs {
                panel_on_screen,
                upright_bar: plinth_application::UprightBar::default(),
                ..prefs(SidebarSide::Right, None)
            })
        };
        let panel = panel_with_config(KEYS_TEMPLATE, saved(false));
        assert_eq!(kept_off(&panel), (false, false));
        assert!(panel.keep_mouse_off() && panel.keep_windows_off());
        assert!(!panel.is_on_screen());

        let panel = panel_with_config(KEYS_TEMPLATE, saved(true));
        assert_eq!(kept_off(&panel), (true, true));
        assert!(panel.is_on_screen());

        // The first launch, with nothing saved.
        let panel = panel_with_config(FOLDERS_TEMPLATE, FailingConfigStore);
        assert_eq!(kept_off(&panel), (true, true));
        assert!(panel.is_on_screen());
    }

    #[test]
    fn the_view_carries_the_motion() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        assert_eq!(panel.render().motion, "always");
        assert_eq!(
            serde_json::to_value(panel.render()).unwrap()["motion"],
            "always"
        );

        panel.set_motion(Motion::System);
        assert_eq!(panel.render().motion, "system");

        panel.set_motion(Motion::Reduced);
        assert_eq!(panel.render().motion, "reduced");
    }

    #[test]
    fn the_mouse_button_flips_the_setting_and_saves_it() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        let switch = panel.mouse_guard_switch();
        assert!(panel.keep_mouse_off());

        let answer = answer_here(&mut panel, "mouse").unwrap();
        assert!(answer.settings_changed);
        assert_eq!(answer.view.transition, "none");
        assert!(!panel.keep_mouse_off());
        assert!(!switch.load(Ordering::Relaxed));
        assert!(!panel.config().load().unwrap().keep_mouse_off);

        // The lock lets it through.
        press_here(&mut panel, "lock").unwrap();
        let answer = answer_here(&mut panel, "mouse").unwrap();
        assert!(answer.settings_changed);
        assert!(panel.keep_mouse_off());
        assert!(switch.load(Ordering::Relaxed));
        assert!(panel.config().load().unwrap().keep_mouse_off);

        // A press that changes neither setting, or that the lock refuses, says nothing changed.
        assert!(
            !answer_here(&mut panel, "volume_up")
                .unwrap()
                .settings_changed
        );
        assert!(!answer_here(&mut panel, "quit").unwrap().settings_changed);
        assert!(panel.keep_mouse_off());
    }

    #[test]
    fn the_view_says_whether_the_mouse_is_kept_off() {
        let mut panel = panel_with(FOLDERS_TEMPLATE);
        assert!(panel.render().mouse_guard);
        assert_eq!(json(panel.render())["mouseGuard"], true);

        panel.set_keep_mouse_off(false);
        assert!(!panel.render().mouse_guard);
        assert_eq!(json(panel.render())["mouseGuard"], false);

        answer_here(&mut panel, "mouse").unwrap();
        assert!(panel.render().mouse_guard);
    }

    #[test]
    fn switching_the_sidebar_says_the_settings_changed() {
        let mut panel = panel_with(&with_switch_side(FOLDERS_TEMPLATE));
        let answer = answer_here(&mut panel, "switch_side").unwrap();
        assert!(answer.settings_changed);
        assert_eq!(answer.view.sidebar_side, "left");
        assert!(panel.keep_mouse_off());
    }

    #[test]
    fn switching_does_not_check_the_key_size() {
        // Nine columns need 656px with `Small` keys and 800px with `Medium`
        // ones, against the 772px next to the sidebar.
        let nine = columns_template(9);
        for layout in [Layout::Fill, Layout::FixedKeys] {
            let config = keys_saved(layout, KeySize::Medium);
            let mut panel =
                panel_with_config(KEYS_TEMPLATE, config).named(Some("first-keys.yaml".into()));

            panel.switch_template("nine.yaml", &single(&nine)).unwrap();

            assert_eq!(panel.template_name(), Some("nine.yaml"), "{layout:?}");
            assert_eq!(panel.key_in_use(), KeySize::Small, "{layout:?}");
            let saved = panel.config().load().unwrap();
            assert_eq!(saved.last_template.as_deref(), Some("nine.yaml"));
            assert_eq!(saved.key_size, KeySize::Medium, "{layout:?}");
        }
    }

    #[test]
    fn the_saved_key_size_is_not_checked_at_start_nor_on_resize() {
        // Eight columns of 80px need 712px and of 64px, 584px: the window has
        // 772px next to the sidebar, a panel 800px wide only 672px.
        let narrow = PanelSize {
            width: 800,
            height: 300,
        };
        let config = keys_saved(Layout::FixedKeys, KeySize::Medium);
        let mut panel = panel_with_config(&columns_template(8), config);
        assert_eq!(panel.key_in_use(), KeySize::Medium);

        panel.set_size(narrow).unwrap();

        assert_eq!(panel.size(), narrow);
        assert_eq!(panel.key_in_use(), KeySize::Small);
        // The key size the panel opened with is saved with the rest, not the
        // one it uses.
        panel.set_display(DisplayPrefs::default());
        assert_eq!(panel.config().load().unwrap().key_size, KeySize::Medium);

        // Nor when it opens on the narrow panel.
        let opened = Panel::new(
            &single(&columns_template(8)),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            keys_saved(Layout::FixedKeys, KeySize::Medium),
            narrow,
        )
        .expect("it fits with `Small` keys");
        assert_eq!(opened.key_size(), KeySize::Medium);
        assert_eq!(opened.key_in_use(), KeySize::Small);
    }

    #[test]
    fn with_fill_screen_the_key_size_never_counts() {
        // Nine columns of 96px do not fit the window; of 64px, they do.
        let nine = columns_template(9);
        let mut panel = panel_with_config(&nine, keys_saved(Layout::Fill, KeySize::Large));
        let small = GridDto {
            cols: 10,
            rows: 4,
            key_size: 64,
            mode: "fill",
        };
        assert_eq!(panel.key_size(), KeySize::Large);
        assert_eq!(panel.key_in_use(), KeySize::Small);
        assert_eq!(panel.render().grid, small);

        // Not even with a template that has room for `Large` keys.
        panel
            .switch_template("three.yaml", &single(&columns_template(3)))
            .unwrap();
        assert!(panel.fits_key(KeySize::Large));
        for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
            panel.set_key_size(key);
            assert_eq!(panel.key_size(), key);
            assert_eq!(panel.key_in_use(), KeySize::Small, "{key:?}");
            assert_eq!(panel.render().grid, small, "{key:?}");
        }
    }

    #[test]
    fn fixed_keys_are_the_largest_that_fit_up_to_the_chosen_one() {
        // Next to the sidebar the window has 772px. Nine columns: 656px with
        // `Small` keys, 800px with `Medium`. Eight: 712px with `Medium`,
        // 840px with `Large`. Seven: 736px with `Large`.
        for (cols, chosen, used, px) in [
            (9, KeySize::Large, KeySize::Small, 64),
            (8, KeySize::Large, KeySize::Medium, 80),
            (7, KeySize::Large, KeySize::Large, 96),
            (9, KeySize::Medium, KeySize::Small, 64),
            (7, KeySize::Medium, KeySize::Medium, 80),
            (7, KeySize::Small, KeySize::Small, 64),
        ] {
            let config = keys_saved(Layout::FixedKeys, chosen);
            let panel = panel_with_config(&columns_template(cols), config);
            let what = format!("{cols} columns with {chosen:?}");
            assert_eq!(panel.key_size(), chosen, "{what}");
            assert_eq!(panel.key_in_use(), used, "{what}");
            assert_eq!(panel.render().grid.key_size, px, "{what}");
            assert_eq!(panel.render().grid.mode, "fixed", "{what}");
        }

        // What fits does not depend on what was chosen.
        let config = keys_saved(Layout::FixedKeys, KeySize::Small);
        let eight = panel_with_config(&columns_template(8), config);
        assert!(eight.fits_key(KeySize::Small));
        assert!(eight.fits_key(KeySize::Medium));
        assert!(!eight.fits_key(KeySize::Large));
    }

    #[test]
    fn the_chosen_key_size_comes_back_where_it_fits() {
        /// The side of the keys in use, once sure that `Large` is still the
        /// one chosen, on the panel and saved.
        fn side(panel: &TestPanel<InMemoryConfigStore>) -> u16 {
            assert_eq!(panel.key_size(), KeySize::Large);
            assert_eq!(panel.config().load().unwrap().key_size, KeySize::Large);
            panel.render().grid.key_size
        }
        let nine = columns_template(9);
        let config = keys_saved(Layout::FixedKeys, KeySize::Large);
        let mut panel = panel_with_config(&nine, config);
        assert_eq!(side(&panel), 64);

        // Another display, and back.
        panel.set_size(TOUCH_DISPLAY).unwrap();
        panel.set_display(display2_full_screen());
        assert_eq!(side(&panel), 96);
        panel.set_size(PANEL_SIZE).unwrap();
        panel.set_display(DisplayPrefs::default());
        assert_eq!(side(&panel), 64);

        // Another template, and back.
        panel
            .switch_template("seven.yaml", &single(&columns_template(7)))
            .unwrap();
        assert_eq!(side(&panel), 96);
        panel.switch_template("nine.yaml", &single(&nine)).unwrap();
        assert_eq!(side(&panel), 64);

        // The displays change on their own, and back.
        panel
            .show_for_display(TOUCH_DISPLAY, Some("nine.yaml"), &single(&nine))
            .unwrap();
        assert_eq!(side(&panel), 96);
        panel
            .show_for_display(
                PANEL_SIZE,
                Some("eight.yaml"),
                &single(&columns_template(8)),
            )
            .unwrap();
        assert_eq!(side(&panel), 80);

        // And opened again with what was saved.
        let saved = panel.config().load().unwrap();
        let open = |cols| {
            let config = InMemoryConfigStore::new(saved.clone());
            panel_with_config(&columns_template(cols), config)
        };
        assert_eq!(side(&open(9)), 64);
        assert_eq!(side(&open(7)), 96);
    }

    /// A page of seven columns whose first button opens a folder of nine: its
    /// first button does `first`, and the others `rest`.
    fn wide_folder_template(first: &str, rest: &str) -> String {
        let button = |indent: &str, id: String, col: u16, what: &str| {
            format!(
                "{indent}- {{ id: {id}, position: {{ row: 0, col: {col} }}, {what}, label: \"B\" }}\n"
            )
        };
        let page: String = (0..7)
            .map(|col| {
                let what = if col == 0 {
                    "action: \"app.open_folder:wide\""
                } else {
                    "keys: \"m\""
                };
                button("      ", format!("b{col}"), col, what)
            })
            .collect();
        let folder: String = (0..9)
            .map(|col| {
                let what = if col == 0 { first } else { rest };
                button("          ", format!("f{col}"), col, what)
            })
            .collect();
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n{page}folders:\n  - id: wide\n    pages:\n      - id: first\n        components:\n{folder}sidebar: {{ default_side: right, components: [{{ id: home, position: {{ row: 0, col: 0 }}, action: \"app.home\", label: \"Home\" }}] }}\n"
        )
    }

    #[test]
    fn the_key_size_is_one_for_the_whole_template() {
        // The page alone would fit `Large` keys; the folder only `Small` ones.
        let config = || keys_saved(Layout::FixedKeys, KeySize::Large);
        let keys = wide_folder_template("action: \"app.back\"", "keys: \"m\"");
        let mut panel = panel_with_config(&keys, config());
        assert_eq!(panel.render().view.page.components.len(), 7);
        assert_eq!(panel.key_in_use(), KeySize::Small);
        let on_the_page = panel.render().grid;
        assert_eq!(on_the_page.key_size, 64);

        press_here(&mut panel, "b0").unwrap();
        assert_eq!(panel.render().view.page.components.len(), 9);
        assert_eq!(panel.render().grid, on_the_page);

        press_here(&mut panel, "f0").unwrap();
        assert_eq!(panel.render().view.page.components.len(), 7);
        assert_eq!(panel.render().grid, on_the_page);

        // What is not drawn counts too: the folder only opens launchers that
        // are not there, so it is left out with the key that opens it.
        // Installing one does not change the size of the keys.
        let notes = "action: \"app.launch:notes\"";
        let mut panel = panel_with_config(&wide_folder_template(notes, notes), config());
        assert_eq!(panel.render().view.page.components.len(), 6);
        assert_eq!(panel.key_in_use(), KeySize::Small);
        assert!(panel.set_launchers(launchers_of(&[("notes", true)])));
        assert_eq!(panel.render().view.page.components.len(), 7);
        assert_eq!(panel.key_in_use(), KeySize::Small);
    }

    #[test]
    fn a_template_that_does_not_fit_the_smallest_key_is_still_refused() {
        // Eleven columns of 64px need 11·64 + 10·8 + 2·8 = 800px, more than
        // the 772px next to the sidebar.
        let eleven = single(&columns_template(11));
        for layout in [Layout::Fill, Layout::FixedKeys] {
            for key in [KeySize::Small, KeySize::Large] {
                let what = format!("{layout:?} with {key:?}");
                let refused = |result: Result<(), NotShown>| {
                    let message = template_error(result);
                    assert!(message.contains("page grid width"), "{what}: {message}");
                    assert!(message.contains("800px"), "{what}: {message}");
                };
                let opened = Panel::new(
                    &eleven,
                    StaticKeybindProvider::demo(),
                    FakeInputSender::new(),
                    FakeClock::new(),
                    keys_saved(layout, key),
                    PANEL_SIZE,
                );
                refused(opened.map(|_| ()));

                let mut panel = panel_with_config(KEYS_TEMPLATE, keys_saved(layout, key))
                    .named(Some("first-keys.yaml".into()));
                refused(panel.switch_template("eleven.yaml", &eleven));
                refused(panel.show_for_display(PANEL_SIZE, Some("eleven.yaml"), &eleven));
                assert_eq!(panel.template_name(), Some("first-keys.yaml"));
                assert_eq!(panel.render().view.page.cols, 3);
                assert_eq!(panel.config().load().unwrap().last_template, None);

                // Nor does one on screen follow to a display where it does not fit.
                let mut wide = Panel::new(
                    &eleven,
                    StaticKeybindProvider::demo(),
                    FakeInputSender::new(),
                    FakeClock::new(),
                    keys_saved(layout, key),
                    TOUCH_DISPLAY,
                )
                .expect("it fits the touch display");
                refused(wide.set_size(PANEL_SIZE));
                assert_eq!(wide.size(), TOUCH_DISPLAY);
            }
        }
    }

    /// A template of one page with `rows` buttons in a column and an empty
    /// sidebar.
    fn rows_template(rows: u16) -> String {
        let buttons: String = (0..rows)
            .map(|row| {
                format!(
                    "      - {{ id: b{row}, position: {{ row: {row}, col: 0 }}, keys: \"m\", label: \"B\" }}\n"
                )
            })
            .collect();
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n{buttons}sidebar: {{ default_side: right, components: [] }}\n"
        )
    }

    #[test]
    fn a_key_size_the_template_does_not_fit_is_saved_and_not_used() {
        // Three rows of 96px need 3·96 + 2·8 + 2·8 = 320px, taller than the
        // 300px of the window; of 80px, 272px.
        let config = keys_saved(Layout::FixedKeys, KeySize::Medium);
        let mut panel = panel_with_config(&rows_template(3), config);

        panel.set_key_size(KeySize::Large);

        assert!(!panel.fits_key(KeySize::Large));
        assert_eq!(panel.key_size(), KeySize::Large);
        assert_eq!(panel.key_in_use(), KeySize::Medium);
        assert_eq!(panel.render().grid.key_size, 80);
        assert_eq!(panel.config().load().unwrap().key_size, KeySize::Large);
    }

    #[test]
    fn a_key_size_the_template_fits_is_saved_and_redraws_the_keys() {
        let config = keys_saved(Layout::FixedKeys, KeySize::Medium);
        let mut panel = panel_with_config(&rows_template(3), config);
        assert_eq!(panel.render().grid.key_size, 80);

        panel.set_key_size(KeySize::Small);

        assert_eq!(panel.key_size(), KeySize::Small);
        assert_eq!(
            panel.render().grid,
            GridDto {
                cols: 10,
                rows: 4,
                key_size: 64,
                mode: "fixed"
            }
        );
        assert_eq!(panel.config().load().unwrap().key_size, KeySize::Small);
    }

    #[test]
    fn max_theme_renders_the_ui_fixture() {
        let themed = format!("{KEYS_TEMPLATE}{MAX_THEME_BLOCK}");
        assert_ui_fixture(
            "max-theme.json",
            MAX_THEME_FIXTURE,
            theme_json(&panel_with(&themed)),
        );
    }

    #[test]
    fn max_theme_puts_every_overridden_token_at_its_maximum() {
        let catalog = plinth_infra::design_tokens::embedded_catalog().unwrap();
        let (default, max) = (default_theme_vars(), fixture(MAX_THEME_FIXTURE));
        let mut changed = 0;
        for spec in catalog.specs() {
            let name = plinth_application::theme_css::css_variable(&spec.path);
            if default[&name] == max[&name] {
                continue;
            }
            changed += 1;
            let plinth_domain::TokenRule::Range { max: bound, .. } = spec.rule else {
                panic!("`{}` changed but has no range", spec.path);
            };
            let mut at_max = spec.default.clone();
            match &mut at_max {
                plinth_domain::TokenValue::Px(n)
                | plinth_domain::TokenValue::Ms(n)
                | plinth_domain::TokenValue::FontWeight(n) => *n = bound,
                plinth_domain::TokenValue::Number(h) => h.0 = bound,
                _ => panic!("`{}` is not a ranged kind", spec.path),
            }
            assert_eq!(max[&name], at_max.to_string(), "`{}`", spec.path);
        }
        assert_eq!(changed, 17);
    }

    // --- Images from a template folder ---

    use plinth_infra::template_dir::TemplateAssets;
    use std::path::{Path, PathBuf};

    /// The part of a PNG the loader reads: the signature and an `IHDR` of
    /// `width` × `height`, then `IEND`. The CRCs are not checked, so they
    /// are left at zero; `tag` makes two images differ in their bytes.
    fn png_header(width: u32, height: u32, tag: u8) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes.extend_from_slice(&[0, 0, 0, tag]);
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(b"IEND");
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes
    }

    /// A template folder of its own under the temp dir, with `files`.
    fn image_folder(test: &str, files: &[(&str, Vec<u8>)]) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("plinth-panel-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for (path, bytes) in files {
            let file = folder.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        folder
    }

    /// One page with a button per `(id, image)`, side by side.
    fn image_template(buttons: &[(&str, &str)]) -> String {
        let components: String = buttons
            .iter()
            .enumerate()
            .map(|(col, (id, image))| {
                format!(
                    "      - {{ id: {id}, position: {{ row: 0, col: {col} }}, keys: \"m\", label: \"{id}\", image: \"{image}\" }}\n"
                )
            })
            .collect();
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n{components}      - {{ id: plain, position: {{ row: 1, col: 0 }}, keys: \"m\" }}\nsidebar: {{ default_side: right, components: [] }}\n"
        )
    }

    fn folder_package(folder: &Path, yaml: String) -> TemplatePackage {
        TemplatePackage {
            yaml,
            assets: TemplateAssets::Folder(folder.to_path_buf()),
        }
    }

    fn image_ids(view: &RenderView) -> Vec<Option<&str>> {
        view.view
            .page
            .components
            .iter()
            .map(|c| c.image_id.as_deref())
            .collect()
    }

    #[test]
    fn the_same_file_twice_is_one_image() {
        let folder = image_folder("same-file", &[("img/a.png", png_header(2, 2, 1))]);
        let yaml = image_template(&[("one", "img/a.png"), ("two", "img/a.png")]);
        let panel = panel_of(&folder_package(&folder, yaml), small_keys());

        assert_eq!(
            image_ids(&panel.render()),
            vec![Some("t1i0"), Some("t1i0"), None]
        );
        let images = panel.template_images();
        assert_eq!(images.keys().collect::<Vec<_>>(), vec!["t1i0"]);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn render_view_carries_ids_not_data() {
        let folder = image_folder("ids-not-data", &[("a.png", png_header(2, 2, 1))]);
        let yaml = image_template(&[("one", "a.png")]);
        let panel = panel_of(&folder_package(&folder, yaml), small_keys());

        let json = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(shown(&panel)["components"][0]["imageId"], "t1i0");
        // A button without an image has no `imageId` at all.
        assert!(shown(&panel)["components"][1].get("imageId").is_none());
        assert!(!json.to_string().contains("data:"), "{json}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn template_images_maps_each_id_to_its_data_uri() {
        let (a, b) = (png_header(2, 2, 1), png_header(3, 1, 2));
        let folder = image_folder(
            "data-uris",
            &[("a.png", a.clone()), ("img/b.png", b.clone())],
        );
        let package = folder_package(
            &folder,
            image_template(&[("one", "a.png"), ("two", "img/b.png")]),
        );
        let mut panel = panel_of(&package, small_keys());

        let uri = |bytes: &[u8]| format!("data:image/png;base64,{}", data_uri::base64(bytes));
        let expected: BTreeMap<String, String> =
            [("t1i0".to_string(), uri(&a)), ("t1i1".to_string(), uri(&b))].into();
        assert_eq!(panel.template_images(), expected);
        assert_eq!(
            image_ids(&panel.render()),
            vec![Some("t1i0"), Some("t1i1"), None]
        );

        // Another template is another generation: no id of the first one is
        // left, even for the same files.
        panel.switch_template("t/", &package).unwrap();
        let ids: Vec<String> = panel.template_images().into_keys().collect();
        assert_eq!(ids, vec!["t2i0", "t2i1"]);
        assert_eq!(
            image_ids(&panel.render()),
            vec![Some("t2i0"), Some("t2i1"), None]
        );
        // A template without images has none.
        panel
            .switch_template("one-button.yaml", &single(ONE_BUTTON_TEMPLATE))
            .unwrap();
        assert!(panel.template_images().is_empty());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_animated_image_has_its_first_frame_by_a_still_id() {
        // Two frames of 8 × 8, red on the left then on the right.
        let gif = include_bytes!("../tests/reference/full/images/fire.gif").to_vec();
        let png = png_header(2, 2, 1);
        // A GIF of one 1 × 1 frame: still, so it plays nothing to stop.
        let dot = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b".to_vec();
        let folder = image_folder(
            "still-ids",
            &[
                ("fire.gif", gif.clone()),
                ("plain.png", png.clone()),
                ("dot.gif", dot.clone()),
            ],
        );
        let package = folder_package(
            &folder,
            image_template(&[
                ("one", "fire.gif"),
                ("two", "plain.png"),
                ("three", "dot.gif"),
            ]),
        );
        let panel = panel_of(&package, small_keys());

        let still = first_frame_png(&gif, ImageKind::Gif).expect("the first frame of fire.gif");
        assert!(still.starts_with(b"\x89PNG\r\n\x1a\n"));
        let expected: BTreeMap<String, String> = [
            (
                "t1i0".to_string(),
                format!("data:image/gif;base64,{}", data_uri::base64(&gif)),
            ),
            (
                "t1i0-still".to_string(),
                format!("data:image/png;base64,{}", data_uri::base64(&still)),
            ),
            (
                "t1i1".to_string(),
                format!("data:image/png;base64,{}", data_uri::base64(&png)),
            ),
            (
                "t1i2".to_string(),
                format!("data:image/gif;base64,{}", data_uri::base64(&dot)),
            ),
        ]
        .into();
        // Only the animated GIF has one, not the still PNG nor the still
        // GIF; the view still names it by its own id.
        assert!(first_frame_png(&dot, ImageKind::Gif).is_some());
        assert_eq!(panel.template_images(), expected);
        assert_eq!(
            image_ids(&panel.render()),
            vec![Some("t1i0"), Some("t1i1"), Some("t1i2"), None]
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_animated_image_has_a_balanced_one_only_with_balanced() {
        // The tape of Night Shift, of fifteen frames a second.
        let tape = include_bytes!("../bundled-templates/desktop/images/media.webp").to_vec();
        // Two that cannot be slowed: a GIF of two slow frames, and an SVG.
        let gif = include_bytes!("../tests/reference/full/images/fire.gif").to_vec();
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"><animate attributeName="x" from="0" to="4" dur="1s"/></rect></svg>"#;
        let folder = image_folder(
            "balanced-ids",
            &[
                ("tape.webp", tape.clone()),
                ("fire.gif", gif),
                ("moving.svg", svg.to_vec()),
                ("plain.png", png_header(2, 2, 1)),
            ],
        );
        let package = folder_package(
            &folder,
            image_template(&[
                ("one", "tape.webp"),
                ("two", "fire.gif"),
                ("three", "moving.svg"),
                ("four", "plain.png"),
            ]),
        );
        let with = |moving_pictures: MovingPictures| {
            let prefs = Prefs {
                moving_pictures,
                ..small_keys().load().unwrap()
            };
            panel_of(&package, InMemoryConfigStore::new(prefs))
        };
        // Megabytes that nothing paints: they are not made with another choice, when Plinth starts nor
        // when the template changes.
        for moving in [MovingPictures::Quality, MovingPictures::Performance] {
            let mut panel = with(moving);
            assert_eq!(slowed_ids(&panel), Vec::<String>::new(), "{moving:?}");
            panel.switch_template("again/", &package).unwrap();
            assert_eq!(slowed_ids(&panel), Vec::<String>::new(), "{moving:?}");
            assert_eq!(panel.template_images().len(), 7, "{moving:?}");
        }
        let mut panel = with(MovingPictures::Balanced);
        let images = panel.template_images();
        assert!(panel.pictures_to_slow().is_none(), "they came with it");
        panel.switch_template("again/", &package).unwrap();
        assert_eq!(slowed_ids(&panel), ["t2i0-balanced"]);
        let _ = std::fs::remove_dir_all(folder);

        assert_eq!(
            images.keys().collect::<Vec<_>>(),
            vec![
                "t1i0",
                "t1i0-balanced",
                "t1i0-still",
                "t1i1",
                "t1i1-still",
                "t1i2",
                "t1i2-still",
                "t1i3"
            ]
        );
        let uri = |bytes: &[u8]| format!("data:image/webp;base64,{}", data_uri::base64(bytes));
        // The original goes as it was.
        assert!(images["t1i0"] == uri(&tape), "the original changed");
        let slowed = plinth_infra::image_rate::slowed(&tape, ImageKind::Webp).unwrap();
        assert!(
            images["t1i0-balanced"] == uri(&slowed),
            "not the slowed one"
        );
    }

    #[test]
    fn an_animated_svg_has_its_first_instant_and_a_still_one_has_none() {
        let animated = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"><animate attributeName="x" from="0" to="4" dur="1s"/></rect></svg>"#;
        let plain = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#;
        let folder = image_folder(
            "still-svg",
            &[
                ("moving.svg", animated.to_vec()),
                ("plain.svg", plain.to_vec()),
            ],
        );
        let package = folder_package(
            &folder,
            image_template(&[("one", "moving.svg"), ("two", "plain.svg")]),
        );
        let images = panel_of(&package, small_keys()).template_images();
        let _ = std::fs::remove_dir_all(folder);

        assert_eq!(
            images.keys().collect::<Vec<_>>(),
            vec!["t1i0", "t1i0-still", "t1i1"]
        );
        let still = &images["t1i0-still"];
        assert!(still.starts_with("data:image/svg+xml;base64,"), "{still}");
        assert_ne!(still, &images["t1i0"]);
    }

    #[test]
    fn the_view_carries_icon_ids_and_hidden_labels() {
        let folder = image_folder(
            "icons",
            &[
                ("icon.png", png_header(2, 2, 1)),
                ("face.png", png_header(3, 1, 2)),
            ],
        );
        let yaml = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\npages:\n  - id: main\n    components:\n      - { id: fire, position: { row: 0, col: 0 }, keys: \"m\", label: \"Fire\", icon: \"icon.png\", hide_label: true }\n      - { id: face, position: { row: 0, col: 1 }, keys: \"m\", image: \"face.png\" }\nsidebar:\n  default_side: right\n  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\", icon: \"icon.png\" }\n";
        let panel = panel_of(&folder_package(&folder, yaml.to_string()), small_keys());

        let json = serde_json::to_value(panel.render()).unwrap();
        let fire = &json["view"]["page"]["components"][0];
        assert_eq!(fire["iconId"], "t1i0");
        assert_eq!(fire["hideLabel"], true);
        assert!(fire.get("imageId").is_none(), "{fire}");
        // A shown label and no icon are left out.
        let face = &json["view"]["page"]["components"][1];
        assert_eq!(face["imageId"], "t1i1");
        assert!(face.get("iconId").is_none(), "{face}");
        assert!(face.get("hideLabel").is_none(), "{face}");
        // The sidebar takes the icon too, by the same id.
        let lock = &json["sidebar"][0];
        assert_eq!(lock["iconId"], "t1i0");
        assert!(lock.get("hideLabel").is_none(), "{lock}");
        assert_eq!(
            panel.template_images().into_keys().collect::<Vec<_>>(),
            vec!["t1i0", "t1i1"]
        );
        assert!(!json.to_string().contains("data:"), "{json}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_named_icon_is_drawn_as_a_mask() {
        let folder = image_folder("named-icons", &[("off.png", png_header(2, 2, 1))]);
        let yaml = r#"schema_version: "1"
metadata: { game: WoW, version: "1", author: dev }
pages:
  - id: main
    components:
      - { id: fire, position: { row: 0, col: 0 }, keys: "m", label: "Fire", icon: "lucide:swords" }
      - { id: file, position: { row: 0, col: 1 }, keys: "m", label: "File", icon: "off.png" }
      - { id: mode, position: { row: 0, col: 2 }, keys: "f11", label: "Mode", show: { source: self.toggle, states: [{ value: on, icon: "lucide:swords" }, { value: off, icon: "off.png" }] } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock", icon: "lucide:lock" }
"#;
        let mut panel = panel_of(&folder_package(&folder, yaml.to_string()), small_keys());

        let fire = button_of(&panel, "fire");
        assert_eq!(fire["iconMask"], true, "{fire}");
        let swords = fire["iconId"].as_str().unwrap().to_string();
        let images = panel.template_images();
        let icon = plinth_domain::NamedIcon::parse("lucide:swords")
            .unwrap()
            .unwrap();
        let svg = plinth_infra::icon_library::svg(&icon).unwrap();
        assert_eq!(
            images[&swords],
            format!("data:image/svg+xml;base64,{}", data_uri::base64(svg))
        );
        // An icon from a file is an image, as before.
        let file = button_of(&panel, "file");
        assert!(file["iconId"].is_string(), "{file}");
        assert!(file.get("iconMask").is_none(), "{file}");
        // A face that changes the icon changes how it is drawn: the file
        // while off, the named icon, by the same id, while on.
        let off = button_of(&panel, "mode");
        assert_eq!(off["iconId"], file["iconId"]);
        assert!(off.get("iconMask").is_none(), "{off}");
        press_here(&mut panel, "mode").unwrap();
        let on = button_of(&panel, "mode");
        assert_eq!(on["iconId"], swords.as_str());
        assert_eq!(on["iconMask"], true, "{on}");
        // The sidebar too.
        let json = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(json["sidebar"][0]["iconMask"], true);
        assert!(!json.to_string().contains("data:"), "{json}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_view_carries_each_page_background_id() {
        let folder = image_folder(
            "backgrounds",
            &[
                ("root.png", png_header(4, 4, 1)),
                ("own.png", png_header(5, 5, 2)),
            ],
        );
        let yaml = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\nbackground: { image: \"root.png\" }\npages:\n  - id: main\n    components:\n      - { id: a, position: { row: 0, col: 0 }, keys: \"m\", image: \"own.png\" }\n  - id: page_2\n    background: { image: \"own.png\" }\n    components:\n      - { id: b, position: { row: 0, col: 0 }, keys: \"m\" }\nsidebar: { default_side: right, components: [] }\n";
        let mut panel = panel_of(&folder_package(&folder, yaml.to_string()), small_keys());

        let first = serde_json::to_value(panel.render()).unwrap();
        go_to(&mut panel, 1);
        let second = serde_json::to_value(panel.render()).unwrap();
        // The first page takes the default; the second, its own, by the
        // same id as the button image of the same file.
        assert_eq!(first["view"]["page"]["backgroundId"], "t1i0");
        assert_eq!(second["view"]["page"]["backgroundId"], "t1i1");
        assert_eq!(first["view"]["page"]["components"][0]["imageId"], "t1i1");
        assert_eq!(
            panel.template_images().into_keys().collect::<Vec<_>>(),
            vec!["t1i0", "t1i1"]
        );
        for json in [&first, &second] {
            assert!(!json.to_string().contains("data:"), "{json}");
        }
        // A page with no background has no `backgroundId` at all.
        let plain = shown(&panel_with(FOLDERS_TEMPLATE));
        assert!(plain.get("backgroundId").is_none(), "{plain}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_view_carries_the_panel_background_id() {
        let folder = image_folder(
            "panel-background",
            &[
                ("root.png", png_header(4, 4, 1)),
                ("panel.png", png_header(5, 5, 2)),
            ],
        );
        let yaml = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\nbackground: { image: \"root.png\" }\npanel_background: { image: \"panel.png\" }\npages:\n  - id: main\n    components:\n      - { id: a, position: { row: 0, col: 0 }, keys: \"m\" }\n  - id: page_2\n    components:\n      - { id: b, position: { row: 0, col: 0 }, keys: \"m\" }\nsidebar: { default_side: right, components: [] }\n";
        let mut panel = panel_of(&folder_package(&folder, yaml.to_string()), small_keys());

        let first = serde_json::to_value(panel.render()).unwrap();
        go_to(&mut panel, 1);
        let second = serde_json::to_value(panel.render()).unwrap();
        // The same on every page, next to the page's own background.
        for json in [&first, &second] {
            assert_eq!(json["panelBackgroundId"], "t1i1", "{json}");
            assert_eq!(json["view"]["page"]["backgroundId"], "t1i0", "{json}");
            assert!(!json.to_string().contains("data:"), "{json}");
        }
        // A template with none has no `panelBackgroundId` at all.
        let plain = serde_json::to_value(panel_with(FOLDERS_TEMPLATE).render()).unwrap();
        assert!(plain.get("panelBackgroundId").is_none(), "{plain}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_view_carries_the_sublabel() {
        let yaml = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\npages:\n  - id: main\n    components:\n      - { id: save, position: { row: 0, col: 0 }, keys: \"m\", label: \"Save\", sublabel: \"Ctrl+S\" }\n      - { id: plain, position: { row: 0, col: 1 }, keys: \"m\" }\nsidebar: { default_side: right, components: [] }\n";
        let json = serde_json::to_value(panel_with(yaml).render()).unwrap();

        let [save, plain] = [0, 1].map(|at| &json["view"]["page"]["components"][at]);
        assert_eq!(save["label"], "Save");
        assert_eq!(save["sublabel"], "Ctrl+S");
        // A button without one has no `sublabel` at all.
        assert!(plain.get("sublabel").is_none(), "{plain}");
    }

    #[test]
    fn the_view_carries_a_button_style() {
        let yaml = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\npages:\n  - id: main\n    components:\n      - { id: styled, position: { row: 0, col: 0 }, keys: \"m\", style: { color.button.background.rest: \"#7A1F2B\", color.button.text.rest: \"#ffffff\" } }\n      - { id: plain, position: { row: 0, col: 1 }, keys: \"m\" }\nsidebar: { default_side: right, components: [] }\ntheme:\n  color.button.background.rest: \"#1e1e2e\"\n";
        let json = serde_json::to_value(panel_with(yaml).render()).unwrap();

        // Only the tokens the style gives, and the icon and the sublabel
        // that follow its text, written as CSS like the theme.
        let styled = &json["view"]["page"]["components"][0];
        assert_eq!(
            styled["style"],
            serde_json::json!({
                "--plinth-color-button-background-rest": "#7a1f2b",
                "--plinth-color-button-text-rest": "#ffffff",
                // The icon and the sublabel follow the text the style gives.
                "--plinth-color-button-icon-rest": "#ffffff",
                "--plinth-color-button-secondary-text-rest": "#ffffff",
            })
        );
        // A button without one has no `style` at all, and the theme stays.
        let plain = &json["view"]["page"]["components"][1];
        assert!(plain.get("style").is_none(), "{plain}");
        assert_eq!(
            json["theme"]["--plinth-color-button-background-rest"],
            "#1e1e2e"
        );
    }

    // --- Following the displays ---

    #[test]
    fn show_for_display_keeps_the_saved_template() {
        let store = InMemoryConfigStore::new(prefs(SidebarSide::Right, Some("a")));
        let mut panel = panel_with_config(ONE_BUTTON_TEMPLATE, store);

        panel
            .show_for_display(
                PANEL_SIZE,
                Some("builtin:desktop/"),
                &single(&columns_template(3)),
            )
            .unwrap();

        assert_eq!(panel.template_name(), Some("builtin:desktop/"));
        assert_eq!(panel.last_template(), Some("a"));
        assert_eq!(panel.render().view.location.page_index, 0);
        assert_eq!(panel.render().view.page.components.len(), 3);
        assert_eq!(panel.config().saves(), 0);
        // The store does count: a choice the user makes is saved.
        panel.set_layout(Layout::FixedKeys);
        assert_eq!(panel.config().saves(), 1);
    }

    #[test]
    fn show_for_display_with_the_same_template_keeps_the_page() {
        let mut panel = panel_with(KEYS_TEMPLATE).named(Some("a".into()));
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        assert_eq!(panel.render().view.location.page_index, 1);
        let larger = PanelSize {
            width: 1200,
            height: 400,
        };

        panel
            .show_for_display(larger, Some("a"), &single(KEYS_TEMPLATE))
            .unwrap();

        assert_eq!(panel.render().view.location.page_index, 1);
        assert_eq!(panel.size(), larger);
        assert_eq!(panel.config().saves(), 0);
    }

    #[test]
    fn show_for_display_with_another_template_takes_the_size() {
        // Twenty columns need 1456px: they fit a display of 2560×1440, not
        // the 900×300 the panel has now.
        let mut panel = panel_with(ONE_BUTTON_TEMPLATE).named(Some("a".into()));
        let display = PanelSize {
            width: 2560,
            height: 1440,
        };

        panel
            .show_for_display(display, Some("big.yaml"), &single(&columns_template(20)))
            .unwrap();

        assert_eq!(panel.template_name(), Some("big.yaml"));
        assert_eq!(panel.size(), display);
        assert_eq!(panel.config().saves(), 0);
    }

    #[test]
    fn show_for_display_refuses_a_template_that_does_not_fit() {
        let mut panel = panel_with(KEYS_TEMPLATE).named(Some("a".into()));
        panel.navigate(&NavIntentDto::NextPage).unwrap();
        let before = serde_json::to_value(panel.render()).unwrap();
        let big = single(&columns_template(20));

        let result = panel.show_for_display(PANEL_SIZE, Some("big.yaml"), &big);
        // Nor at a size that is not the panel's: 1456px do not fit 1200.
        let larger = PanelSize {
            width: 1200,
            height: 400,
        };
        let again = panel.show_for_display(larger, Some("big.yaml"), &big);

        assert!(matches!(result, Err(NotShown::DoesNotFit(_))));
        assert!(matches!(again, Err(NotShown::DoesNotFit(_))));
        assert_eq!(panel.template_name(), Some("a"));
        assert_eq!(panel.size(), PANEL_SIZE);
        assert_eq!(panel.render().view.location.page_index, 1);
        assert_eq!(serde_json::to_value(panel.render()).unwrap(), before);
        assert_eq!(panel.config().saves(), 0);
    }

    // --- A held key ---

    /// `run` holds shift+W and `map` taps M; the lock is in the sidebar.
    const HOLD_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "shift+w", label: "Run" }
      - { id: map, position: { row: 0, col: 1 }, keys: "m", label: "Map" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    const SHIFT: ScanCode = ScanCode(42);
    const W: ScanCode = ScanCode(17);

    #[test]
    fn a_new_template_releases_what_is_held() {
        let mut panel = panel_with(HOLD_TEMPLATE);
        press_here(&mut panel, "run").unwrap();
        assert_eq!(
            panel.input().recorded(),
            vec![KeyEvent::down(SHIFT), KeyEvent::down(W)]
        );

        // Another template: the key and its modifier go up before it shows.
        panel
            .switch_template("folders.yaml", &single(FOLDERS_TEMPLATE))
            .unwrap();
        assert_eq!(
            panel.input().recorded(),
            vec![
                KeyEvent::down(SHIFT),
                KeyEvent::down(W),
                KeyEvent::up(W),
                KeyEvent::up(SHIFT),
            ]
        );
        // Nothing is held any more: going back sends nothing more.
        panel
            .switch_template("hold.yaml", &single(HOLD_TEMPLATE))
            .unwrap();
        assert_eq!(panel.input().recorded().len(), 4);
        // The same template for another display, kept on screen, holds on.
        press_here(&mut panel, "run").unwrap();
        panel
            .show_for_display(PANEL_SIZE, Some("hold.yaml"), &single(HOLD_TEMPLATE))
            .unwrap();
        assert_eq!(panel.input().recorded().len(), 6);
        // Another one for that display lets it go.
        panel
            .show_for_display(PANEL_SIZE, None, &single(FOLDERS_TEMPLATE))
            .unwrap();
        assert_eq!(
            panel.input().recorded()[6..],
            [KeyEvent::up(W), KeyEvent::up(SHIFT)]
        );
    }

    /// `run` of `HOLD_TEMPLATE`, but with `stop_on_key: false`.
    fn kept_on_key() -> String {
        HOLD_TEMPLATE.replace(
            r#"hold: "shift+w", label"#,
            r#"hold: "shift+w", stop_on_key: false, label"#,
        )
    }

    #[test]
    fn a_watched_hold_wakes_the_watcher() {
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let woken = |template: &str| {
            let mut panel = panel_with(template);
            let counter = Arc::clone(&wakes);
            panel.set_held_waker(Arc::new(move || {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }));
            panel
        };
        let count = || wakes.load(std::sync::atomic::Ordering::SeqCst);

        // A press that leaves a hold to watch wakes it…
        let mut panel = woken(HOLD_TEMPLATE);
        press_here(&mut panel, "map").unwrap();
        assert_eq!(count(), 0);
        press_here(&mut panel, "run").unwrap();
        assert_eq!(count(), 1);
        assert!(panel.watches_held_keys());
        // …the press that lets it go does not.
        press_here(&mut panel, "run").unwrap();
        assert_eq!(count(), 1);
        assert!(!panel.watches_held_keys());

        // A hold with `stop_on_key: false` has nothing to watch.
        let mut panel = woken(&kept_on_key());
        press_here(&mut panel, "run").unwrap();
        assert_eq!(count(), 1);
        assert!(!panel.watches_held_keys());
    }

    #[test]
    fn the_view_says_what_is_held() {
        let mut panel = panel_with(HOLD_TEMPLATE);
        let run = |panel: &TestPanel<InMemoryConfigStore>| {
            shown(panel)["components"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["id"] == "run")
                .unwrap()
                .clone()
        };
        let view = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(view["effects"]["hold"], "glow");
        assert_eq!(run(&panel)["actionKind"], "hold");
        // Nothing held: no `active`.
        assert_eq!(run(&panel).get("active"), None);

        // Held: the answer of the press says so, and only of that button.
        let answer = serde_json::to_value(answer_here(&mut panel, "run").unwrap().view).unwrap();
        let components = answer["view"]["page"]["components"].as_array().unwrap();
        assert_eq!(
            components[0]["active"],
            serde_json::json!({ "kind": "hold" })
        );
        assert_eq!(components[1].get("active"), None);
        assert_eq!(run(&panel)["active"], serde_json::json!({ "kind": "hold" }));

        // Let go: no `active` again.
        answer_here(&mut panel, "run").unwrap();
        assert_eq!(run(&panel).get("active"), None);

        // Held, then the lock: let go too.
        answer_here(&mut panel, "run").unwrap();
        answer_here(&mut panel, "lock").unwrap();
        assert_eq!(run(&panel).get("active"), None);

        // A template's `effects.hold` reaches the view.
        let none = HOLD_TEMPLATE.replace("sidebar:", "effects: { hold: none }\nsidebar:");
        let panel = panel_with(&none);
        let view = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(view["effects"]["hold"], "none");
    }

    /// `farm` loops F every second on its tap, `spin` loops Q every 50 ms
    /// on its double tap with M on its tap, and the lock.
    const LOOP_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: farm, position: { row: 0, col: 0 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }
      - { id: spin, position: { row: 0, col: 1 }, keys: "m", double_tap: { loop: { keys: "q", every_ms: 50 } }, label: "Spin" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    #[test]
    fn the_view_says_what_loops() {
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel_with(LOOP_TEMPLATE);
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        let button = |panel: &TestPanel<InMemoryConfigStore>, id: &str| {
            shown(panel)["components"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["id"] == id)
                .unwrap()
                .clone()
        };
        let view = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(view["effects"]["loop"], "pulse");
        // A loop's body is steps to the view: never its keys.
        assert_eq!(button(&panel, "farm")["actionKind"], "steps");
        assert_eq!(button(&panel, "farm").get("active"), None);

        // Started: the answer says so, with its period, and only of that button;
        // the background got it, and the panel sent nothing itself.
        let answer = serde_json::to_value(answer_here(&mut panel, "farm").unwrap().view).unwrap();
        let components = answer["view"]["page"]["components"].as_array().unwrap();
        assert_eq!(
            components[0]["active"],
            serde_json::json!({ "kind": "loop", "everyMs": 1000 })
        );
        assert_eq!(components[1].get("active"), None);
        assert_eq!(background.started().len(), 1);
        assert_eq!(panel.input().recorded(), vec![]);

        // Started by a double tap, the period is that loop's.
        let seen = panel.render().view.key;
        panel
            .answer_press("spin", &seen, false, Gesture::DoubleTap)
            .unwrap();
        assert_eq!(
            button(&panel, "spin")["active"],
            serde_json::json!({ "kind": "loop", "everyMs": 50 })
        );

        // A tap stops it; the lock stops the other.
        answer_here(&mut panel, "spin").unwrap();
        assert_eq!(button(&panel, "spin").get("active"), None);
        answer_here(&mut panel, "lock").unwrap();
        assert_eq!(button(&panel, "farm").get("active"), None);
        assert_eq!(
            background.stopped(),
            vec![ComponentId::new("spin"), ComponentId::new("farm")]
        );
        assert_eq!(panel.input().recorded(), vec![]);

        // A loop that failed on its own is forgotten, once; nothing else is.
        answer_here(&mut panel, "lock").unwrap();
        answer_here(&mut panel, "farm").unwrap();
        assert!(!panel.loop_failed(&ComponentId::new("spin")));
        assert!(panel.loop_failed(&ComponentId::new("farm")));
        assert_eq!(button(&panel, "farm").get("active"), None);
        assert!(!panel.loop_failed(&ComponentId::new("farm")));

        // A new template stops what loops.
        answer_here(&mut panel, "farm").unwrap();
        panel
            .switch_template("folders.yaml", &single(FOLDERS_TEMPLATE))
            .unwrap();
        assert_eq!(background.stopped().len(), 3);

        // A template's `effects.loop` reaches the view.
        let glow = LOOP_TEMPLATE.replace("sidebar:", "effects: { loop: glow }\nsidebar:");
        let view = serde_json::to_value(panel_with(&glow).render()).unwrap();
        assert_eq!(view["effects"]["loop"], "glow");
    }

    /// `zoom` repeats Q every 120 ms, `farm` loops F every second, and the lock.
    const REPEAT_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: zoom, position: { row: 0, col: 0 }, repeat: { keys: "q", every_ms: 120 }, label: "Zoom" }
      - { id: farm, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    #[test]
    fn the_view_says_what_repeats() {
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel_with(REPEAT_TEMPLATE);
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        let button = |panel: &TestPanel<InMemoryConfigStore>, id: &str| {
            shown(panel)["components"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["id"] == id)
                .unwrap()
                .clone()
        };
        // Only a repeat says so, so the UI presses it as the pointer goes
        // down; its keys are keys to the view.
        assert_eq!(button(&panel, "zoom")["repeats"], true);
        assert_eq!(button(&panel, "zoom")["actionKind"], "keys");
        assert_eq!(button(&panel, "farm").get("repeats"), None);

        // Down: running, with its period, and nothing sent by the panel itself.
        let seen = panel.render().view.key;
        let answer = panel
            .answer_press("zoom", &seen, false, Gesture::Down)
            .unwrap();
        let answer = serde_json::to_value(answer.view).unwrap();
        assert_eq!(
            answer["view"]["page"]["components"][0]["active"],
            serde_json::json!({ "kind": "repeat", "everyMs": 120 })
        );
        assert_eq!(panel.input().recorded(), vec![]);

        // Released: the view after says it stopped; a release on a loop
        // stops nothing.
        answer_here(&mut panel, "farm").unwrap();
        let view = serde_json::to_value(panel.answer_release("zoom")).unwrap();
        assert_eq!(view["view"]["page"]["components"][0].get("active"), None);
        panel.answer_release("farm");
        assert_eq!(
            button(&panel, "farm")["active"],
            serde_json::json!({ "kind": "loop", "everyMs": 1000 })
        );
        assert_eq!(background.stopped(), vec![ComponentId::new("zoom")]);

        // `stop_repeats` stops every repeat, and says whether one ran.
        let seen = panel.render().view.key;
        panel
            .answer_press("zoom", &seen, false, Gesture::Down)
            .unwrap();
        assert!(panel.stop_repeats());
        assert!(!panel.stop_repeats());
        assert_eq!(button(&panel, "zoom").get("active"), None);
        assert!(button(&panel, "farm").get("active").is_some());

        // A tap, as Enter or Space, sends its keys once and starts nothing.
        answer_here(&mut panel, "zoom").unwrap();
        assert_eq!(panel.input().recorded().len(), 2);
        assert_eq!(background.started().len(), 3);
    }

    /// The built-in `desktop/`, with its icons.
    fn desktop() -> TemplatePackage {
        plinth_infra::template_dir::TemplateDir::new(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates"),
        )
        .read("desktop/")
        .unwrap()
    }

    /// 2026-12-10 at 13:05:09.
    fn five_past_one() -> plinth_domain::LocalTime {
        plinth_domain::LocalTime {
            year: 2026,
            month: 12,
            day: 10,
            hour: 13,
            minute: 5,
            second: 9,
        }
    }

    /// A page `system` with the time, the date, the CPU load, red above 80,
    /// and the memory in use, red above 85, in percent and in GB.
    const SYSTEM_TEMPLATE: &str = r##"
schema_version: "1"
metadata: { game: "Windows", version: "system", author: "plinth" }
pages:
  - id: system
    components:
      - { id: clock, position: { row: 0, col: 0 }, label: "{value}", show: { source: clock } }
      - { id: date, position: { row: 0, col: 1 }, label: "{value}", show: { source: clock, params: { format: "dd/MM/yyyy" }, every_ms: 60000 } }
      - { id: cpu, position: { row: 0, col: 2 }, label: "CPU {value}%", show: { source: system.cpu, states: [{ when: { above: 80 }, style: { color.button.background.rest: "#7a1f1f" } }] } }
      - { id: memory, position: { row: 0, col: 3 }, label: "RAM {value}%", show: { source: system.memory, states: [{ when: { above: 85 }, style: { color.button.background.rest: "#7a1f1f" } }] } }
      - { id: memory_gb, position: { row: 0, col: 4 }, label: "{value} GB", show: { source: system.memory, params: { unit: gb } } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

    /// The panel on the page of [`SYSTEM_TEMPLATE`], reading from `readings`.
    fn on_system(
        readings: &Arc<plinth_application::testing::FakeReadings>,
    ) -> TestPanel<InMemoryConfigStore> {
        let mut panel = panel_with(SYSTEM_TEMPLATE);
        panel.set_readings(Arc::clone(readings) as Arc<dyn SystemReadings>);
        panel
    }

    /// The panel on `desktop/`'s page `home`, reading from `readings`, its
    /// launchers shown, with the widgets of Plinth.
    fn on_home(
        readings: &Arc<plinth_application::testing::FakeReadings>,
    ) -> TestPanel<InMemoryConfigStore> {
        let mut panel = panel_of(&desktop(), small_keys());
        panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        panel.set_widgets(Arc::new(plinth_infra::plugins::WasmWidgets::builtin(&repo)));
        panel.set_readings(Arc::clone(readings) as Arc<dyn SystemReadings>);
        panel
    }

    fn open_folder<S: ConfigStore>(panel: &mut TestPanel<S>, folder: &str) {
        panel
            .answer_navigate(&NavIntentDto::OpenFolder {
                folder: folder.into(),
            })
            .unwrap();
    }

    fn back<S: ConfigStore>(panel: &mut TestPanel<S>) {
        panel.answer_navigate(&NavIntentDto::Back).unwrap();
    }

    /// The button `id` of the page on screen, as the UI reads it.
    fn button_of<S: ConfigStore>(panel: &TestPanel<S>, id: &str) -> serde_json::Value {
        shown(panel)["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap_or_else(|| panic!("`{id}` is not on screen"))
            .clone()
    }

    #[test]
    fn the_system_page_shows_the_time_and_the_date() {
        let readings = Arc::new(plinth_application::testing::FakeReadings::at(
            five_past_one(),
        ));
        let mut panel = on_system(&readings);
        // Not read yet: a dash, and nothing to press.
        let clock = button_of(&panel, "clock");
        assert_eq!(clock["label"], "\u{2013}");
        assert_eq!(clock["actionKind"], "none");
        assert_eq!(clock["appAction"], serde_json::Value::Null);
        assert_eq!(clock["enabled"], false);

        assert!(panel.read_due(Instant::now()));

        assert_eq!(button_of(&panel, "clock")["label"], "13:05");
        assert_eq!(button_of(&panel, "date")["label"], "10/12/2026");
        // One reading of the clock for both, and no key sent.
        assert_eq!(readings.local_time_calls(), 1);
        assert_eq!(panel.input().recorded(), vec![]);
        // A tap on it sends nothing either.
        let answer = answer_here(&mut panel, "clock").unwrap();
        assert_eq!(answer.view.transition, "none");
        assert_eq!(panel.input().recorded(), vec![]);
    }

    #[test]
    fn only_the_buttons_on_screen_are_read_when_due() {
        let readings = Arc::new(plinth_application::testing::FakeReadings::at(
            five_past_one(),
        ));
        let mut panel = on_home(&readings);
        let start = Instant::now();
        // In the folder `windows`, nothing shows a source: nothing is read,
        // though `home` below it does.
        open_folder(&mut panel, "windows");
        assert_eq!(panel.render().view.key, "windows/main");
        assert!(!panel.read_due(start));
        assert_eq!(
            (
                readings.local_time_calls(),
                readings.cpu_load_calls(),
                readings.memory_calls()
            ),
            (0, 0, 0)
        );

        // Back on `home`: the time, the CPU and the memory.
        back(&mut panel);
        assert!(panel.read_due(start));
        assert_eq!(
            (
                readings.local_time_calls(),
                readings.cpu_load_calls(),
                readings.memory_calls()
            ),
            (1, 1, 1)
        );
        assert_eq!(button_of(&panel, "clock")["label"], "13:05");
        // Within the clock's second, nothing is due.
        assert!(!panel.read_due(start + Duration::from_millis(999)));
        assert_eq!(readings.local_time_calls(), 1);
        // At it, the clock is read, and the same minute changes nothing.
        assert!(!panel.read_due(start + Duration::from_millis(1000)));
        assert_eq!(readings.local_time_calls(), 2);
    }

    #[test]
    fn a_new_template_reads_its_buttons_at_once() {
        let readings = Arc::new(plinth_application::testing::FakeReadings::at(
            five_past_one(),
        ));
        let mut panel = on_system(&readings);
        let start = Instant::now();
        assert!(panel.read_due(start));

        panel
            .switch_template("system.yaml", &single(SYSTEM_TEMPLATE))
            .unwrap();
        // Nothing read on the new template, though the time is the same.
        assert_eq!(button_of(&panel, "clock")["label"], "\u{2013}");
        assert!(panel.read_due(start + Duration::from_millis(1)));
        assert_eq!(readings.local_time_calls(), 2);
        assert_eq!(button_of(&panel, "clock")["label"], "13:05");
        assert_eq!(button_of(&panel, "date")["label"], "10/12/2026");
    }

    #[test]
    fn new_launchers_keep_what_was_read() {
        let readings = Arc::new(plinth_application::testing::FakeReadings::at(
            five_past_one(),
        ));
        let mut panel = on_home(&readings);
        panel.read_due(Instant::now());
        // In `games`, which only opens launchers: hiding them takes it, and
        // the panel goes home.
        open_folder(&mut panel, "games");
        assert!(panel.set_launchers(Arc::new(NoLaunchers)));
        assert_eq!(panel.render().view.key, "root/home");
        assert_eq!(button_of(&panel, "clock")["label"], "13:05");
    }

    /// `cpu` has colours of its own at rest, not the theme's, and others in its alarm, which is at
    /// 80 and not over it, as the other meters have it. A tap opens the Task Manager in both.
    #[test]
    fn the_cpu_turns_red_at_eighty() {
        let task_manager = {
            let mut panel = in_desktop_folder("windows");
            press_here(&mut panel, "task_manager").unwrap();
            panel.input().recorded()
        };
        assert!(!task_manager.is_empty());
        let red = serde_json::json!("#5e1409");
        for (load, is_red) in [(10, false), (79, false), (80, true), (90, true)] {
            let readings = Arc::new(plinth_application::testing::FakeReadings::new());
            readings.set_cpu_load(Ok(Some(load)));
            let mut panel = on_home(&readings);
            assert!(panel.read_due(Instant::now()));
            assert_eq!(panel.render().view.key, "root/home");
            let cpu = button_of(&panel, "cpu");
            assert_eq!(cpu["label"], "CPU", "{load}");
            assert_eq!(cpu["widget"]["value"]["text"], load.to_string());
            let background = &cpu["style"]["--plinth-color-button-background-rest"];
            assert!(background.is_string(), "{load}: {background}");
            assert_eq!(*background == red, is_red, "{load}: {background}");
            assert_eq!(cpu["actionKind"], "keys", "{load}");
            press_here(&mut panel, "cpu").unwrap();
            assert_eq!(panel.input().recorded(), task_manager, "{load}");
        }
    }

    #[test]
    fn a_face_gives_the_keys_its_tap_sends() {
        // `cpu` sends M, and Ctrl+Shift+Esc above 80.
        let mut panel = panel_with(
            r##"
schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - id: cpu
        position: { row: 0, col: 0 }
        keys: "m"
        label: "CPU {value}%"
        show:
          source: system.cpu
          states:
            - when: { above: 80 }
              keys: "ctrl+shift+esc"
              style: { color.button.background.rest: "#7a1f1f" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##,
        );
        let readings = Arc::new(plinth_application::testing::FakeReadings::new());
        panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);
        readings.set_cpu_load(Ok(Some(90)));
        assert!(panel.read_due(Instant::now()));
        let cpu = button_of(&panel, "cpu");
        assert_eq!(cpu["actionKind"], "keys");
        assert_eq!(cpu["appAction"], serde_json::Value::Null);
        assert_eq!(cpu["repeats"], serde_json::Value::Null);
        assert_eq!(cpu["enabled"], true);
        press_here(&mut panel, "cpu").unwrap();
        let sent = panel.input().recorded();
        assert!(sent.contains(&KeyEvent::down(ScanCode(1))), "{sent:?}");
        assert!(!sent.contains(&KeyEvent::down(ScanCode(50))), "{sent:?}");
    }

    #[test]
    fn each_source_is_read_every_its_own_time() {
        let readings = Arc::new(plinth_application::testing::FakeReadings::at(
            five_past_one(),
        ));
        let mut panel = on_system(&readings);
        let start = Instant::now();
        assert!(panel.read_due(start));
        assert_eq!(button_of(&panel, "date")["label"], "10/12/2026");

        // Midnight passes: the clock reads it a second later; the date, read
        // every minute, does not yet.
        let next_day = plinth_domain::LocalTime {
            day: 11,
            hour: 0,
            minute: 0,
            second: 1,
            ..five_past_one()
        };
        readings.set_time(Some(next_day));
        assert!(panel.read_due(start + Duration::from_millis(1000)));
        assert_eq!(button_of(&panel, "clock")["label"], "00:00");
        assert_eq!(button_of(&panel, "date")["label"], "10/12/2026");
        assert!(!panel.read_due(start + Duration::from_millis(59_999)));
        assert_eq!(button_of(&panel, "date")["label"], "10/12/2026");
        // At its minute, it does.
        assert!(panel.read_due(start + Duration::from_millis(60_000)));
        assert_eq!(button_of(&panel, "date")["label"], "11/12/2026");
    }

    #[test]
    fn a_button_of_the_sidebar_that_shows_is_read() {
        let mut panel = panel_with(
            r#"
schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: clock, position: { row: 1, col: 0 }, label: "{value}", show: { source: clock } }
"#,
        );
        let readings = Arc::new(plinth_application::testing::FakeReadings::at(
            five_past_one(),
        ));
        panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);

        assert!(panel.read_due(Instant::now()));

        assert_eq!(readings.local_time_calls(), 1);
        let sidebar = serde_json::to_value(panel.render()).unwrap()["sidebar"].clone();
        let clock = sidebar
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "clock")
            .unwrap()
            .clone();
        assert_eq!(clock["label"], "13:05");
        assert_eq!(panel.input().recorded(), vec![]);
    }

    /// The panel in the folder `folder` of `desktop/`, its launchers shown.
    fn in_desktop_folder(folder: &str) -> TestPanel<InMemoryConfigStore> {
        let mut panel = panel_of(&desktop(), small_keys());
        panel.set_launchers(Arc::new(ShowAllLaunchers::new()));
        open_folder(&mut panel, folder);
        panel
    }

    /// The label `full_screen` shows.
    fn full_screen_label<S: ConfigStore>(panel: &TestPanel<S>) -> serde_json::Value {
        button_of(panel, "full_screen")["label"].clone()
    }

    #[test]
    fn full_screen_switches_with_each_tap() {
        let f11 = vec![KeyEvent::down(ScanCode(87)), KeyEvent::up(ScanCode(87))];
        let mut panel = in_desktop_folder("browser");
        assert_eq!(full_screen_label(&panel), "Full screen");

        press_here(&mut panel, "full_screen").unwrap();
        assert_eq!(panel.input().recorded(), f11);
        assert_eq!(full_screen_label(&panel), "Exit full screen");
        // It keeps its icon, and its tap, in both states.
        assert!(button_of(&panel, "full_screen")["iconId"].is_string());
        assert_eq!(button_of(&panel, "full_screen")["actionKind"], "keys");

        press_here(&mut panel, "full_screen").unwrap();
        assert_eq!(panel.input().recorded(), [f11.clone(), f11].concat());
        assert_eq!(full_screen_label(&panel), "Full screen");

        // In Spanish.
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        assert_eq!(full_screen_label(&panel), "Pantalla completa");
        press_here(&mut panel, "full_screen").unwrap();
        assert_eq!(full_screen_label(&panel), "Pantalla normal");
    }

    #[test]
    fn a_toggle_stays_on_across_pages_and_new_launchers() {
        let mut panel = in_desktop_folder("browser");
        press_here(&mut panel, "full_screen").unwrap();

        // Another folder and back.
        back(&mut panel);
        open_folder(&mut panel, "windows");
        back(&mut panel);
        open_folder(&mut panel, "browser");
        assert_eq!(full_screen_label(&panel), "Exit full screen");

        // In `games`, which only opens launchers: hiding them takes it, and
        // the panel goes home.
        back(&mut panel);
        open_folder(&mut panel, "games");
        assert!(panel.set_launchers(Arc::new(NoLaunchers)));
        assert_eq!(panel.render().view.key, "root/home");
        open_folder(&mut panel, "browser");
        assert_eq!(full_screen_label(&panel), "Exit full screen");
    }

    #[test]
    fn a_new_template_starts_a_toggle_off() {
        let mut panel = in_desktop_folder("browser");
        press_here(&mut panel, "full_screen").unwrap();
        assert_eq!(full_screen_label(&panel), "Exit full screen");

        panel
            .switch_template("builtin:desktop/", &desktop())
            .unwrap();
        open_folder(&mut panel, "browser");
        assert_eq!(full_screen_label(&panel), "Full screen");
    }

    #[test]
    fn a_toggle_is_never_read() {
        let readings = Arc::new(plinth_application::testing::FakeReadings::at(
            five_past_one(),
        ));
        let mut panel = in_desktop_folder("browser");
        panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);
        press_here(&mut panel, "full_screen").unwrap();

        let start = Instant::now();
        assert!(!panel.read_due(start));
        assert!(!panel.read_due(start + Duration::from_millis(60_000)));
        assert_eq!(
            (
                readings.local_time_calls(),
                readings.cpu_load_calls(),
                readings.memory_calls()
            ),
            (0, 0, 0)
        );
        assert_eq!(full_screen_label(&panel), "Exit full screen");
    }

    #[test]
    fn a_face_says_its_label_in_the_language_of_windows() {
        let mut panel = panel_with(
            r##"
schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - id: cpu
        position: { row: 0, col: 0 }
        label: "CPU {value}%"
        languages: { es: { label: "Procesador {value}%" } }
        show:
          source: system.cpu
          states:
            - when: { above: 80 }
              label: "Hot {value}%"
              languages: { es: { label: "Caliente {value}%" } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##,
        );
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        let readings = Arc::new(plinth_application::testing::FakeReadings::new());
        panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);

        readings.set_cpu_load(Ok(Some(90)));
        let start = Instant::now();
        assert!(panel.read_due(start));
        assert_eq!(button_of(&panel, "cpu")["label"], "Caliente 90%");

        readings.set_cpu_load(Ok(Some(10)));
        assert!(panel.read_due(start + Duration::from_millis(2000)));
        assert_eq!(button_of(&panel, "cpu")["label"], "Procesador 10%");

        // In English, the face's own.
        panel.set_languages(languages(&["en-US"]), first(&["en-US"]));
        readings.set_cpu_load(Ok(Some(90)));
        assert!(panel.read_due(start + Duration::from_millis(4000)));
        assert_eq!(button_of(&panel, "cpu")["label"], "Hot 90%");
    }

    #[test]
    fn the_panel_says_whether_it_is_locked() {
        let mut panel = panel_with(KEYS_TEMPLATE);
        assert!(!panel.is_locked());
        press_here(&mut panel, "lock").unwrap();
        assert!(panel.is_locked());
        press_here(&mut panel, "lock").unwrap();
        assert!(!panel.is_locked());

        // A new template starts unlocked.
        press_here(&mut panel, "lock").unwrap();
        panel
            .switch_template("folders.yaml", &single(FOLDERS_TEMPLATE))
            .unwrap();
        assert!(!panel.is_locked());
    }

    #[test]
    fn a_press_says_whether_it_changed_the_lock() {
        let mut panel = panel_with(&with_switch_side(FOLDERS_TEMPLATE));
        let changes = |panel: &mut TestPanel<InMemoryConfigStore>, id: &str| {
            answer_here(panel, id).unwrap().lock_changed
        };
        assert!(changes(&mut panel, "lock"));
        assert!(changes(&mut panel, "lock"));
        assert!(!changes(&mut panel, "switch_side"));
    }

    // --- A template that comes back by itself ---

    /// Three pages; the sidebar opens the folder `tools`, of two pages, whose
    /// second has the button `mute`, which switches.
    const LEFT_TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: first
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
  - id: second
    components:
      - { id: browser, position: { row: 0, col: 0 }, keys: "b", label: "Browser" }
  - id: third
    components:
      - { id: jump, position: { row: 0, col: 0 }, keys: "j", label: "Jump" }
folders:
  - id: tools
    after_press: stay
    pages:
      - id: one
        components:
          - { id: hammer, position: { row: 0, col: 0 }, keys: "h", label: "Hammer" }
          - { id: one_back, position: { row: 0, col: 1 }, action: "app.back", label: "Back" }
      - id: two
        components:
          - { id: mute, position: { row: 0, col: 0 }, keys: "n", label: "Mute", show: { source: self.toggle, states: [{ value: on, label: "Unmute" }] } }
          - { id: two_back, position: { row: 0, col: 1 }, action: "app.back", label: "Back" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: tools, position: { row: 1, col: 0 }, action: "app.open_folder:tools", label: "Tools" }
"#;

    /// [`LEFT_TEMPLATE`] on screen as `left.yaml`, just opened.
    fn left_panel() -> TestPanel<InMemoryConfigStore> {
        panel_with(LEFT_TEMPLATE).named(Some("left.yaml".into()))
    }

    /// The template `yaml` comes up as `name` by itself.
    fn bring<S: ConfigStore>(panel: &mut TestPanel<S>, name: &str, yaml: &str) {
        panel.show_for_app(Some(name), &single(yaml)).unwrap();
        assert_eq!(panel.template_name(), Some(name));
    }

    /// The application is left, and the panel shows another template.
    fn leave<S: ConfigStore>(panel: &mut TestPanel<S>) {
        bring(panel, "other.yaml", ONE_BUTTON_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 0);
    }

    fn view_key<S: ConfigStore>(panel: &TestPanel<S>) -> String {
        panel.render().view.key
    }

    #[test]
    fn a_template_comes_back_as_it_was_left() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        press_here(&mut panel, "tools").unwrap();
        go_to(&mut panel, 1);
        press_here(&mut panel, "mute").unwrap();
        assert_eq!(view_key(&panel), "tools/two");
        assert_eq!(button_of(&panel, "mute")["label"], "Unmute");
        let generation = panel.render().generation;

        leave(&mut panel);
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);

        assert_eq!(view_key(&panel), "tools/two");
        assert_eq!(button_of(&panel, "mute")["label"], "Unmute");
        // It is new for the UI all the same, which asks for its images again.
        assert_eq!(panel.render().generation, generation + 2);
        // Under the folder, the page it was opened over.
        back(&mut panel);
        assert_eq!(dots(&panel), ("root/third".into(), 2, 3));

        // The next time it is how it was left then, not the first time.
        go_to_page(&mut panel, "second");
        leave(&mut panel);
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(dots(&panel), ("root/second".into(), 1, 3));

        // It was no choice of the user's, and took no other size.
        assert_eq!(panel.last_template(), None);
        assert_eq!(panel.config().saves(), 0);
        assert_eq!(panel.size(), PANEL_SIZE);
    }

    fn go_to_page<S: ConfigStore>(panel: &mut TestPanel<S>, page: &str) {
        let intent = NavIntentDto::GoToPage { page: page.into() };
        panel.navigate(&intent).unwrap();
    }

    #[test]
    fn each_template_keeps_its_own_place() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 0);
        go_to(&mut panel, 1);
        leave(&mut panel);

        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 2);
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 1);
        // The same template under another name is another one.
        bring(&mut panel, "copy.yaml", LEFT_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 0);
    }

    #[test]
    fn the_embedded_template_is_not_kept() {
        let mut panel = panel_with(LEFT_TEMPLATE);
        go_to(&mut panel, 2);
        leave(&mut panel);

        panel.show_for_app(None, &single(LEFT_TEMPLATE)).unwrap();

        assert_eq!(panel.template_name(), None);
        assert_eq!(view_key(&panel), "root/first");
    }

    #[test]
    fn what_ran_does_not_start_again() {
        // `run` holds shift+W and `farm` loops F every second.
        let yaml = HOLD_TEMPLATE.replace(
            r#"{ id: map, position: { row: 0, col: 1 }, keys: "m", label: "Map" }"#,
            r#"{ id: farm, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }"#,
        );
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel_with(&yaml).named(Some("left.yaml".into()));
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        press_here(&mut panel, "run").unwrap();
        press_here(&mut panel, "farm").unwrap();
        let down = [KeyEvent::down(SHIFT), KeyEvent::down(W)];
        let up = [KeyEvent::up(W), KeyEvent::up(SHIFT)];
        assert_eq!(panel.input().recorded(), down);
        assert_eq!(background.started().len(), 1);

        // Leaving lets go of all of it, and coming back sends nothing.
        leave(&mut panel);
        assert_eq!(panel.input().recorded(), [down, up].concat());
        assert_eq!(background.stopped(), vec![ComponentId::new("farm")]);
        bring(&mut panel, "left.yaml", &yaml);
        assert_eq!(panel.input().recorded(), [down, up].concat());
        assert_eq!(background.started().len(), 1);
        assert!(!panel.watches_held_keys());
        for id in ["run", "farm"] {
            assert_eq!(button_of(&panel, id).get("active"), None, "{id}");
        }

        // A tap holds it again: it was not taken for held.
        press_here(&mut panel, "run").unwrap();
        assert_eq!(panel.input().recorded(), [down, up, down].concat());
    }

    #[test]
    fn a_template_comes_back_unlocked() {
        let mut panel = left_panel();
        go_to(&mut panel, 1);
        press_here(&mut panel, "lock").unwrap();
        leave(&mut panel);
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert!(!panel.is_locked());
        assert_eq!(view_key(&panel), "root/second");
    }

    #[test]
    fn what_was_read_is_read_again() {
        let readings = Arc::new(plinth_application::testing::FakeReadings::new());
        readings.set_cpu_load(Ok(Some(90)));
        let mut panel = on_system(&readings).named(Some("left.yaml".into()));
        let unread = button_of(&panel, "cpu")["label"].clone();
        let start = Instant::now();
        assert!(panel.read_due(start));
        assert_eq!(button_of(&panel, "cpu")["label"], "CPU 90%");

        leave(&mut panel);
        bring(&mut panel, "left.yaml", SYSTEM_TEMPLATE);
        assert_eq!(button_of(&panel, "cpu")["label"], unread);
        // At once, not when it was due.
        readings.set_cpu_load(Ok(Some(10)));
        assert!(panel.read_due(start));
        assert_eq!(button_of(&panel, "cpu")["label"], "CPU 10%");
    }

    /// [`LEFT_TEMPLATE`] without its page `id`, whose one button is `button`.
    fn without_page(id: &str, button: &str) -> String {
        let start = LEFT_TEMPLATE.find(&format!("  - id: {id}\n")).unwrap();
        let line = LEFT_TEMPLATE.find(&format!("{{ id: {button},")).unwrap();
        let end = line + LEFT_TEMPLATE[line..].find('\n').unwrap() + 1;
        [&LEFT_TEMPLATE[..start], &LEFT_TEMPLATE[end..]].concat()
    }

    #[test]
    fn a_gone_page_starts_over() {
        // The template was edited meanwhile, and the page is not there.
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        leave(&mut panel);
        bring(&mut panel, "left.yaml", &without_page("third", "jump"));
        assert_eq!(dots(&panel), ("root/first".into(), 0, 2));

        // Another one gone takes nothing from it.
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        leave(&mut panel);
        bring(&mut panel, "left.yaml", &without_page("second", "browser"));
        assert_eq!(dots(&panel), ("root/third".into(), 1, 2));

        // The folder is still there, but not the page it was opened over: all
        // of it starts over, the buttons that switch too.
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        press_here(&mut panel, "tools").unwrap();
        go_to(&mut panel, 1);
        press_here(&mut panel, "mute").unwrap();
        leave(&mut panel);
        bring(&mut panel, "left.yaml", &without_page("third", "jump"));
        assert_eq!(dots(&panel), ("root/first".into(), 0, 2));
        press_here(&mut panel, "tools").unwrap();
        go_to(&mut panel, 1);
        assert_eq!(button_of(&panel, "mute")["label"], "Mute");
    }

    #[test]
    fn a_page_gone_with_its_launchers_starts_over() {
        let mut panel = panel_with(GONE_PAGE_TEMPLATE).named(Some("left.yaml".into()));
        panel.set_launchers(launchers_of(&[("notes", true)]));
        go_to(&mut panel, 1);
        assert_eq!(dots(&panel), ("root/apps".into(), 1, 3));
        leave(&mut panel);
        panel.set_launchers(launchers_of(&[]));
        bring(&mut panel, "left.yaml", GONE_PAGE_TEMPLATE);
        assert_eq!(dots(&panel), ("root/main".into(), 0, 2));
    }

    #[test]
    fn a_pick_starts_over() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        leave(&mut panel);
        panel
            .switch_template("left.yaml", &single(LEFT_TEMPLATE))
            .unwrap();
        assert_eq!(view_key(&panel), "root/first");

        // One left by a pick is not kept, nor is where it was before that.
        go_to(&mut panel, 2);
        leave(&mut panel);
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(view_key(&panel), "root/third");
        go_to_page(&mut panel, "second");
        panel
            .switch_template("other.yaml", &single(ONE_BUTTON_TEMPLATE))
            .unwrap();
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(view_key(&panel), "root/first");
    }

    #[test]
    fn a_place_forgotten_does_not_come_back_later() {
        // Kept once, then put by hand or by the displays, and taken away by
        // hand, which keeps nothing.
        for by_hand in [true, false] {
            let mut panel = left_panel();
            go_to(&mut panel, 2);
            leave(&mut panel);
            let package = single(LEFT_TEMPLATE);
            if by_hand {
                panel.switch_template("left.yaml", &package).unwrap();
            } else {
                panel
                    .show_for_display(PANEL_SIZE, Some("left.yaml"), &package)
                    .unwrap();
            }
            panel
                .switch_template("other.yaml", &single(ONE_BUTTON_TEMPLATE))
                .unwrap();
            bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
            assert_eq!(view_key(&panel), "root/first", "by hand: {by_hand}");
        }
    }

    #[test]
    fn a_confirmed_change_starts_over() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        go_to(&mut panel, 1);
        leave(&mut panel);

        // Confirmed, and one that was never on screen is no trouble.
        panel.forget_left("left.yaml");
        panel.forget_left("never.yaml");

        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(view_key(&panel), "root/first");
        // Only that one is forgotten.
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 1);
    }

    #[test]
    fn the_side_is_the_one_of_now() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        assert_eq!(panel.render().sidebar_side, "right");
        leave(&mut panel);
        panel.set_sidebar_side(SidebarSide::Left);

        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(panel.render().sidebar_side, "left");
        assert_eq!(view_key(&panel), "root/third");

        // And back again.
        panel.set_sidebar_side(SidebarSide::Right);
        leave(&mut panel);
        assert_eq!(panel.render().sidebar_side, "right");
    }

    #[test]
    fn show_for_app_with_the_same_template_changes_nothing() {
        let mut panel = panel_with(HOLD_TEMPLATE).named(Some("hold.yaml".into()));
        press_here(&mut panel, "run").unwrap();
        press_here(&mut panel, "lock").unwrap();
        press_here(&mut panel, "run").unwrap();
        let before = json(panel.render());
        let sent = panel.input().recorded();

        bring(&mut panel, "hold.yaml", HOLD_TEMPLATE);

        assert_eq!(json(panel.render()), before);
        assert_eq!(panel.input().recorded(), sent);
        assert!(panel.is_locked() && panel.watches_held_keys());
    }

    #[test]
    fn show_for_app_refuses_what_does_not_load_or_fit() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        go_to(&mut panel, 1);
        let before = json(panel.render());

        for yaml in ["pages: nope".to_string(), columns_template(20)] {
            let result = panel.show_for_app(Some("left.yaml"), &single(&yaml));
            assert!(matches!(
                result,
                Err(NotShown::DidNotLoad(_) | NotShown::DoesNotFit(_))
            ));
            assert_eq!(panel.template_name(), Some("keys.yaml"));
            assert_eq!(json(panel.render()), before);
        }

        // Mended, it comes back as it was left.
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(view_key(&panel), "root/third");
    }

    #[test]
    fn a_change_of_display_starts_over() {
        // What the displays bring starts over, though it was left elsewhere…
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        leave(&mut panel);
        panel
            .show_for_display(PANEL_SIZE, Some("left.yaml"), &single(LEFT_TEMPLATE))
            .unwrap();
        assert_eq!(view_key(&panel), "root/first");

        // …and so does what they take away, when it comes back by itself.
        go_to(&mut panel, 2);
        leave(&mut panel);
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(view_key(&panel), "root/third");
        panel
            .show_for_display(PANEL_SIZE, Some("other.yaml"), &single(ONE_BUTTON_TEMPLATE))
            .unwrap();
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(view_key(&panel), "root/first");
    }

    #[test]
    fn a_new_template_is_not_seen_until_the_panel_has_its_view() {
        type Put = fn(&mut TestPanel<InMemoryConfigStore>, &str, &str) -> Result<(), NotShown>;
        let ways: [(&str, Put); 3] = [
            ("switch", |panel, name, yaml| {
                panel.switch_template(name, &single(yaml))
            }),
            ("app", |panel, name, yaml| {
                panel.show_for_app(Some(name), &single(yaml))
            }),
            ("display", |panel, name, yaml| {
                panel.show_for_display(PANEL_SIZE, Some(name), &single(yaml))
            }),
        ];
        for (way, put) in ways {
            let mut panel = left_panel();
            assert!(panel.is_seen(), "{way}");
            // Nothing new came up.
            assert!(put(&mut panel, "broken.yaml", "pages: nope").is_err());
            assert!(panel.is_seen(), "{way}");

            put(&mut panel, "hold.yaml", HOLD_TEMPLATE).unwrap();
            assert!(!panel.is_seen(), "{way}");
            // To draw it is not to ask for it.
            panel.render();
            assert!(!panel.is_seen(), "{way}");
            panel.mark_seen();
            assert!(panel.is_seen(), "{way}");

            // Asked for by who still shows the one before, it is left aside.
            put(&mut panel, "mist.yaml", HOLD_TEMPLATE).unwrap();
            let now = panel.render().generation;
            panel.view_asked(Some(now - 1));
            assert!(!panel.is_seen(), "{way}");
            panel.view_asked(Some(now));
            assert!(panel.is_seen(), "{way}");
            put(&mut panel, "hold.yaml", HOLD_TEMPLATE).unwrap();
            assert!(!panel.is_seen(), "{way}");
            panel.view_asked(None);
            assert!(panel.is_seen(), "{way}");

            // The one that is there is not new, except for a pick, which
            // starts it over.
            put(&mut panel, "hold.yaml", HOLD_TEMPLATE).unwrap();
            assert_eq!(panel.is_seen(), way != "switch", "{way}");
        }
    }

    // --- The template on screen, edited ---

    const N: u16 = 49;
    const X: u16 = 45;

    /// [`LEFT_TEMPLATE`] with X on `mute` instead of N, and another name when it
    /// is on.
    fn left_edited() -> TemplatePackage {
        let yaml = LEFT_TEMPLATE
            .replace(r#"keys: "n""#, r#"keys: "x""#)
            .replace(r#"label: "Unmute""#, r#"label: "Sound on""#);
        assert_ne!(yaml, LEFT_TEMPLATE);
        single(&yaml)
    }

    /// The folder `tools` open on its second page, over the page `third`.
    fn in_tools<S: ConfigStore>(panel: &mut TestPanel<S>) {
        go_to(panel, 2);
        press_here(panel, "tools").unwrap();
        go_to(panel, 1);
        assert_eq!(view_key(panel), "tools/two");
    }

    #[test]
    fn put_edited_keeps_the_page_the_folder_and_the_lock() {
        let mut panel = left_panel();
        in_tools(&mut panel);
        assert_eq!(sent_by(&mut panel, "mute", Gesture::Tap), tap_of(N));
        press_here(&mut panel, "lock").unwrap();
        let generation = panel.render().generation;
        let saves = panel.config().saves();

        panel.put_edited(&left_edited()).unwrap();

        assert_eq!(view_key(&panel), "tools/two");
        assert!(panel.is_locked());
        assert_eq!(panel.template_name(), Some("left.yaml"));
        // It is new for the UI, which asks for its images again.
        assert_eq!(panel.render().generation, generation + 1);
        // Nothing was chosen, so there is nothing to save.
        assert_eq!(panel.last_template(), None);
        assert_eq!(panel.config().saves(), saves);

        // Its keys are the new ones, and under the folder is the page it was
        // opened over.
        press_here(&mut panel, "lock").unwrap();
        assert!(!panel.is_locked());
        assert_eq!(sent_by(&mut panel, "mute", Gesture::Tap), tap_of(X));
        back(&mut panel);
        assert_eq!(dots(&panel), ("root/third".into(), 2, 3));

        // Unlocked, it stays so.
        panel.put_edited(&single(LEFT_TEMPLATE)).unwrap();
        assert_eq!(view_key(&panel), "root/third");
        assert!(!panel.is_locked());
    }

    const LOCK: &str =
        r#"{ id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }"#;

    /// [`LEFT_TEMPLATE`] with another button where the lock was, and the lock after the
    /// one that says `beside`, if any.
    fn left_with_the_lock(beside: Option<&str>) -> TemplatePackage {
        let other = LOCK.replace("app.toggle_lock", "app.next_page");
        let mut yaml = LEFT_TEMPLATE.replace(LOCK, &other.replace("id: lock", "id: next"));
        assert!(!yaml.contains("toggle_lock"));
        if let Some(beside) = beside {
            let line = yaml.lines().find(|line| line.contains(beside)).unwrap();
            let indent = &line[..line.find('-').unwrap()];
            let lock = LOCK.replace("row: 0, col: 0", "row: 1, col: 3");
            yaml = yaml.replace(line, &format!("{line}\n{indent}- {lock}"));
        }
        single(&yaml)
    }

    /// Both ways of putting `package` on the panel in place of the one there, of
    /// which it is another version.
    fn put_again_in_both_ways(
        package: &TemplatePackage,
        check: impl Fn(&mut TestPanel<InMemoryConfigStore>, &str),
    ) {
        for way in ["edited", "a copy"] {
            let mut panel = left_panel();
            in_tools(&mut panel);
            press_here(&mut panel, "lock").unwrap();
            assert!(panel.is_locked());
            match way {
                "edited" => panel.put_edited(package).unwrap(),
                _ => panel
                    .take_copy(Some("left.yaml"), "left 2/", package, false)
                    .unwrap(),
            }
            assert_eq!(view_key(&panel), "tools/two", "{way}");
            check(&mut panel, way);
        }
    }

    #[test]
    fn a_template_saved_without_a_button_to_unlock_unlocks_the_panel() {
        put_again_in_both_ways(&left_with_the_lock(None), |panel, way| {
            assert!(!panel.is_locked() && !panel.render().locked, "{way}");
            // With the button back it does not lock by itself.
            panel.put_edited(&single(LEFT_TEMPLATE)).unwrap();
            assert!(!panel.is_locked(), "{way}");
        });
    }

    /// The panel is on `tools/two`, over `root/third`, and the lock is taken where
    /// it says: it stays only if it can be got to from there with the lock on.
    #[test]
    fn a_template_saved_with_a_button_to_unlock_stays_locked_if_it_can_be_got_to() {
        let lets = |yaml: &str, id: &str| {
            let button = format!("{{ id: {id},");
            assert_eq!(yaml.matches(&button).count(), 1, "{id}");
            yaml.replace(&button, &format!("{button} disabled_when_locked: false,"))
        };
        let swipes = |yaml: &str| format!("swipe_disabled_when_locked: false\n{yaml}");
        let at = |beside| left_with_the_lock(Some(beside)).yaml;
        for (what, yaml, stays) in [
            ("in the sidebar", left_edited().yaml, true),
            ("on the page on screen", at("id: mute"), true),
            ("on the other page of the folder", at("id: hammer"), false),
            ("there, and it swipes", swipes(&at("id: hammer")), true),
            ("on a page of the root", at("id: map"), false),
            (
                "there, and it swipes out of the folder",
                swipes(&at("id: map")),
                true,
            ),
            ("under the folder", at("id: jump"), false),
            (
                "there, and the way back works",
                lets(&at("id: jump"), "two_back"),
                true,
            ),
            (
                "two pages away, with the way back alone",
                lets(&at("id: map"), "two_back"),
                false,
            ),
        ] {
            put_again_in_both_ways(&single(&yaml), |panel, way| {
                assert_eq!(panel.is_locked(), stays, "{what}, {way}");
            });
        }
    }

    /// If the page it was on is gone it starts over, and it is from there that the
    /// lock has to be got to.
    #[test]
    fn a_panel_that_starts_over_keeps_the_lock_if_it_is_where_it_starts() {
        for (beside, stays) in [("id: map", true), ("id: browser", false)] {
            let mut panel = left_panel();
            go_to(&mut panel, 2);
            press_here(&mut panel, "lock").unwrap();
            let yaml = left_with_the_lock(Some(beside)).yaml;
            let last = yaml.find("  - id: third").unwrap()..yaml.find("folders:").unwrap();
            let yaml = [&yaml[..last.start], &yaml[last.end..]].concat();
            panel.put_edited(&single(&yaml)).unwrap();
            assert_eq!(view_key(&panel), "root/first");
            assert_eq!(panel.is_locked(), stays, "{beside}");
        }
    }

    /// What does not get to the panel does not unlock it.
    #[test]
    fn a_template_that_is_refused_leaves_the_lock() {
        let mut panel = left_panel();
        press_here(&mut panel, "lock").unwrap();
        assert!(panel.put_edited(&single(&columns_template(20))).is_err());
        assert!(panel.is_locked());
    }

    #[test]
    fn put_edited_lets_held_keys_go_and_stops_loops() {
        let yaml = HOLD_TEMPLATE.replace(
            r#"{ id: map, position: { row: 0, col: 1 }, keys: "m", label: "Map" }"#,
            r#"{ id: farm, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }"#,
        );
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel_with(&yaml).named(Some("hold.yaml".into()));
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        press_here(&mut panel, "run").unwrap();
        press_here(&mut panel, "farm").unwrap();
        let down = [KeyEvent::down(SHIFT), KeyEvent::down(W)];
        let up = [KeyEvent::up(W), KeyEvent::up(SHIFT)];
        assert_eq!(panel.input().recorded(), down);
        assert_eq!(background.started().len(), 1);

        let edited = yaml.replace(r#"hold: "shift+w""#, r#"hold: "shift+e""#);
        panel.put_edited(&single(&edited)).unwrap();

        // The keys that go up are the ones that were down, not the new ones.
        assert_eq!(panel.input().recorded(), [down, up].concat());
        assert_eq!(background.stopped(), vec![ComponentId::new("farm")]);
        assert_eq!(background.started().len(), 1);
        assert!(!panel.watches_held_keys());
        for id in ["run", "farm"] {
            assert_eq!(button_of(&panel, id).get("active"), None, "{id}");
        }

        // The next tap holds the new ones: it was not taken for held.
        assert_eq!(
            sent_by(&mut panel, "run", Gesture::Tap),
            [KeyEvent::down(SHIFT), KeyEvent::down(E)]
        );
    }

    #[test]
    fn put_edited_keeps_the_states() {
        let mut panel = left_panel();
        in_tools(&mut panel);
        press_here(&mut panel, "mute").unwrap();
        assert_eq!(button_of(&panel, "mute")["label"], "Unmute");

        panel.put_edited(&left_edited()).unwrap();
        assert_eq!(button_of(&panel, "mute")["label"], "Sound on");

        // Off is kept as well.
        press_here(&mut panel, "mute").unwrap();
        assert_eq!(button_of(&panel, "mute")["label"], "Mute");
        panel.put_edited(&single(LEFT_TEMPLATE)).unwrap();
        assert_eq!(button_of(&panel, "mute")["label"], "Mute");
        press_here(&mut panel, "mute").unwrap();
        assert_eq!(button_of(&panel, "mute")["label"], "Unmute");
    }

    #[test]
    fn put_edited_starts_over_if_the_page_is_gone() {
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        panel
            .put_edited(&single(&without_page("third", "jump")))
            .unwrap();
        assert_eq!(dots(&panel), ("root/first".into(), 0, 2));

        // Another one gone takes nothing from it.
        let mut panel = left_panel();
        go_to(&mut panel, 2);
        panel
            .put_edited(&single(&without_page("second", "browser")))
            .unwrap();
        assert_eq!(dots(&panel), ("root/third".into(), 1, 2));

        // The folder is there, but not the page it would go back to.
        let mut panel = left_panel();
        in_tools(&mut panel);
        panel
            .put_edited(&single(&without_page("third", "jump")))
            .unwrap();
        assert_eq!(dots(&panel), ("root/first".into(), 0, 2));
    }

    #[test]
    fn put_edited_works_for_the_template_of_an_application() {
        let mut panel = panel_with(ONE_BUTTON_TEMPLATE).named(Some("other.yaml".into()));
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        panel.set_for_app(true);
        in_tools(&mut panel);

        panel.put_edited(&left_edited()).unwrap();

        assert!(panel.is_for_app());
        assert_eq!(panel.template_name(), Some("left.yaml"));
        assert_eq!(view_key(&panel), "tools/two");
        assert_eq!(sent_by(&mut panel, "mute", Gesture::Tap), tap_of(X));
        // It is not the one the user chose.
        assert_eq!(panel.last_template(), None);
        assert_eq!(panel.config().saves(), 0);

        // The application is left and used again: it comes back as it was left.
        leave(&mut panel);
        panel
            .show_for_app(Some("left.yaml"), &left_edited())
            .unwrap();
        assert_eq!(view_key(&panel), "tools/two");
        assert_eq!(button_of(&panel, "mute")["label"], "Sound on");
    }

    #[test]
    fn put_edited_refuses_what_does_not_load_or_fit() {
        let mut panel = panel_with(HOLD_TEMPLATE).named(Some("hold.yaml".into()));
        press_here(&mut panel, "run").unwrap();
        let before = json(panel.render());
        let sent = panel.input().recorded();

        let broken = panel.put_edited(&single("pages: nope"));
        assert!(matches!(broken, Err(NotShown::DidNotLoad(_))), "{broken:?}");
        let large = panel.put_edited(&single(&columns_template(20)));
        assert!(matches!(large, Err(NotShown::DoesNotFit(_))), "{large:?}");

        // What was held still is.
        assert_eq!(json(panel.render()), before);
        assert_eq!(panel.input().recorded(), sent);
        assert!(panel.watches_held_keys());
    }

    // --- The copy of the template on screen ---

    /// What the user chose, as it is saved.
    fn saved_choice<S: ConfigStore>(panel: &TestPanel<S>) -> Option<String> {
        panel.config().load().unwrap().last_template
    }

    /// [`LEFT_TEMPLATE`] on screen as `left.yaml`, with `last` as what the user
    /// chose.
    fn left_panel_after(last: Option<&str>) -> TestPanel<InMemoryConfigStore> {
        let config = InMemoryConfigStore::new(prefs(SidebarSide::Right, last));
        panel_with_config(LEFT_TEMPLATE, config).named(Some("left.yaml".into()))
    }

    #[test]
    fn the_copy_is_shown_where_the_original_was() {
        let mut panel = left_panel_after(Some("left.yaml"));
        in_tools(&mut panel);
        press_here(&mut panel, "mute").unwrap();
        press_here(&mut panel, "lock").unwrap();
        let generation = panel.render().generation;

        panel
            .take_copy(Some("left.yaml"), "left 2/", &left_edited(), false)
            .unwrap();

        assert_eq!(panel.template_name(), Some("left 2/"));
        assert_eq!(view_key(&panel), "tools/two");
        assert!(panel.is_locked());
        assert_eq!(button_of(&panel, "mute")["label"], "Sound on");
        assert_eq!(panel.render().generation, generation + 1);
        // Its keys are those of the copy, and under the folder is the same page.
        press_here(&mut panel, "lock").unwrap();
        assert_eq!(sent_by(&mut panel, "mute", Gesture::Tap), tap_of(X));
        back(&mut panel);
        assert_eq!(dots(&panel), ("root/third".into(), 2, 3));
    }

    #[test]
    fn the_choice_of_the_user_moves_to_the_copy() {
        let mut panel = left_panel_after(Some("left.yaml"));
        panel
            .take_copy(Some("left.yaml"), "left 2/", &left_edited(), false)
            .unwrap();
        assert_eq!(panel.last_template(), Some("left 2/"));
        assert_eq!(saved_choice(&panel).as_deref(), Some("left 2/"));

        // Another one chosen, which could not come up, is still the choice.
        let mut panel = left_panel_after(Some("mine.yaml"));
        panel
            .take_copy(Some("left.yaml"), "left 2/", &left_edited(), false)
            .unwrap();
        assert_eq!(panel.template_name(), Some("left 2/"));
        assert_eq!(panel.last_template(), Some("mine.yaml"));
        assert_eq!(saved_choice(&panel).as_deref(), Some("mine.yaml"));
    }

    #[test]
    fn a_first_edit_is_the_choice_of_the_user() {
        // Nothing was ever chosen: the template is the one Plinth opens with, from
        // its folder or compiled into it.
        for from in [Some("builtin:desktop/"), None] {
            let mut panel = panel_with(LEFT_TEMPLATE).named(from.map(str::to_string));
            go_to(&mut panel, 1);
            assert_eq!(saved_choice(&panel), None, "{from:?}");

            panel
                .take_copy(from, "desktop/", &left_edited(), false)
                .unwrap();

            assert_eq!(panel.template_name(), Some("desktop/"), "{from:?}");
            assert_eq!(view_key(&panel), "root/second", "{from:?}");
            assert_eq!(panel.last_template(), Some("desktop/"), "{from:?}");
            assert_eq!(
                saved_choice(&panel).as_deref(),
                Some("desktop/"),
                "{from:?}"
            );
        }
    }

    #[test]
    fn the_copy_of_the_template_of_a_game_is_not_the_choice() {
        let mut panel = panel_with(ONE_BUTTON_TEMPLATE).named(Some("other.yaml".into()));
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        panel.set_for_app(true);
        in_tools(&mut panel);

        panel
            .take_copy(Some("left.yaml"), "left 2/", &left_edited(), false)
            .unwrap();

        assert_eq!(panel.template_name(), Some("left 2/"));
        assert_eq!(view_key(&panel), "tools/two");
        // It is there for the game still, and the user has chosen none.
        assert!(panel.is_for_app());
        assert_eq!(panel.last_template(), None);
        assert_eq!(saved_choice(&panel), None);

        // The game is left and used again: the copy comes back as it was left.
        leave(&mut panel);
        panel.show_for_app(Some("left 2/"), &left_edited()).unwrap();
        assert_eq!(view_key(&panel), "tools/two");
    }

    #[test]
    fn the_copy_does_not_show_over_a_game() {
        // The game came to the front while the copy was being made.
        let mut panel = left_panel_after(Some("left.yaml"));
        in_tools(&mut panel);
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        panel.set_for_app(true);
        go_to(&mut panel, 1);
        let before = json(panel.render());

        panel
            .take_copy(Some("left.yaml"), "left 2/", &left_edited(), false)
            .unwrap();

        assert_eq!(panel.template_name(), Some("keys.yaml"));
        assert_eq!(json(panel.render()), before);
        assert!(panel.is_for_app());
        // The one that will come back is the copy…
        assert_eq!(panel.last_template(), Some("left 2/"));
        assert_eq!(saved_choice(&panel).as_deref(), Some("left 2/"));
        // …as the original was left, which starts over.
        panel.show_for_app(Some("left 2/"), &left_edited()).unwrap();
        assert_eq!(view_key(&panel), "tools/two");
        leave(&mut panel);
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(view_key(&panel), "root/first");
    }

    #[test]
    fn a_copy_that_does_not_load_or_fit_leaves_the_screen_as_it_was() {
        let mut panel = left_panel_after(Some("left.yaml"));
        in_tools(&mut panel);
        let before = json(panel.render());

        let broken = panel.take_copy(Some("left.yaml"), "left 2/", &single("pages: nope"), false);
        assert!(matches!(broken, Err(NotShown::DidNotLoad(_))), "{broken:?}");
        let large = single(&columns_template(20));
        let refused = panel.take_copy(Some("left.yaml"), "left 2/", &large, false);
        assert!(
            matches!(refused, Err(NotShown::DoesNotFit(_))),
            "{refused:?}"
        );

        assert_eq!(panel.template_name(), Some("left.yaml"));
        assert_eq!(json(panel.render()), before);

        // One that is not to be shown now does not have to fit now.
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        panel
            .take_copy(Some("left.yaml"), "left 2/", &large, false)
            .unwrap();
        assert_eq!(panel.template_name(), Some("keys.yaml"));
        assert_eq!(panel.last_template(), Some("left 2/"));
    }

    /// One that is deleted and comes back, from the bin, is as any other: how
    /// the one before was left is not of it.
    #[test]
    fn a_template_that_is_no_more_is_neither_the_choice_nor_remembered() {
        let mut panel = left_panel();
        let package = single(LEFT_TEMPLATE);
        panel.switch_template("left.yaml", &package).unwrap();
        go_to(&mut panel, 2);
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        go_to(&mut panel, 1);
        leave(&mut panel);
        let (shown, saves) = (panel.render().generation, panel.config().saves());

        // Another one: what the user chose is not touched, nor saved again as another.
        panel.forget_template("keys.yaml");
        let saved = |panel: &TestPanel<InMemoryConfigStore>| {
            let saved = panel.config().load().unwrap().last_template;
            assert_eq!(saved.as_deref(), panel.last_template());
            saved
        };
        assert_eq!(saved(&panel).as_deref(), Some("left.yaml"));
        bring(&mut panel, "keys.yaml", KEYS_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 0);
        leave(&mut panel);

        panel.forget_template("left.yaml");
        assert_eq!(saved(&panel), None);
        assert!(panel.config().saves() > saves);
        // What is on the panel is for others to say.
        assert_eq!(panel.render().generation, shown + 2);
        bring(&mut panel, "left.yaml", LEFT_TEMPLATE);
        assert_eq!(panel.render().view.location.page_index, 0);
    }

    // --- The lock and the mouse button, while they are on ---

    /// A template whose lock and mouse button, on a page and in the sidebar, have an image and a named
    /// icon while they are on, and the icon of a file while they are off.
    const WITH_ON: &str = r#"schema_version: "1"
metadata: { game: WoW, version: "1", author: dev }
pages:
  - id: main
    components:
      - { id: page_lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock", icon: "off.png", tone: danger, show: { source: self.toggle, states: [{ value: on, label: "Locked", icon: "lucide:lock", image: "on.png" }] } }
      - { id: page_mouse, position: { row: 0, col: 1 }, action: "app.toggle_mouse_guard", label: "Mouse", icon: "off.png", tone: danger, show: { source: self.toggle, states: [{ value: on, label: "Kept off", icon: "lucide:lock", image: "on.png" }] } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock", icon: "off.png", tone: danger, show: { source: self.toggle, states: [{ value: on, label: "Locked", icon: "lucide:lock", image: "on.png" }] } }
    - { id: mouse, position: { row: 1, col: 0 }, action: "app.toggle_mouse_guard", label: "Mouse", icon: "off.png", tone: danger, show: { source: self.toggle, states: [{ value: on, label: "Kept off", icon: "lucide:lock", image: "on.png" }] } }
"#;

    /// [`WITH_ON`] on a panel of its own, with `config`.
    fn panel_with_on(test: &str, config: InMemoryConfigStore) -> TestPanel<InMemoryConfigStore> {
        let files = [
            ("off.png", png_header(2, 2, 1)),
            ("on.png", png_header(3, 3, 2)),
        ];
        let folder = image_folder(test, &files);
        let panel = panel_of(&folder_package(&folder, WITH_ON.to_string()), config);
        let _ = std::fs::remove_dir_all(folder);
        panel
    }

    /// The button `id`, of the page or of the sidebar, as the UI reads it.
    fn anywhere<S: ConfigStore>(panel: &TestPanel<S>, id: &str) -> serde_json::Value {
        let view = json(panel.render());
        let lists = [&view["view"]["page"]["components"], &view["sidebar"]];
        let mut all = lists.into_iter().flat_map(|list| list.as_array().unwrap());
        all.find(|c| c["id"] == id).unwrap().clone()
    }

    /// Whether each of `ids` is seen on; it is all of what it has in one of the two, or it fails.
    fn seen_on<S: ConfigStore>(panel: &TestPanel<S>, ids: [&str; 2]) -> bool {
        let is_on = ids.map(|id| {
            let one = anywhere(panel, id);
            let on = one.get("imageId").is_some();
            let label = one["label"].as_str().unwrap();
            assert_eq!(["Locked", "Kept off"].contains(&label), on, "{one}");
            assert_eq!(one.get("iconMask").is_some(), on, "{one}");
            let style = one["style"].as_object().unwrap();
            let toggled = style.keys().filter(|name| name.ends_with("-toggled"));
            assert_eq!(toggled.count() > 0, on, "{one}");
            let at_rest = style.keys().filter(|name| name.ends_with("-rest"));
            assert_eq!(at_rest.count() > 0, !on, "{one}");
            assert_eq!(one["enabled"], true, "{one}");
            on
        });
        assert_eq!(is_on[0], is_on[1], "{ids:?} are told the same");
        is_on[0]
    }

    const LOCKS: [&str; 2] = ["page_lock", "lock"];
    const MICE: [&str; 2] = ["page_mouse", "mouse"];

    #[test]
    fn the_mouse_state_changes_from_the_settings_too() {
        let mut panel = panel_with_on("on-mouse", small_keys());
        assert!(panel.keep_mouse_off());
        assert!(seen_on(&panel, MICE), "it is kept off to begin with");
        panel.set_keep_mouse_off(false);
        assert!(!seen_on(&panel, MICE));
        panel.set_keep_mouse_off(true);
        assert!(seen_on(&panel, MICE));
        // With a tap, by either of them, the answer has it already.
        let answer = answer_here(&mut panel, "mouse").unwrap();
        let of = |view: &serde_json::Value| view["sidebar"][1]["label"].clone();
        assert_eq!(of(&json(answer.view)), "Mouse");
        assert!(!seen_on(&panel, MICE));
        // From the settings after a tap: it is what there is, and not how many taps there were.
        panel.set_keep_mouse_off(true);
        assert!(seen_on(&panel, MICE));
        answer_here(&mut panel, "page_mouse").unwrap();
        assert!(!seen_on(&panel, MICE));
        // The lock lets it through, and is another thing.
        press_here(&mut panel, "lock").unwrap();
        assert!(seen_on(&panel, LOCKS) && !seen_on(&panel, MICE));
        answer_here(&mut panel, "mouse").unwrap();
        assert!(seen_on(&panel, LOCKS) && seen_on(&panel, MICE));
        // Nothing was counted.
        assert!(panel.state.readings().is_empty());

        // One that starts with the mouse let in.
        let let_in = InMemoryConfigStore::new(Prefs {
            keep_mouse_off: false,
            ..prefs(SidebarSide::Right, None)
        });
        assert!(!seen_on(&panel_with_on("on-mouse-in", let_in), MICE));
    }

    #[test]
    fn another_template_starts_unlocked_and_off() {
        let mut panel = panel_with_on("on-another", small_keys());
        let folder = image_folder(
            "on-another-one",
            &[
                ("off.png", png_header(2, 2, 1)),
                ("on.png", png_header(3, 3, 2)),
            ],
        );
        let package = folder_package(&folder, WITH_ON.to_string());
        assert!(!seen_on(&panel, LOCKS));
        press_here(&mut panel, "page_lock").unwrap();
        assert!(seen_on(&panel, LOCKS));
        // What stays locked is still seen so: another language, or the same template saved again.
        panel.set_languages(languages(&["es"]), None);
        assert!(panel.is_locked() && seen_on(&panel, LOCKS));
        panel.put_edited(&package).unwrap();
        assert!(panel.is_locked() && seen_on(&panel, LOCKS));

        // Another one has the same buttons, and starts with the panel unlocked. The mouse is not of the
        // template: it is as the user has it.
        panel.switch_template("another/", &package).unwrap();
        assert!(!panel.is_locked() && !seen_on(&panel, LOCKS));
        assert!(seen_on(&panel, MICE));
        press_here(&mut panel, "lock").unwrap();
        assert!(seen_on(&panel, LOCKS), "one tap, and not two, turns it on");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_icon_of_the_on_state_keeps_its_mask() {
        let mut panel = panel_with_on("on-mask", small_keys());
        panel.set_keep_mouse_off(false);
        let file = anywhere(&panel, "page_lock");
        for id in LOCKS.into_iter().chain(MICE) {
            let off = anywhere(&panel, id);
            assert_eq!(off["iconId"], file["iconId"], "{off}");
            assert!(off.get("iconMask").is_none(), "{off}");
        }
        press_here(&mut panel, "lock").unwrap();
        panel.set_keep_mouse_off(true);
        let named = anywhere(&panel, "page_lock");
        assert_ne!(named["iconId"], file["iconId"]);
        for id in LOCKS.into_iter().chain(MICE) {
            let on = anywhere(&panel, id);
            assert_eq!(on["iconId"], named["iconId"], "{on}");
            assert_eq!(on["iconMask"], true, "{on}");
            // It goes on being what it is.
            assert_eq!(on["actionKind"], "app", "{on}");
            assert_eq!(on["appAction"], off_action(id), "{on}");
        }
        // Drawn from what the template brings.
        let images = panel.template_images();
        for one in ["iconId", "imageId"] {
            assert!(images.contains_key(named[one].as_str().unwrap()), "{named}");
        }
    }

    fn off_action(id: &str) -> &'static str {
        match LOCKS.contains(&id) {
            true => "toggle_lock",
            false => "toggle_mouse_guard",
        }
    }

    // --- The panel of a device ---

    /// Two rows of five, with the button that changes the sidebar of side.
    const FIT_SMALL: &str = include_str!("../tests/fixtures/templates/fit-small.yaml");

    /// The room of a device of 360×800 held upright, at 97 hundredths.
    const UPRIGHT: Fit = Fit {
        room: Room {
            panel: PanelSize {
                width: 371,
                height: 824,
            },
            bar: BarShape::Row,
            bar_button: 46,
        },
        scale: 97,
    };

    /// The same device on its side, at whole size.
    const FLAT: Fit = Fit {
        room: Room {
            panel: PanelSize {
                width: 800,
                height: 360,
            },
            bar: BarShape::Column,
            bar_button: 44,
        },
        scale: 100,
    };

    fn fit_package() -> TemplatePackage {
        single(FIT_SMALL)
    }

    /// The panel of a device with `FIT_SMALL` on it, held upright.
    fn device_panel(config: InMemoryConfigStore) -> TestPanel<InMemoryConfigStore> {
        let mut panel = panel_with_config(ONE_BUTTON_TEMPLATE, config);
        panel
            .show_in(UPRIGHT, Some("small"), &fit_package())
            .expect("it fits");
        panel
    }

    /// Where the sidebar is drawn, and what is saved of it.
    fn bar_of(panel: &TestPanel<InMemoryConfigStore>) -> (&'static str, SidebarSide, UprightBar) {
        let saved = panel.config().load().expect("it is saved");
        let drawn = panel.render().sidebar_side;
        (drawn, saved.sidebar_side, saved.upright_bar)
    }

    #[test]
    fn switching_the_bar_upright_goes_up_and_down() {
        let mut panel = device_panel(small_keys());
        let right = SidebarSide::Right;
        assert_eq!(bar_of(&panel), ("bottom", right, UprightBar::Bottom));
        for (drawn, saved) in [("top", UprightBar::Top), ("bottom", UprightBar::Bottom)] {
            let answer = answer_here(&mut panel, "switch_side").unwrap();
            assert_eq!(answer.view.sidebar_side, drawn);
            assert_eq!(bar_of(&panel), (drawn, right, saved));
            // The side it goes on its side is another thing.
            assert_eq!(panel.sidebar_side(), right);
        }
        // On its side the same button moves it from right to left, as ever.
        panel.set_upright_bar(UprightBar::Top);
        assert_eq!(bar_of(&panel), ("top", right, UprightBar::Top));
        panel.show_in(FLAT, Some("small"), &fit_package()).unwrap();
        assert_eq!(bar_of(&panel), ("right", right, UprightBar::Top));
        let answer = answer_here(&mut panel, "switch_side").unwrap();
        assert_eq!(answer.view.sidebar_side, "left");
        assert_eq!(bar_of(&panel), ("left", SidebarSide::Left, UprightBar::Top));
        // Upright again it is where it was left.
        panel
            .show_in(UPRIGHT, Some("small"), &fit_package())
            .unwrap();
        assert_eq!(bar_of(&panel), ("top", SidebarSide::Left, UprightBar::Top));
    }

    #[test]
    fn a_saved_upright_bar_is_where_it_starts() {
        let saved = InMemoryConfigStore::new(Prefs {
            upright_bar: UprightBar::Top,
            ..prefs(SidebarSide::Left, None)
        });
        let panel = device_panel(saved);
        assert_eq!(panel.render().sidebar_side, "top");
    }

    /// Also on a display on its side, taller than wide: only a device has a row.
    #[test]
    fn the_screen_never_has_a_row() {
        const ON_ITS_SIDE: PanelSize = PanelSize {
            width: 480,
            height: 1920,
        };
        let bars = [UprightBar::Top, UprightBar::Bottom];
        let sizes = [PANEL_SIZE, ON_ITS_SIDE];
        for (size, bar) in sizes
            .into_iter()
            .flat_map(|size| bars.map(|bar| (size, bar)))
        {
            let config = InMemoryConfigStore::new(Prefs {
                upright_bar: bar,
                ..prefs(SidebarSide::Right, None)
            });
            let mut panel = panel_with_config(&with_switch_side(FOLDERS_TEMPLATE), config);
            panel.set_size(size).unwrap();
            for side in ["right", "left", "right"] {
                let view = panel.render();
                assert_eq!(view.sidebar_side, side, "{size:?}");
                // With the sizes and the colours of the theme, and no other.
                assert_eq!(
                    serde_json::to_value(view.theme).unwrap(),
                    default_theme_vars()
                );
                assert_eq!(panel.config().load().unwrap().upright_bar, bar);
                answer_here(&mut panel, "switch_side").unwrap();
            }
        }
    }

    #[test]
    fn the_screen_has_its_room_beside_the_page() {
        let mut panel = panel();
        assert_eq!(panel.room(), Room::beside(PANEL_SIZE));
        panel.set_size(LARGE_DISPLAY).unwrap();
        assert_eq!(panel.room(), Room::beside(LARGE_DISPLAY));
        panel
            .show_for_display(PANEL_SIZE, Some("keys.yaml"), &single(KEYS_TEMPLATE))
            .unwrap();
        assert_eq!(panel.room(), Room::beside(PANEL_SIZE));
    }

    /// The theme has them as large as the room asks, and nothing else changes.
    #[test]
    fn the_buttons_of_the_sidebar_are_as_large_as_the_fit_says() {
        const TOUCH: &str = "--plinth-size-touch-target-min";
        let mut panel = device_panel(small_keys());
        for (fit, touch) in [(UPRIGHT, "46px"), (FLAT, "44px")] {
            panel.show_in(fit, Some("small"), &fit_package()).unwrap();
            let mut expected = default_theme_vars();
            expected[TOUCH] = touch.into();
            let theme = serde_json::to_value(panel.render().theme).unwrap();
            assert_eq!(theme, expected);
        }
    }

    /// The keys are counted over the row, and what is chosen for the panel
    /// later is checked in the same room: 368 beside a sidebar would not fit.
    #[test]
    fn a_device_keeps_its_room() {
        let mut panel = device_panel(small_keys());
        assert_eq!(panel.room(), UPRIGHT.room);
        assert_eq!(panel.size(), UPRIGHT.room.panel);
        // (371 − 16 + 8) / 72 across, and 824 less 16 + 46 + 24 + 8 of the row down.
        let grid = serde_json::to_value(panel.render().grid).unwrap();
        assert_eq!((&grid["cols"], &grid["rows"]), (&5.into(), &10.into()));
        assert_eq!(grid["keySize"], 64);

        panel.put_edited(&fit_package()).unwrap();
        panel.switch_template("other", &fit_package()).unwrap();
        panel.show_for_app(Some("app"), &fit_package()).unwrap();
        assert_eq!(panel.room(), UPRIGHT.room);
        let six = template_error(panel.switch_template("six", &single(&columns_template(6))));
        assert_eq!(
            six,
            "the theme does not fit the panel: page grid width needs 440px but only 371px are available"
        );
    }

    /// Keys of 80 fit over the row, 5·80 + 4·8 + 2·8 = 448, and not beside a sidebar.
    #[test]
    fn a_device_uses_the_largest_keys_its_room_has() {
        let mut panel = device_panel(keys_saved(Layout::FixedKeys, KeySize::Large));
        assert_eq!(panel.key_in_use(), KeySize::Small);
        let mut wider = UPRIGHT;
        wider.room.panel.width = 448;
        panel.show_in(wider, Some("small"), &fit_package()).unwrap();
        assert_eq!(panel.key_in_use(), KeySize::Medium);
    }

    /// Turned, it stays on its page and locked; and one that does not fit changes nothing.
    #[test]
    fn turning_a_device_keeps_the_page_and_the_lock() {
        let mut panel = device_panel(small_keys());
        go_to(&mut panel, 1);
        answer_here(&mut panel, "lock").unwrap();
        panel.show_in(FLAT, Some("small"), &fit_package()).unwrap();
        assert_eq!(view_key(&panel), "root/more");
        assert!(panel.is_locked());

        let before = json(panel.render());
        let mut narrow = UPRIGHT;
        narrow.room.panel.width = 367;
        for name in ["small", "other"] {
            let why = template_error(panel.show_in(narrow, Some(name), &fit_package()));
            assert!(why.contains("needs 368px but only 367px"), "{why}");
            assert_eq!(panel.room(), FLAT.room);
            assert_eq!(panel.template_name(), Some("small"));
            assert_eq!(json(panel.render()), before);
        }
    }

    /// The page an application's template was left on is there after a turn too.
    #[test]
    fn turning_a_device_keeps_how_the_others_were_left() {
        let mut panel = device_panel(small_keys());
        go_to(&mut panel, 1);
        panel
            .show_for_app(Some("other"), &single(ONE_BUTTON_TEMPLATE))
            .unwrap();
        for fit in [FLAT, UPRIGHT] {
            panel
                .show_in(fit, Some("other"), &single(ONE_BUTTON_TEMPLATE))
                .unwrap();
        }
        panel.show_for_app(Some("small"), &fit_package()).unwrap();
        assert_eq!(view_key(&panel), "root/more");
        assert_eq!(panel.room(), UPRIGHT.room);
    }

    /// A macro that switches the bar and then cannot send its key has switched it
    /// up or down all the same, and never from side to side.
    #[test]
    fn a_macro_that_fails_does_not_move_the_side_of_a_device_upright() {
        let steps = "steps: [{ action: \"app.switch_sidebar\" }, { keys: \"m\" }]";
        let yaml = FIT_SMALL.replace("action: \"app.switch_sidebar\"", steps);
        assert_ne!(yaml, FIT_SMALL);
        let mut panel = Panel::new(
            &single(ONE_BUTTON_TEMPLATE),
            StaticKeybindProvider::demo(),
            plinth_application::testing::FailingInputSender::failing_at(1),
            FakeClock::new(),
            small_keys(),
            PANEL_SIZE,
        )
        .unwrap();
        panel
            .show_in(UPRIGHT, Some("small"), &single(&yaml))
            .unwrap();
        let seen = panel.render().view.key;
        let pressed = panel.answer_press("switch_side", &seen, false, Gesture::Tap);
        assert!(pressed.is_err(), "its key is not sent");
        assert_eq!(panel.render().sidebar_side, "top");
        assert_eq!(panel.sidebar_side(), SidebarSide::Right);
    }

    // --- Widgets ---

    use plinth_application::testing::{FakeReadings, FakeWidgets};
    use plinth_application::WidgetError;
    use plinth_domain::testing::{choice, word};
    use plinth_domain::{MemoryUse, WidgetAnswer, WidgetValue};

    /// A page with `buttons`, one line each, and another with one more meter.
    fn with_buttons(buttons: &[&str]) -> String {
        let buttons = buttons
            .iter()
            .map(|button| format!("      - {{ {button} }}\n"));
        format!(
            r#"schema_version: "1.0"
metadata: {{ game: "Windows", version: "1.0", author: "plinth" }}
pages:
  - id: main
    components:
{}  - id: other
    components:
      - {{ id: far, position: {{ row: 0, col: 0 }}, widget: {{ name: performance-meter }} }}
sidebar:
  default_side: right
  components:
    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"#,
            buttons.collect::<String>()
        )
    }

    const CPU: &str = r#"id: cpu, position: { row: 0, col: 0 }, label: "CPU", keys: "ctrl+shift+esc", widget: { name: performance-meter, look: radar, params: { measure: cpu } }"#;
    const RAM: &str = r#"id: ram, position: { row: 0, col: 1 }, label: "RAM", widget: { name: performance-meter, params: { measure: memory } }"#;

    /// A panel of `buttons`, with what it reads and its widgets, which the test
    /// changes.
    fn metered(
        buttons: &[&str],
    ) -> (
        TestPanel<InMemoryConfigStore>,
        Arc<FakeReadings>,
        Arc<FakeWidgets>,
    ) {
        let mut panel = panel_with(&with_buttons(buttons));
        let readings = Arc::new(FakeReadings::at(five_past_one()));
        readings.set_cpu_load(Ok(Some(46)));
        readings.set_memory(Some(memory_at(61)));
        let widgets = Arc::new(FakeWidgets::new());
        panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);
        panel.set_widgets(Arc::clone(&widgets) as Arc<dyn Widgets>);
        (panel, readings, widgets)
    }

    fn memory_at(percent: u64) -> MemoryUse {
        const GIB: u64 = 1024 * 1024 * 1024;
        MemoryUse {
            total_bytes: 100 * GIB,
            available_bytes: (100 - percent) * GIB,
        }
    }

    const EVERY: Duration = Duration::from_millis(2000);

    /// C1: with its name beside it, and a dash, not a zero, until it is read.
    #[test]
    fn a_widget_is_seen_with_its_number_and_its_name() {
        let (mut panel, _, _) = metered(&[CPU, RAM]);
        let before = button_of(&panel, "cpu");
        assert_eq!(before["label"], "CPU");
        assert_eq!(before["widget"]["value"], serde_json::Value::Null);
        assert_eq!(before["widget"]["level"], "ok");
        assert_eq!(before["widget"]["look"], "performance-meter/radar");

        assert!(panel.read_due(Instant::now()));

        let cpu = button_of(&panel, "cpu");
        assert_eq!(cpu["label"], "CPU");
        let widget = &cpu["widget"];
        assert_eq!(widget["look"], "performance-meter/radar");
        assert_eq!(widget["shape"], "square");
        // Its edge beats in the alarm, and only if its card says so.
        assert_eq!(widget["beats"], true);
        assert_eq!(widget["level"], "ok");
        assert_eq!(widget["hideValue"], false);
        assert_eq!(
            widget["numbers"],
            serde_json::json!({ "fill": 46, "points": 4, "mark": 0 })
        );
        let value = |text: &str| serde_json::json!({ "text": text, "unit": "percent" });
        assert_eq!(widget["value"], value("46"));
        let sent: Vec<&String> = widget.as_object().unwrap().keys().collect();
        assert_eq!(
            sent,
            [
                "beats",
                "hideValue",
                "level",
                "look",
                "numbers",
                "parts",
                "shape",
                "value"
            ]
        );
        // Without a `look`, the first there is.
        let ram = button_of(&panel, "ram");
        assert_eq!(ram["label"], "RAM");
        assert_eq!(ram["widget"]["look"], "performance-meter/radar");
        assert_eq!(ram["widget"]["value"], value("61"));
        assert_eq!(panel.input().recorded(), vec![]);
    }

    /// C1: every two seconds, and not each time the panel looks at what is due.
    #[test]
    fn a_widget_is_read_every_two_seconds() {
        let (mut panel, readings, widgets) = metered(&[CPU]);
        let start = Instant::now();
        assert!(panel.read_due(start));
        assert_eq!((readings.cpu_load_calls(), widgets.asks().len()), (1, 1));

        readings.set_cpu_load(Ok(Some(47)));
        for at in [100, 1000, 1999] {
            assert!(!panel.read_due(start + Duration::from_millis(at)), "{at}");
        }
        assert_eq!((readings.cpu_load_calls(), widgets.asks().len()), (1, 1));
        assert_eq!(button_of(&panel, "cpu")["widget"]["value"]["text"], "46");

        assert!(panel.read_due(start + EVERY));
        assert_eq!(button_of(&panel, "cpu")["widget"]["value"]["text"], "47");
        // Read again, and with nothing new there is nothing to tell.
        assert!(!panel.read_due(start + EVERY * 2));
        assert_eq!((readings.cpu_load_calls(), widgets.asks().len()), (3, 2));
    }

    #[test]
    fn only_the_widgets_on_screen_are_asked() {
        let (mut panel, _, widgets) =
            metered(&[r#"id: map, position: { row: 0, col: 0 }, keys: "m""#]);
        let start = Instant::now();
        assert!(!panel.read_due(start));
        assert_eq!(widgets.asks(), vec![]);
        go_to(&mut panel, 1);
        assert!(panel.read_due(start + Duration::from_millis(100)));
        assert_eq!(widgets.asks().len(), 1);
    }

    /// C3 and C4. In the alarm the key is red, whatever the button has.
    #[test]
    fn a_widget_goes_through_its_levels() {
        let red = r##"id: cpu, position: { row: 0, col: 0 }, label: "CPU", tone: success, style: { color.button.background.rest: "#111111" }, widget: { name: performance-meter }"##;
        let (mut panel, readings, _) = metered(&[red]);
        let start = Instant::now();
        let mut at = |step: u32, load: u8| {
            readings.set_cpu_load(Ok(Some(load)));
            assert!(panel.read_due(start + EVERY * step), "{load}");
            button_of(&panel, "cpu")
        };
        let colours = |button: &serde_json::Value| {
            ["background-rest", "text-rest", "border"]
                .map(|part| button["style"][format!("--plinth-color-button-{part}")].clone())
        };

        let calm = at(0, 46);
        assert_eq!(calm["widget"]["level"], "ok");
        let warned = at(1, 74);
        assert_eq!(warned["widget"]["level"], "warn");
        assert_eq!(
            warned["widget"]["numbers"],
            serde_json::json!({ "fill": 74, "points": 7, "mark": 7 })
        );
        // The warning of the radar is only its dot.
        assert_eq!(colours(&warned), colours(&calm));
        assert_eq!(
            calm["style"]["--plinth-color-button-background-rest"],
            "#111111"
        );
        let alarm = at(2, 91);
        assert_eq!(alarm["widget"]["level"], "alarm");
        // Those of the tone `danger` in the default theme.
        assert_eq!(colours(&alarm), ["#491d20", "#f7e3e5", "#e23645"]);
        // And back.
        assert_eq!(at(3, 46), calm);
    }

    /// Those of the drawing, from the theme with what the button changes of it.
    #[test]
    fn a_widget_takes_the_colours_of_its_button() {
        let plain =
            r#"id: plain, position: { row: 0, col: 0 }, widget: { name: performance-meter }"#;
        let toned = r#"id: toned, position: { row: 0, col: 1 }, tone: success, widget: { name: performance-meter }"#;
        let styled = r##"id: styled, position: { row: 0, col: 2 }, style: { color.button.icon.rest: "#abcdef" }, widget: { name: performance-meter }"##;
        let like_toned = r#"id: tone, position: { row: 0, col: 3 }, tone: success, keys: "m""#;
        let like_red = r#"id: red, position: { row: 0, col: 4 }, tone: danger, keys: "m""#;
        let (panel, _, _) = metered(&[plain, toned, styled, like_toned, like_red]);
        let icon = "--plinth-color-button-icon-rest";
        let parts = |id: &str| button_of(&panel, id)["widget"]["parts"].clone();
        let of_a_button = |id: &str, colour: &str| button_of(&panel, id)["style"][colour].clone();
        let theme = panel.render().theme;

        assert_eq!(parts("plain")["signal"], theme[icon].as_str());
        assert_eq!(parts("toned")["signal"], of_a_button("tone", icon));
        assert_eq!(parts("styled")["signal"], "#abcdef");
        for id in ["plain", "toned", "styled"] {
            let parts = parts(id);
            // A part with a tone of its own is not of the button.
            let border = of_a_button("red", "--plinth-color-button-border");
            assert_eq!(parts["signal_alarm"], border, "{id}");
            assert_eq!(parts["mark"], border, "{id}");
            assert_eq!(parts["turn"], "4000ms", "{id}");
            // Those of the key are in its `style`.
            for part in ["key_alarm", "text_alarm", "border_alarm", "glass"] {
                assert_eq!(parts.get(part), None, "{id}");
            }
        }
    }

    /// The picture is under the drawing, and goes in the alarm.
    #[test]
    fn a_hidden_value_and_another_look_reach_the_drawing() {
        let gauge = r#"id: cpu, position: { row: 0, col: 0 }, label: "CPU", hide_label: true, widget: { name: performance-meter, look: gauge, hide_value: true }"#;
        let gone = r#"id: gone, position: { row: 0, col: 1 }, widget: { name: performance-meter, look: dial, params: { measure: disk, glow: 3 } }"#;
        let (mut panel, _, _) = metered(&[gauge, gone]);
        assert!(panel.read_due(Instant::now()));
        let cpu = button_of(&panel, "cpu");
        assert_eq!(cpu["hideLabel"], true);
        assert_eq!(cpu["widget"]["look"], "performance-meter/gauge");
        assert_eq!(cpu["widget"]["hideValue"], true);
        assert_eq!(cpu["widget"]["value"]["text"], "46");
        // What the widget does not have is the one it comes with.
        let gone = button_of(&panel, "gone");
        assert_eq!(gone["widget"]["look"], "performance-meter/radar");
        assert_eq!(gone["widget"]["value"]["text"], "46");
    }

    /// Plinth writes the number, and not the brain.
    #[test]
    fn the_number_of_a_widget_is_written_in_the_language_of_the_template() {
        let (mut panel, _, widgets) = metered(&[RAM]);
        widgets.set_brain(|ask| {
            Ok(WidgetAnswer {
                value: Some(WidgetValue::GigabyteTenths(195)),
                ..FakeWidgets::measured(ask)
            })
        });
        panel.set_languages(languages(&["es-ES"]), first(&["es-ES"]));
        assert!(panel.read_due(Instant::now()));
        let value = |panel: &TestPanel<InMemoryConfigStore>| {
            button_of(panel, "ram")["widget"]["value"].clone()
        };
        // The template does not say its language: it is that of Plinth.
        let gb = |text: &str| serde_json::json!({ "text": text, "unit": "gb" });
        assert_eq!(value(&panel), gb("19.5"));
        panel.set_own_language(LanguageTag::parse("es").unwrap());
        assert_eq!(value(&panel), gb("19,5"));
    }

    /// C13: on `id`, each gesture, with the lock off and on: what it sent and the
    /// view it left, of one panel and of the other.
    #[test]
    fn the_gestures_of_a_widget_are_those_of_any_button() {
        const WIDGET: &str = ", widget: { name: performance-meter }";
        let gestures = [
            r#"keys: "ctrl+shift+esc""#,
            r#"keys: "m", long_press: { keys: "a" }, double_tap: { keys: "b" }"#,
            r#"action: "app.next_page", long_press: { action: "app.next_page" }"#,
            r#"keys: "m", double_tap: { action: "app.next_page" }, disabled_when_locked: false"#,
            r#"keys: "m", long_press: { keys: "a" }, disabled_when_locked: true"#,
            r#"steps: [{ keys: "a" }, { wait_ms: 50 }, { keys: "b" }]"#,
        ];
        for gesture in gestures {
            let button = format!("id: cpu, position: {{ row: 0, col: 0 }}, {gesture}");
            let with_widget = format!("{button}{WIDGET}");
            for locked in [false, true] {
                for made in [Gesture::Tap, Gesture::LongPress, Gesture::DoubleTap] {
                    let done = |button: &str| {
                        let (mut panel, _, widgets) = metered(&[button]);
                        panel.read_due(Instant::now());
                        if locked {
                            press_here(&mut panel, "lock").unwrap();
                        }
                        let asked = widgets.asks().len();
                        let enabled = button_of(&panel, "cpu")["enabled"].clone();
                        let seen = panel.render().view.key;
                        let answer = panel.answer_press("cpu", &seen, false, made);
                        let went = answer.unwrap().view.view.key;
                        // No brain is asked what a gesture does.
                        assert_eq!(widgets.asks().len(), asked);
                        (enabled, panel.input().recorded(), went)
                    };
                    assert_eq!(
                        done(&with_widget),
                        done(&button),
                        "{gesture}, {made:?}, locked: {locked}"
                    );
                }
            }
        }
    }

    /// C13: without a tap, its other gestures do what they say, and the lock
    /// stops those it stops in any button.
    #[test]
    fn a_widget_with_only_a_long_press_does_it() {
        let only = r#"id: cpu, position: { row: 0, col: 0 }, long_press: { keys: "m" }, double_tap: { action: "app.next_page" }, widget: { name: performance-meter }"#;
        let (mut panel, _, _) = metered(&[only]);
        let m = vec![KeyEvent::down(ScanCode(50)), KeyEvent::up(ScanCode(50))];
        let made = |panel: &mut TestPanel<InMemoryConfigStore>, gesture| {
            let seen = panel.render().view.key;
            let answer = panel.answer_press("cpu", &seen, false, gesture).unwrap();
            answer.view.view.key
        };
        assert_eq!(made(&mut panel, Gesture::Tap), "root/main");
        assert_eq!(panel.input().recorded(), vec![]);
        made(&mut panel, Gesture::LongPress);
        assert_eq!(panel.input().recorded(), m);

        press_here(&mut panel, "lock").unwrap();
        let cpu = button_of(&panel, "cpu");
        assert_eq!(cpu["longPress"]["enabled"], true);
        assert_eq!(cpu["doubleTap"]["enabled"], false);
        made(&mut panel, Gesture::LongPress);
        assert_eq!(panel.input().recorded(), [m.clone(), m].concat());
        assert_eq!(made(&mut panel, Gesture::DoubleTap), "root/main");
        press_here(&mut panel, "lock").unwrap();
        assert_eq!(made(&mut panel, Gesture::DoubleTap), "root/other");
    }

    /// C14: one fails, and the rest of the page goes on, in the same round and in
    /// the next. It keeps its name and its tap.
    #[test]
    fn a_widget_that_fails_leaves_the_rest_as_they_were() {
        let clock =
            r#"id: clock, position: { row: 0, col: 2 }, label: "{value}", show: { source: clock }"#;
        let key = r#"id: map, position: { row: 0, col: 3 }, keys: "m", label: "Map""#;
        let (mut panel, readings, widgets) = metered(&[CPU, RAM, clock, key]);
        widgets.set_brain(|ask| {
            if ask.params[&word("measure")] == choice("cpu") {
                Err(WidgetError::OutOfTime)
            } else {
                Ok(FakeWidgets::measured(ask))
            }
        });
        let start = Instant::now();
        for (step, memory) in [(0, 61), (1, 72)] {
            readings.set_memory(Some(memory_at(memory)));
            assert!(panel.read_due(start + EVERY * step));
            let cpu = button_of(&panel, "cpu");
            assert_eq!(cpu["label"], "CPU");
            assert_eq!(cpu["widget"]["value"], serde_json::Value::Null);
            assert_eq!(cpu["widget"]["level"], "ok");
            let ram = button_of(&panel, "ram");
            assert_eq!(ram["widget"]["value"]["text"], memory.to_string());
            assert_eq!(button_of(&panel, "clock")["label"], "13:05");
        }
        press_here(&mut panel, "map").unwrap();
        assert_eq!(panel.input().recorded().len(), 2);
        press_here(&mut panel, "cpu").unwrap();
        let sent = panel.input().recorded();
        assert!(sent.contains(&KeyEvent::down(ScanCode(1))), "{sent:?}");
    }

    #[test]
    fn a_widget_nobody_has_keeps_its_button() {
        let gone = r#"id: gone, position: { row: 0, col: 1 }, label: "Gone", keys: "m", widget: { name: not-here, look: dial }"#;
        let (mut panel, _, _) = metered(&[CPU, gone]);
        assert!(panel.read_due(Instant::now()));
        let gone = button_of(&panel, "gone");
        assert_eq!(gone["label"], "Gone");
        assert_eq!(gone["enabled"], true);
        assert_eq!(gone["widget"]["value"], serde_json::Value::Null);
        assert_eq!(button_of(&panel, "cpu")["widget"]["value"]["text"], "46");
        press_here(&mut panel, "gone").unwrap();
        assert_eq!(panel.input().recorded().len(), 2);
    }

    #[test]
    fn a_new_template_asks_its_widgets_at_once() {
        let (mut panel, _, widgets) = metered(&[CPU]);
        let start = Instant::now();
        assert!(panel.read_due(start));
        panel
            .switch_template("other.yaml", &single(&with_buttons(&[CPU])))
            .unwrap();
        let value = |panel: &TestPanel<InMemoryConfigStore>| {
            button_of(panel, "cpu")["widget"]["value"].clone()
        };
        assert_eq!(value(&panel), serde_json::Value::Null);
        assert!(panel.read_due(start + Duration::from_millis(1)));
        assert_eq!(value(&panel)["text"], "46");
        assert_eq!(widgets.asks().len(), 2);
    }

    /// The UI asks for them once, by the key each button has.
    #[test]
    fn the_looks_are_apart_from_the_view() {
        let (panel, _, widgets) = metered(&[CPU, RAM]);
        let looks = panel.widget_looks();
        let cpu = button_of(&panel, "cpu");
        let key = cpu["widget"]["look"].as_str().unwrap();
        let name = plinth_domain::WidgetName::new("performance-meter").unwrap();
        let drawing = widgets.look(&name, &word("radar")).unwrap();
        assert_eq!(looks.get(key).map(String::as_str), Some(&*drawing));
        assert!(!cpu.to_string().contains("<svg"), "{cpu}");
    }

    /// A button without one is sent as it was.
    #[test]
    fn a_button_without_a_widget_says_nothing_of_it() {
        let (panel, _, _) = metered(&[r#"id: map, position: { row: 0, col: 0 }, keys: "m""#]);
        assert_eq!(button_of(&panel, "map").get("widget"), None);
    }

    /// C14: the brain of one breaks with the panel taken, and the panel answers.
    #[test]
    fn a_widget_that_panics_leaves_the_panel_as_it_was() {
        let (panel, _, widgets) = metered(&[CPU, RAM]);
        widgets.set_brain(|ask| {
            assert!(ask.params[&word("measure")] != choice("cpu"), "it broke");
            Ok(FakeWidgets::measured(ask))
        });
        let panel = Mutex::new(panel);
        let told = std::cell::Cell::new(0);

        crate::readings::read_once(&panel, Instant::now(), || told.set(told.get() + 1));

        assert!(!panel.is_poisoned());
        assert_eq!(told.get(), 1);
        let mut panel = panel.into_inner().unwrap();
        let value = |id: &str| button_of(&panel, id)["widget"]["value"].clone();
        assert_eq!(value("cpu"), serde_json::Value::Null);
        assert_eq!(value("ram")["text"], "61");
        press_here(&mut panel, "cpu").unwrap();
        assert!(!panel.input().recorded().is_empty());
    }

    /// Every two seconds, and not each time the panel looks at what is due.
    #[test]
    fn a_widget_that_failed_is_asked_again_in_its_turn() {
        let (mut panel, _, widgets) = metered(&[CPU]);
        widgets.set_brain(|_| Err(WidgetError::OutOfTime));
        let start = Instant::now();
        for at in [0, 100, 200, 1999] {
            panel.read_due(start + Duration::from_millis(at));
        }
        assert_eq!(widgets.asks().len(), 1);
        widgets.set_brain(|ask| Ok(FakeWidgets::measured(ask)));
        assert!(panel.read_due(start + EVERY));
        assert_eq!(widgets.asks().len(), 2);
        assert_eq!(button_of(&panel, "cpu")["widget"]["value"]["text"], "46");
    }

    /// C14: a page of slow ones is asked in more than one look, and each of them has
    /// its value.
    #[test]
    fn who_there_was_no_time_for_goes_in_the_next_look() {
        let (mut panel, _, widgets) = metered(&[CPU, RAM]);
        let start = Instant::now();
        let one_each = |panel: &mut TestPanel<InMemoryConfigStore>, at: u64| {
            let before = widgets.asks().len();
            panel.read_due_while(start + Duration::from_millis(at), &mut || {
                widgets.asks().len() == before
            });
            ["cpu", "ram"].map(|id| {
                let value = button_of(panel, id)["widget"]["value"].clone();
                value["text"].as_str().map(str::to_string)
            })
        };
        let some = |text: &str| Some(text.to_string());
        assert_eq!(one_each(&mut panel, 0), [some("46"), None]);
        assert_eq!(one_each(&mut panel, 100), [some("46"), some("61")]);
        assert_eq!(one_each(&mut panel, 200), [some("46"), some("61")]);
        assert_eq!(widgets.asks().len(), 2);
    }

    /// What is on screen changes, and not what was read.
    #[test]
    fn another_language_keeps_what_a_widget_said() {
        let (mut panel, _, widgets) = metered(&[CPU]);
        assert!(panel.read_due(Instant::now()));
        assert!(panel.set_own_language(LanguageTag::parse("es").unwrap()));
        assert_eq!(button_of(&panel, "cpu")["widget"]["value"]["text"], "46");
        assert_eq!(widgets.asks().len(), 1);
    }

    /// What was not read of a template is of that one: another has its own, and the same one
    /// mended has none.
    #[test]
    fn another_template_takes_what_was_not_read_with_it() {
        let file = "widgets/performance-meter/widget.yaml";
        let folder = |test: &str, says: &str| image_folder(test, &[(file, says.into())]);
        let wrong = folder("widget-wrong", "version: 2\n");
        let broken = folder("widget-broken", "looks: {");
        let well = folder("widget-well", "version: 1\n");
        let of = |folder: &Path| folder_package(folder, with_buttons(&[CPU]));
        let (mut panel, _, _) = metered(&[CPU]);
        let notes = |panel: &TestPanel<InMemoryConfigStore>| -> Vec<WidgetNote> {
            let notes = panel.widget_notes().into_iter();
            notes.map(|(_, note)| note).collect()
        };
        assert_eq!(notes(&panel), []);
        panel.switch_template("wrong/", &of(&wrong)).unwrap();
        assert_eq!(notes(&panel), [WidgetNote::UnknownVersion]);
        panel.switch_template("broken/", &of(&broken)).unwrap();
        assert_eq!(notes(&panel), [WidgetNote::NotYaml]);
        panel.put_edited(&of(&well)).unwrap();
        assert_eq!(notes(&panel), []);
        for folder in [wrong, broken, well] {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    /// A template without widgets asks for no drawing.
    #[test]
    fn only_the_looks_of_the_template_are_sent() {
        let plain = panel_with(ONE_BUTTON_TEMPLATE);
        assert_eq!(plain.widget_looks(), BTreeMap::new());
        let (panel, _, _) = metered(&[CPU]);
        let looks: Vec<String> = panel.widget_looks().into_keys().collect();
        assert_eq!(
            looks,
            ["performance-meter/gauge", "performance-meter/radar"]
        );
    }

    /// The panel is let go after the first that takes longer than a look may, however
    /// many there are.
    #[test]
    fn a_look_does_not_keep_the_panel_for_a_page_of_slow_ones() {
        let (panel, _, widgets) = metered(&[CPU, RAM]);
        widgets.set_brain(|ask| {
            std::thread::sleep(crate::readings::ASK_FOR + Duration::from_millis(5));
            Ok(FakeWidgets::measured(ask))
        });
        let panel = Mutex::new(panel);
        let start = Instant::now();
        for (at, asked) in [(0, 1), (100, 2), (200, 2)] {
            crate::readings::read_once(&panel, start + Duration::from_millis(at), || {});
            assert_eq!(widgets.asks().len(), asked, "{at}");
        }
    }

    // --- The widgets Plinth comes with, from the template to the panel ---

    /// A page with a button for each of `uses`, named by its place, `b0`, and with
    /// `more` in it; what it reads, and the widgets in `plugins/`.
    fn with_plinths_own(
        uses: &[&str],
        more: &str,
    ) -> (TestPanel<InMemoryConfigStore>, Arc<FakeReadings>) {
        let buttons: Vec<String> = (0..)
            .zip(uses)
            .map(|(col, with)| {
                format!(
                    "id: b{col}, position: {{ row: 0, col: {col} }}{more}, \
                     widget: {{ name: performance-meter, {with} }}"
                )
            })
            .collect();
        let buttons: Vec<&str> = buttons.iter().map(String::as_str).collect();
        let (mut panel, readings, _) = metered(&buttons);
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        panel.set_widgets(Arc::new(plinth_infra::plugins::WasmWidgets::builtin(&repo)));
        (panel, readings)
    }

    /// C7: the number is the only thing that changes, and it is written as the
    /// language of Plinth does.
    #[test]
    fn the_memory_in_gigabytes_has_the_drawing_it_has_in_percent() {
        const GIB: u64 = 1024 * 1024 * 1024;
        for look in ["radar", "gauge", "bar"] {
            let uses = ["percent", "gb"]
                .map(|unit| format!("look: {look}, params: {{ measure: memory, unit: {unit} }}"));
            let (mut panel, readings) = with_plinths_own(&[&uses[0], &uses[1]], "");
            let start = Instant::now();
            // 19.5 of 31.9 GB, and nearly all of them.
            for (step, used, percent, texts, level) in [
                (0, 195, "61", ["19.5", "19,5", "19,5"], "ok"),
                (1, 308, "97", ["30.8", "30,8", "30,8"], "alarm"),
            ] {
                let total_bytes = 319 * GIB / 10;
                readings.set_memory(Some(MemoryUse {
                    total_bytes,
                    available_bytes: total_bytes - used * GIB / 10,
                }));
                assert!(panel.read_due(start + EVERY * step));
                for (language, text) in ["en", "es", "fr"].into_iter().zip(texts) {
                    panel.set_own_language(LanguageTag::parse(language).unwrap());
                    let [mut in_percent, mut in_gigabytes] =
                        ["b0", "b1"].map(|id| button_of(&panel, id));
                    let value = |button: &mut serde_json::Value| {
                        button["id"].take();
                        button["col"].take();
                        button["widget"]["value"].take()
                    };
                    let said = |text, unit| serde_json::json!({ "text": text, "unit": unit });
                    assert_eq!(value(&mut in_percent), said(percent, "percent"));
                    assert_eq!(value(&mut in_gigabytes), said(text, "gb"), "{language}");
                    assert_eq!(in_percent, in_gigabytes, "{look}, {language}");
                    let widget = &in_gigabytes["widget"];
                    assert_eq!(widget["look"], format!("performance-meter/{look}"));
                    assert_eq!(widget["level"], level);
                    assert_eq!(widget["numbers"]["fill"].to_string(), percent);
                    assert_eq!(widget["numbers"]["warn"], 85);
                    assert_eq!(widget["numbers"]["alarm"], 95);
                }
            }
        }
    }

    /// C6: the key of a gauge and of a bar takes the colours of the warning and of
    /// the alarm, as it is touched too, whatever its own are; that of a radar, only
    /// those of the alarm. And the edge beats only in the radar.
    #[test]
    fn a_key_changes_with_the_levels_its_look_says() {
        let uses = ["look: radar", "look: gauge", "look: bar"];
        let green = r##", tone: success, style: { color.button.border: "#123456" }"##;
        let (mut panel, readings) = with_plinths_own(&uses, green);
        let toned = panel_with(&with_buttons(&[
            r#"id: warning, position: { row: 0, col: 0 }, tone: warning, keys: "m""#,
            r#"id: danger, position: { row: 0, col: 1 }, tone: danger, keys: "m""#,
        ]));
        let colours = |button: &serde_json::Value| {
            [
                "background-rest",
                "background-pressed",
                "text-rest",
                "border",
            ]
            .map(|part| {
                let colour = &button["style"][format!("--plinth-color-button-{part}")];
                colour.as_str().expect("it has one").to_string()
            })
        };
        let of = |tone: &str| colours(&button_of(&toned, tone));
        let start = Instant::now();
        let mut at = |step: u32, load: u8| {
            readings.set_cpu_load(Ok(Some(load)));
            panel.read_due(start + EVERY * step);
            ["b0", "b1", "b2"].map(|id| button_of(&panel, id))
        };
        let calm = at(0, 69).map(|button| colours(&button));
        assert_eq!(calm[0][3], "#123456");
        assert!(calm.iter().all(|one| *one == calm[0]));

        let warned = at(1, 70);
        assert_eq!(
            warned.clone().map(|button| colours(&button)),
            [calm[0].clone(), of("warning"), of("warning")]
        );
        assert!(warned
            .iter()
            .all(|button| button["widget"]["level"] == "warn"));

        let alarmed = at(2, 80);
        assert_eq!(
            alarmed.clone().map(|button| colours(&button)),
            [of("danger"), of("danger"), of("danger")]
        );
        let beats = alarmed.map(|button| button["widget"]["beats"].clone());
        assert_eq!(beats, [true, false, false]);

        assert_eq!(at(3, 46).map(|button| colours(&button)), calm);
    }

    /// C8: a dash, and nothing in the drawing, whichever it is.
    #[test]
    fn what_cannot_be_read_is_empty_in_every_look() {
        let uses = [
            "look: gauge",
            "look: bar",
            "look: gauge, params: { measure: memory, unit: gb }",
            "look: bar, params: { measure: memory, unit: gb }",
        ];
        let (mut panel, readings) = with_plinths_own(&uses, "");
        readings.set_cpu_load(Ok(None));
        readings.set_memory(None);
        panel.read_due(Instant::now());
        for (place, look) in ["gauge", "bar", "gauge", "bar"].into_iter().enumerate() {
            let widget = button_of(&panel, &format!("b{place}"))["widget"].clone();
            assert_eq!(widget["look"], format!("performance-meter/{look}"));
            assert_eq!(widget["value"], serde_json::Value::Null);
            assert_eq!(widget["level"], "ok");
            assert_eq!(widget["numbers"]["fill"], 0);
        }
    }

    /// C4: a button whose tap is the lock, or the one that keeps the mouse off, is red in the
    /// alarm while it is on too. Calm, its drawing is told from the key it has then.
    #[test]
    fn a_toggle_that_is_on_goes_red_in_the_alarm() {
        for look in ["radar", "gauge", "bar"] {
            let uses = format!("look: {look}");
            let (mut panel, readings) =
                with_plinths_own(&[&uses], r#", action: "app.toggle_lock""#);
            let toned = panel_with(&with_buttons(&[
                r#"id: danger, position: { row: 0, col: 1 }, tone: danger, keys: "m""#,
            ]));
            let red = button_of(&toned, "danger")["style"].clone();
            let red = |part: &str| red[format!("--plinth-color-button-{part}-rest")].clone();
            let start = Instant::now();
            let at = |panel: &mut TestPanel<InMemoryConfigStore>, step: u32, load: u8| {
                readings.set_cpu_load(Ok(Some(load)));
                panel.read_due(start + EVERY * step);
                button_of(panel, "b0")
            };
            let off = at(&mut panel, 0, 46);
            press_here(&mut panel, "b0").unwrap();
            assert!(panel.render().locked);

            let theme = panel.render().theme;
            let on = at(&mut panel, 1, 47);
            assert_eq!(
                on["style"], off["style"],
                "{look}: on, it is as the theme says"
            );
            let part = if look == "radar" { "signal" } else { "fill" };
            let hex = |colour: &str| {
                let byte = |at: usize| u8::from_str_radix(&colour[at..at + 2], 16).unwrap();
                plinth_domain::Srgb8 {
                    r: byte(1),
                    g: byte(3),
                    b: byte(5),
                }
            };
            let behind = hex(&theme["--plinth-color-button-background-toggled"]);
            let painted = on["widget"]["parts"][part].as_str().unwrap();
            let ratio = plinth_domain::contrast(hex(painted), behind);
            assert!(ratio >= 3.0, "{look}: {painted} is {ratio:.2}:1");

            let alarmed = at(&mut panel, 2, 91);
            for state in ["rest", "toggled"] {
                let of = |part: &str| {
                    alarmed["style"][format!("--plinth-color-button-{part}-{state}")].clone()
                };
                for part in ["background", "text"] {
                    assert_eq!(of(part), red(part), "{look}: {part}, {state}");
                }
            }
            assert_eq!(at(&mut panel, 3, 46)["style"], off["style"]);
        }
    }

    /// A text that shows the CPU and a widget that draws it are of the same reading, asked for
    /// once.
    #[test]
    fn a_text_and_a_widget_read_the_processor_once() {
        let text = r#"id: text, position: { row: 0, col: 2 }, label: "{value}", show: { source: system.cpu }"#;
        for buttons in [[CPU, text], [text, CPU]] {
            let (mut panel, readings, widgets) = metered(&buttons);
            // As the thread that reads gives them to every panel.
            let system = Arc::clone(&readings) as Arc<dyn SystemReadings>;
            let round = Arc::new(crate::readings::RoundReadings::new(system));
            panel.set_readings(Arc::clone(&round) as Arc<dyn SystemReadings>);
            let start = Instant::now();
            for step in 0..3 {
                readings.set_cpu_load(Ok(Some(50 + step)));
                round.new_round();
                assert!(panel.read_due(start + EVERY * u32::from(step)));
                let calls = usize::from(step) + 1;
                assert_eq!(readings.cpu_load_calls(), calls);
                assert_eq!(widgets.asks().len(), calls);
                let said = (50 + step).to_string();
                let shown = button_of(&panel, "cpu")["widget"]["value"]["text"].clone();
                assert_eq!(shown, said.as_str());
                let label = button_of(&panel, "text")["label"].to_string();
                assert!(label.contains(&said), "{label}");
            }
        }
    }

    // --- What the user chose of a widget ---

    use plinth_application::{OnePlugin, Stopped};
    use plinth_domain::testing::values;
    use plinth_domain::{ParamValue, WidgetName};

    /// What the user chose of the meter, and nothing of any other.
    fn of_the_meter(one: OnePlugin) -> PluginPrefs {
        let name = WidgetName::new("performance-meter").unwrap();
        PluginPrefs {
            plugins: [(name, one)].into(),
        }
    }

    fn off() -> PluginPrefs {
        of_the_meter(OnePlugin {
            off: true,
            ..OnePlugin::default()
        })
    }

    fn limits(all: &[(&str, i32)]) -> PluginPrefs {
        let all: Vec<_> = all
            .iter()
            .map(|(id, n)| (*id, ParamValue::Number(*n)))
            .collect();
        of_the_meter(OnePlugin {
            settings: values(&all),
            ..OnePlugin::default()
        })
    }

    /// C27: in their place, with their name and a dash, and what they do. Nobody asks its brain.
    /// It is the same for one that stopped by itself.
    #[test]
    fn off_its_keys_stay_with_their_tap() {
        let stopped = of_the_meter(OnePlugin {
            stopped: Some(Stopped {
                why: WidgetError::OutOfTime,
            }),
            ..OnePlugin::default()
        });
        for prefs in [off(), stopped] {
            let (mut panel, readings, widgets) = metered(&[CPU, RAM]);
            let calm = button_of(&panel, "cpu");
            let places = |panel: &TestPanel<InMemoryConfigStore>| -> Vec<String> {
                let view = panel.render().view.page;
                view.components.into_iter().map(|one| one.id).collect()
            };
            let before = places(&panel);
            let start = Instant::now();
            readings.set_cpu_load(Ok(Some(91)));
            assert!(panel.read_due(start));
            assert_eq!(button_of(&panel, "cpu")["widget"]["level"], "alarm");
            let asked = widgets.asks().len();

            assert!(panel.set_plugin_prefs(&prefs), "{prefs:?}");

            for step in 0..4 {
                // At once, and for as long as it is so.
                panel.read_due(start + EVERY * step + Duration::from_millis(1));
                for (id, name) in [("cpu", "CPU"), ("ram", "RAM")] {
                    let button = button_of(&panel, id);
                    assert_eq!(button["label"], name);
                    assert_eq!(button["widget"]["value"], serde_json::Value::Null, "{id}");
                    assert_eq!(button["widget"]["level"], "ok", "{id}");
                }
                // Nothing of the alarm stays on its key.
                assert_eq!(button_of(&panel, "cpu")["style"], calm["style"]);
                assert_eq!(places(&panel), before);
            }
            assert_eq!(widgets.asks().len(), asked, "its brain was asked");

            assert_eq!(button_of(&panel, "cpu")["enabled"], true);
            press_here(&mut panel, "cpu").unwrap();
            let sent = panel.input().recorded();
            assert!(sent.contains(&KeyEvent::down(ScanCode(1))), "{sent:?}");
        }
    }

    /// C27: before the two seconds, and with its drawing, which the page asks for only with a
    /// new template.
    #[test]
    fn on_again_its_keys_are_back_at_once() {
        let (mut panel, _, widgets) = metered(&[CPU, RAM]);
        panel.set_plugin_prefs(&off());
        let start = Instant::now();
        panel.read_due(start);
        assert_eq!(
            widgets.asks(),
            vec![],
            "off from the start it is never asked"
        );
        let looks = panel.widget_looks();

        assert!(panel.set_plugin_prefs(&PluginPrefs::default()));
        assert!(panel.read_due(start + Duration::from_millis(1)));

        for (id, value) in [("cpu", "46"), ("ram", "61")] {
            let widget = button_of(&panel, id)["widget"].clone();
            assert_eq!(widget["value"]["text"], value, "{id}");
            let look = widget["look"].as_str().unwrap();
            assert!(
                looks.contains_key(look),
                "{look} is not in {:?}",
                looks.keys()
            );
        }
    }

    /// C24: with what was read last, and not two seconds after. To read the processor again so
    /// soon would be another number, and not a better one.
    #[test]
    fn a_limit_that_changes_is_seen_at_once() {
        let (mut panel, readings, widgets) = metered(&[CPU]);
        let start = Instant::now();
        assert!(panel.read_due(start));
        readings.set_cpu_load(Ok(Some(7)));
        let steps: [(&[(&str, i32)], &str); 4] = [
            (&[("cpu_warn", 40)], "warn"),
            (&[("cpu_warn", 30), ("cpu_alarm", 40)], "alarm"),
            // At it, and not over it.
            (&[("cpu_warn", 46)], "warn"),
            (&[], "ok"),
        ];
        for (step, (mine, level)) in (1..).zip(steps) {
            assert!(panel.set_plugin_prefs(&limits(mine)), "{mine:?}");
            panel.read_due(start + Duration::from_millis(step * 100));
            let widget = button_of(&panel, "cpu")["widget"].clone();
            assert_eq!(widget["level"], level, "{mine:?}");
            assert_eq!(widget["value"]["text"], "46", "{mine:?}");
        }
        assert_eq!(widgets.asks().len(), 5);
        assert_eq!(readings.cpu_load_calls(), 1);
        // And then it goes on as always.
        assert!(panel.read_due(start + EVERY + Duration::from_millis(500)));
        assert_eq!(button_of(&panel, "cpu")["widget"]["value"]["text"], "7");
    }

    /// The same once more, or of a widget that is on no button, tells nobody and asks nothing.
    #[test]
    fn what_is_already_so_changes_nothing() {
        let (mut panel, _, widgets) = metered(&[CPU]);
        let start = Instant::now();
        panel.set_plugin_prefs(&limits(&[("cpu_warn", 40)]));
        assert!(panel.read_due(start));
        let asked = widgets.asks().len();
        assert!(!panel.set_plugin_prefs(&limits(&[("cpu_warn", 40)])));
        assert!(!panel.read_due(start + Duration::from_millis(100)));
        assert_eq!(widgets.asks().len(), asked);
        assert_eq!(button_of(&panel, "cpu")["widget"]["level"], "warn");

        let mut plain = panel_with(ONE_BUTTON_TEMPLATE);
        assert!(!plain.set_plugin_prefs(&off()));
    }

    /// The load of the processor is what it did since the time before, so one measured a moment
    /// after another says little. A page of slow ones takes several looks, and all of them show
    /// the one reading there is every two seconds.
    #[test]
    fn who_was_left_for_later_shows_what_the_first_ones_did() {
        let bar = |id: &str, col: u8| {
            format!("id: {id}, position: {{ row: 0, col: {col} }}, widget: {{ name: performance-meter, look: gauge }}")
        };
        let (second, third) = (bar("second", 1), bar("third", 2));
        let (mut panel, readings, widgets) = metered(&[CPU, &second, &third]);
        let system = Arc::clone(&readings) as Arc<dyn SystemReadings>;
        // As the thread that reads gives them to every panel.
        let round = Arc::new(crate::readings::RoundReadings::new(system));
        panel.set_readings(Arc::clone(&round) as Arc<dyn SystemReadings>);
        let start = Instant::now();
        for look in 0..60_u32 {
            // Of each look only the first of those due is asked.
            let (turn, place) = (look / 20, look % 20);
            let (now, moment_after) = (50 + turn, 90);
            let load = if place == 0 { now } else { moment_after };
            readings.set_cpu_load(Ok(Some(u8::try_from(load).unwrap())));
            round.new_round();
            let before = widgets.asks().len();
            let at = start + crate::readings::READ_EVERY * look;
            panel.read_due_while(at, &mut || widgets.asks().len() == before);
            if place == 5 {
                for id in ["cpu", "second", "third"] {
                    let value = button_of(&panel, id)["widget"]["value"]["text"].clone();
                    assert_eq!(value, now.to_string().as_str(), "{id}, in the turn {turn}");
                }
            }
        }
        assert_eq!(readings.cpu_load_calls(), 3);
    }
}
