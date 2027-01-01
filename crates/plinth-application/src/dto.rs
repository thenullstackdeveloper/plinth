//! Output DTOs toward the UI. They live here, not in the domain.
//!
//! **DTO-omission test rule:** `RenderState` describes *what to render*, never
//! *which key is emitted*. It contains no `ScanCode`, no `KeyBinding`, no
//! resolution detail. Adding a field that leaks that breaks the `tests` test and
//! forces a conscious decision.

use std::collections::BTreeMap;

use plinth_domain::{Effects, FolderId, GestureTimes, Level, SidebarSide, ViewKey, Word};

use crate::widgets::Shape;

/// An action as the UI sees it: only its nature, no keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionKind {
    /// App action (navigate, lock, sidebar). The UI may render it differently.
    App,
    /// Game action: the UI only knows it "does something in the game".
    Game,
    /// Literal keys from the template. Like `Game`, the UI never sees which.
    Keys,
    /// A sequence of steps (keys and waits). The UI never sees which.
    Steps,
    /// A key a gesture holds down until the next gesture. The UI never sees
    /// which.
    Hold,
    /// No tap: the button only shows a value and is not pressed.
    None,
}

/// What a button keeps running, as the UI sees it: only its kind, never
/// its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    /// It holds a key down.
    Holding,
    /// It runs a loop.
    Looping,
    /// It repeats while the finger stays on it.
    Repeating,
}

/// A component ready to render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentView {
    pub id: String,
    pub row: u16,
    pub col: u16,
    /// The rows and columns it covers from `row` and `col`; 1 and 1 for a
    /// button of one cell, as every sidebar button is.
    pub row_span: u16,
    pub col_span: u16,
    pub label: Option<String>,
    /// The smaller line under the label, in the template's language and
    /// with the value of its source written in, like `label`. Never the
    /// button's name.
    pub sublabel: Option<String>,
    /// The icon next to the label, as an id of the template's images like
    /// `image_id`.
    pub icon_id: Option<String>,
    /// The image that fills the button, as `t<generation>i<index>`: an id of
    /// the template's images, never their bytes.
    pub image_id: Option<String>,
    /// The label is hidden from view; it stays the button's name.
    pub hide_label: bool,
    /// The button's own colours as CSS custom properties: only those its
    /// `style` gives, so the rest keep the theme. Empty when it has none.
    pub style: Vec<ThemeVar>,
    pub action_kind: ActionKind,
    /// What the button does on a long press, `None` when it has none.
    pub long_press: Option<GestureView>,
    /// What the button does on a double tap, `None` when it has none.
    pub double_tap: Option<GestureView>,
    /// Whether a tap now would do what the key says: false when the lock or
    /// the view would refuse it.
    pub enabled: bool,
    /// What the button keeps running now, `None` when nothing.
    pub active: Option<ActiveView>,
    /// The widget it shows, `None` when it has none.
    pub widget: Option<WidgetView>,
}

/// The widget of a button, ready to render: what its brain answered, already
/// checked, and how its drawing is painted. How its key is painted is in the
/// `style` and the `image_id` of its [`ComponentView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetView {
    /// The key of its drawing ([`look_key`](crate::widgets::look_key)); empty for
    /// a widget nobody has, which has none.
    pub look: String,
    pub shape: Shape,
    pub level: Level,
    /// Whether the edge of the key beats in the alarm.
    pub beats: bool,
    /// What the brain tells its drawing. Empty until it has answered.
    pub numbers: BTreeMap<Word, i32>,
    /// The parts of the drawing, each as CSS writes it.
    pub parts: BTreeMap<Word, String>,
    /// `None` for a value not read yet, or that cannot be read.
    pub value: Option<WidgetValueView>,
    /// The value is hidden from view.
    pub hide_value: bool,
}

/// The value of a widget: its number, written as the language of the template
/// does, and its unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetValueView {
    pub text: String,
    pub unit: WidgetUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetUnit {
    Percent,
    Gigabytes,
}

/// A gesture of a button other than the tap, as the UI sees it: only
/// whether it would do what it says now, never what it sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureView {
    /// Whether the gesture now would do what it says: false when the lock or
    /// the view would refuse it.
    pub enabled: bool,
}

/// A page ready to render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageView {
    pub components: Vec<ComponentView>,
    /// Grid rows: the largest component `row + row_span`.
    pub rows: u32,
    /// Grid columns: the largest component `col + col_span`.
    pub cols: u32,
    /// The background the page shows, its own or the template's default, as
    /// an id of the template's images like `image_id`.
    pub background_id: Option<String>,
}

/// One design token as a CSS custom property: `--plinth-color-button-background-rest`
/// and `#262a3b`. Presentation only, so it may cross to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeVar {
    pub name: String,
    pub value: String,
}

/// One open folder on the way to the view on screen: its id, and the name
/// the panel shows for it, its `name` or, without one, its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    pub id: FolderId,
    pub name: String,
}

/// The view on screen: its key, where its page sits in its deck, and the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentView {
    pub key: ViewKey,
    /// The page's place in its deck, from 0, and how many pages the deck has.
    pub page_index: usize,
    pub page_count: usize,
    /// The open folders, outermost first; empty at the root.
    pub trail: Vec<Crumb>,
    /// The `name` of the page on screen, if it has one.
    pub page_name: Option<String>,
    pub page: PageView,
}

/// The full render state: everything the UI needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderState {
    /// The view on screen.
    pub view: CurrentView,
    pub sidebar: Vec<ComponentView>,
    pub sidebar_side: SidebarSide,
    pub locked: bool,
    /// Whether a swipe now would change page: always while unlocked, and
    /// while locked only if the template lets the swipe through the lock.
    pub can_swipe: bool,
    /// The template's resolved theme, every token of the catalog.
    pub theme: Vec<ThemeVar>,
    /// How long the change of page takes, from `motion.page-transition.duration`.
    pub page_transition_ms: u16,
    /// The template's change of page, press feedback and long-press
    /// feedback, from the catalogue.
    pub effects: Effects,
    /// How long a press is held before it is a long press, and how soon a
    /// second tap makes a double tap.
    pub gestures: GestureTimes,
    /// The id of the one image behind the whole panel, pages and sidebar
    /// alike, if the template has one.
    pub panel_background_id: Option<String>,
}
