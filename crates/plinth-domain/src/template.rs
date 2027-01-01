//! The template: root of the first aggregate. Immutable once built.
//!
//! `TemplateBuilder::build` is the only way to a `Template`: it takes every
//! part by name and checks every business invariant (pages, unique ids,
//! cells, looks, references, folders, images) in one documented order,
//! here and not in infra. An invalid `Template` cannot be constructed.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use crate::action::{Action, AppAction, LauncherName, LoopAction, Ref};
use crate::error::{FitArea, InvalidCode, Location, TemplateInvalid};
use crate::gesture::{Gesture, GestureTimes};
use crate::image::{ImageAsset, ImagePath, ImageRef};
use crate::key::{limits, ComponentPosition, SchemaVersion, SidebarSide, VisualProps};
use crate::language::{choose, decimal_mark, LanguageEntry, LanguageTag};
use crate::nav::{DeckIndex, NavIntent};
use crate::runtime::LockRule;
use crate::show::{Condition, Face, Reading, Show, Source};
use crate::theme::{GridSize, PanelSize, Theme, ThemeName, ThemeOverrides, Tone, LAYOUT_TOKENS};
use crate::view::{DeckId, DisplayName, FolderId, PageId, ViewKey};
use crate::widget::{WidgetLooks, WidgetName, WidgetUse};

/// Identifier of a component, unique within the template.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ComponentId(String);

impl ComponentId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Template traceability metadata (keybind drift across patches).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateMetadata {
    pub game: String,
    pub version: String,
    pub author: String,
    /// Where an imported template came from; `None` for one written by
    /// hand. Plinth does not behave differently for it: it marks a template
    /// whose images may be someone else's and that has an
    /// `import-report.json` next to it.
    pub imported_from: Option<ImportedFrom>,
    /// What people call it; `None` for one that does not say it, which goes
    /// by the name of its folder or its file.
    pub title: Option<TemplateTitle>,
    /// Its title in the other languages that have one.
    pub titles: BTreeMap<LanguageTag, TemplateTitle>,
}

/// The longest title a template may have, in characters and not in bytes.
pub const MAX_TITLE_CHARS: usize = 40;

/// Why a text is not the title of a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleProblem {
    /// It has more than one line.
    LineBreak,
    /// It has nothing, or only spaces.
    Empty,
    /// It has more than [`MAX_TITLE_CHARS`].
    TooLong,
}

impl std::fmt::Display for TitleProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::LineBreak => "it holds a line break",
            Self::Empty => "it is empty",
            Self::TooLong => "it is longer than 40 characters",
        })
    }
}

/// What people call a template.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TemplateTitle(String);

impl TemplateTitle {
    /// A title as a template writes it, which is kept so: no line break, not
    /// empty or only spaces, and at most [`MAX_TITLE_CHARS`] characters. It
    /// stops at the first of these that fails.
    pub fn new(raw: &str) -> Result<Self, TitleProblem> {
        if raw.contains(['\n', '\r']) {
            return Err(TitleProblem::LineBreak);
        }
        if raw.trim().is_empty() {
            return Err(TitleProblem::Empty);
        }
        if raw.chars().count() > MAX_TITLE_CHARS {
            return Err(TitleProblem::TooLong);
        }
        Ok(Self(raw.to_string()))
    }

    /// `raw` in one line, without spaces at its ends and cut to
    /// [`MAX_TITLE_CHARS`] with ` n` after it; `None` if nothing is left.
    pub fn numbered(raw: &str, n: Option<u32>) -> Option<Self> {
        let lines = raw.split(['\n', '\r']).map(str::trim);
        let line = lines.filter(|line| !line.is_empty()).collect::<Vec<_>>();
        let line = line.join(" ");
        let number = n.map_or_else(String::new, |n| format!(" {n}"));
        let room = MAX_TITLE_CHARS.saturating_sub(number.chars().count());
        let kept: String = line.chars().take(room).collect();
        let kept = kept.trim_end();
        (!kept.is_empty()).then(|| Self(format!("{kept}{number}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The app and the profile a template was imported from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedFrom {
    pub app: ImportApp,
    /// The format of the profile, as the app writes it (`"3.0"`).
    pub format: String,
    /// The profile's name.
    pub profile: String,
}

/// An app Plinth imports profiles from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportApp {
    /// Elgato's Stream Deck (`streamdeck`).
    StreamDeck,
}

/// What a tap on a button turns on and off in the panel itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelToggle {
    Lock,
    MouseGuard,
}

/// An actionable panel component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub id: ComponentId,
    pub position: ComponentPosition,
    pub visual: VisualProps,
    /// The button's own colours, over the template's theme: only the tokens
    /// its `style` gives. Empty for a button that has none.
    pub style: ThemeOverrides,
    /// The colour function the button asks for, under its `style`; `None`
    /// for a button that asks for none.
    pub tone: Option<Tone>,
    /// What a tap fires, `None` for a button that only shows a source,
    /// which is not a button to press, or a widget.
    pub action: Option<Action>,
    /// What a long press fires, `None` for a button without one.
    pub long_press: Option<Action>,
    /// The source whose value the button shows in its label, where it
    /// says `{value}`; `None` for a button that shows none.
    pub show: Option<Show>,
    /// The widget the button shows; `None` for a button without one.
    pub widget: Option<WidgetUse>,
    /// What a double tap fires, `None` for a button without one.
    pub double_tap: Option<Action>,
    /// What the template wrote for `disabled_when_locked`: whether the
    /// button stops working while the panel is locked, whatever the
    /// gesture. `None` when it does not say, so the rule of each gesture is
    /// the default of its action.
    pub disabled_when_locked: Option<bool>,
    /// What the template wrote for `block_other_presses`: whether, while a
    /// press on this button runs, a press on any button, this one too, is
    /// dropped. `None` when it does not say, which blocks.
    pub block_other_presses: Option<bool>,
    /// What the template wrote for `stop_on_key`: whether the button stops
    /// showing its `hold` as on when its key goes up on the keyboard.
    /// `None` when it does not say, which stops. Only a button with a
    /// `hold` can write it.
    pub stop_on_key: Option<bool>,
    /// What the button does and says in each language it declares: the
    /// actions of its gestures and its texts, each one its own when the entry
    /// does not say. Empty for a button with none.
    pub languages: BTreeMap<LanguageTag, LanguageEntry>,
}

impl Component {
    /// Whether a press on any button, this one too, is dropped while a press
    /// on this one runs: what its `block_other_presses` says, `true` when it
    /// says nothing. When `false`, that press waits and runs once this one ends.
    pub fn blocks_other_presses(&self) -> bool {
        self.block_other_presses.unwrap_or(true)
    }

    /// Whether the button forgets its `hold` when its key goes up on the
    /// keyboard, without sending anything: what its `stop_on_key` says,
    /// `true` when it says nothing.
    pub fn stops_on_key(&self) -> bool {
        self.stop_on_key.unwrap_or(true)
    }

    /// What the lock does to a tap on this button: its
    /// [`Component::lock_rule_for`] the tap.
    pub fn lock_rule(&self) -> LockRule {
        self.lock_rule_for(Gesture::Tap)
    }

    /// What the lock does to `gesture` on this button: what its
    /// `disabled_when_locked` says, for every gesture, or the default of the
    /// gesture's own action when it says nothing. The lock toggle always
    /// `Allows`, whatever it says, so the panel can always be unlocked, and
    /// so does a gesture of a button with neither it nor a tap, which fires
    /// nothing. A gesture the button does not have follows its tap.
    pub fn lock_rule_for(&self, gesture: Gesture) -> LockRule {
        let Some(action) = self.action_for(gesture).or(self.action.as_ref()) else {
            return LockRule::Allows;
        };
        if matches!(self.action, Some(Action::App(AppAction::ToggleLock))) {
            return LockRule::Allows;
        }
        match self.disabled_when_locked {
            Some(true) => LockRule::Blocks,
            Some(false) => LockRule::Allows,
            None => LockRule::default_for(action),
        }
    }

    /// Whether a tap on it closes Plinth.
    pub fn quits(&self) -> bool {
        matches!(self.action, Some(Action::App(AppAction::Quit)))
    }

    /// What a tap on it turns on and off in the panel: the lock, or the mouse kept off it.
    pub fn panel_toggle(&self) -> Option<PanelToggle> {
        match self.action {
            Some(Action::App(AppAction::ToggleLock)) => Some(PanelToggle::Lock),
            Some(Action::App(AppAction::ToggleMouseGuard)) => Some(PanelToggle::MouseGuard),
            _ => None,
        }
    }

    /// Whether with the face `face`, or with none, it is as it looks while what it turns is on.
    /// Never for one that writes no states: then it is on as the theme says.
    pub fn is_on_with(&self, face: Option<usize>) -> bool {
        if self.panel_toggle().is_none() {
            return false;
        }
        let is = |face: &Face, on: bool| face.condition == Condition::Value(on);
        let faces = faces(self);
        match face {
            Some(index) => faces.get(index).is_some_and(|face| is(face, true)),
            // The button itself is what is seen on when only how it is off is written.
            None => {
                faces.iter().any(|face| is(face, false)) && !faces.iter().any(|face| is(face, true))
            }
        }
    }

    /// What `gesture` fires on this button: the tap's action for a tap,
    /// the long press's for a long press, the double tap's for a double
    /// tap, the tap's for the pointer going down only when the tap is a
    /// `repeat`, and `None` for a gesture it does not have.
    pub fn action_for(&self, gesture: Gesture) -> Option<&Action> {
        match gesture {
            Gesture::Tap => self.action.as_ref(),
            Gesture::LongPress => self.long_press.as_ref(),
            Gesture::DoubleTap => self.double_tap.as_ref(),
            Gesture::Down => self
                .action
                .as_ref()
                .filter(|tap| matches!(tap, Action::Repeat(_))),
        }
    }

    /// Every gesture the button has, with the action it fires, the tap
    /// first.
    pub fn actions(&self) -> impl Iterator<Item = (Gesture, &Action)> + '_ {
        Gesture::ALL
            .into_iter()
            .filter_map(|gesture| self.action_for(gesture).map(|action| (gesture, action)))
    }

    /// The button with its face `index` applied, counting from 0: the
    /// face's label, sublabel, icon, image, tone and tap instead of the
    /// button's, where
    /// it gives them, and its style over the button's, token by token. A face
    /// the button does not have leaves it as it is written. What the checks
    /// of each face go on.
    pub fn with_face(&self, index: usize) -> Component {
        let mut faced = self.clone();
        let Some(face) = self.show.as_ref().and_then(|show| show.faces.get(index)) else {
            return faced;
        };
        if let Some(label) = &face.label {
            faced.visual.label = Some(label.clone());
        }
        if let Some(sublabel) = &face.sublabel {
            faced.visual.sublabel = Some(sublabel.clone());
        }
        if face.icon.is_some() {
            faced.visual.icon = face.icon;
        }
        if face.image.is_some() {
            faced.visual.image = face.image;
        }
        faced.style = self.style.merged(&face.style);
        if face.tone.is_some() {
            faced.tone = face.tone;
        }
        if let Some(tap) = &face.tap {
            faced.action = Some(tap.clone());
        }
        faced
    }

    /// The button as it shows for `reading`, the last reading of its
    /// source: the face its `show` chooses, or the button as it is written,
    /// with `{value}` in its label and its sublabel replaced by the value it
    /// shows
    /// ([`Show::text`]). A button that shows no source is as it is written,
    /// `{value}` and all. The view, the press and the lock go on it.
    pub fn faced(&self, reading: Option<&Reading>) -> Component {
        let Some(show) = &self.show else {
            return self.clone();
        };
        let mut faced = match show.face_for(reading) {
            Some(index) => self.with_face(index),
            None => self.clone(),
        };
        let value = show.text(reading);
        for text in [&mut faced.visual.label, &mut faced.visual.sublabel]
            .into_iter()
            .flatten()
        {
            *text = text.replace(VALUE, &value);
        }
        faced
    }
}

/// Where a label shows the value of its button's source.
pub const VALUE: &str = "{value}";

/// A page: a grid of components. A template's page cannot be empty; the
/// one page of the root [`Template::shown`] keeps when no other is left
/// can.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    id: PageId,
    components: Vec<Component>,
    /// The least grid the page spans: the `grid` its template declares
    /// for it, its own or the template's, or none; and the grid it spanned
    /// for one [`Template::shown`] took buttons from, so the holes they
    /// leave stay.
    min_grid: GridSize,
    /// The page's own background, which replaces the template's default.
    background: Option<ImageRef>,
    /// The name people read for the page, apart from its id.
    name: Option<DisplayName>,
    /// The name people read for the page in other languages, by language.
    names: BTreeMap<LanguageTag, DisplayName>,
}

impl Page {
    /// The page's id, as its template declares it.
    pub fn id(&self) -> &PageId {
        &self.id
    }

    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// The same page with its own background, or none to take the
    /// template's default.
    pub fn with_background(mut self, background: Option<ImageRef>) -> Self {
        self.background = background;
        self
    }

    /// The same page with the least grid it spans, its template's `grid`
    /// or its own: its buttons can make it larger, never smaller. None
    /// leaves the page as it is.
    pub fn with_min_grid(mut self, grid: Option<GridSize>) -> Self {
        if let Some(grid) = grid {
            self.min_grid = grid;
        }
        self
    }

    /// The same page with a display name, or none.
    pub fn with_name(mut self, name: Option<DisplayName>) -> Self {
        self.name = name;
        self
    }

    /// The page's display name, if its template gives one.
    pub fn name(&self) -> Option<&DisplayName> {
        self.name.as_ref()
    }

    /// The same page with its display names in other languages, by
    /// language: in one of them it shows that name, with or without a
    /// `name` of its own.
    pub fn with_names(mut self, names: BTreeMap<LanguageTag, DisplayName>) -> Self {
        self.names = names;
        self
    }

    /// The page's display names in other languages, by language.
    pub fn names(&self) -> &BTreeMap<LanguageTag, DisplayName> {
        &self.names
    }

    /// The rows and columns the page spans: the largest `row + row_span` and
    /// `col + col_span`, where its last buttons end, and at least its
    /// declared `grid` and the grid of the template's page for one
    /// [`Template::shown`] took buttons from.
    pub fn grid_size(&self) -> GridSize {
        let end = |pick: fn(&ComponentPosition) -> (u16, u16)| {
            self.components
                .iter()
                .map(|c| {
                    let (start, span) = pick(&c.position);
                    u32::from(start) + u32::from(span)
                })
                .max()
                .unwrap_or(0)
        };
        GridSize {
            rows: end(|p| (p.row, p.row_span)).max(self.min_grid.rows),
            cols: end(|p| (p.col, p.col_span)).max(self.min_grid.cols),
        }
    }

    /// The same page with only `components`, which may be none, over the
    /// grid it spans now: what [`Template::shown`] keeps of it. With all of
    /// its own, the page itself.
    fn keeping(&self, components: Vec<Component>) -> Page {
        if components == self.components {
            return self.clone();
        }
        Page {
            components,
            min_grid: self.grid_size(),
            ..self.clone()
        }
    }
}

/// What a folder does after a key of one of its pages is sent: closes,
/// goes back to the root, or stays open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AfterPress {
    /// The folder closes, back to the view it was opened from.
    #[default]
    Close,
    /// The panel goes back to the root deck.
    Home,
    /// The folder stays open.
    Stay,
}

/// A folder: a deck of pages that opens over the view it is opened from.
/// Like the root, it cannot be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    id: FolderId,
    after_press: AfterPress,
    pages: Vec<Page>,
    /// The name people read for the folder, apart from its id.
    name: Option<DisplayName>,
    /// The name people read for the folder in other languages, by language.
    names: BTreeMap<LanguageTag, DisplayName>,
}

impl Folder {
    /// A folder of `pages`. No pages is `EmptyTemplate`, as with
    /// `Page::new`; a template cannot write one (the schema asks for at
    /// least one page).
    pub fn new(
        id: FolderId,
        after_press: AfterPress,
        pages: Vec<Page>,
    ) -> Result<Folder, TemplateInvalid> {
        if pages.is_empty() {
            return Err(InvalidCode::EmptyTemplate.into());
        }
        Ok(Self {
            id,
            after_press,
            pages,
            name: None,
            names: BTreeMap::new(),
        })
    }

    pub fn id(&self) -> &FolderId {
        &self.id
    }

    pub fn after_press(&self) -> AfterPress {
        self.after_press
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// The same folder with a display name, or none.
    pub fn with_name(mut self, name: Option<DisplayName>) -> Self {
        self.name = name;
        self
    }

    /// The folder's display name, if its template gives one.
    pub fn name(&self) -> Option<&DisplayName> {
        self.name.as_ref()
    }

    /// The same folder with its display names in other languages, by
    /// language: in one of them it shows that name, with or without a
    /// `name` of its own.
    pub fn with_names(mut self, names: BTreeMap<LanguageTag, DisplayName>) -> Self {
        self.names = names;
        self
    }

    /// The folder's display names in other languages, by language.
    pub fn names(&self) -> &BTreeMap<LanguageTag, DisplayName> {
        &self.names
    }
}

/// The sidebar: default side + its components (lock, navigation…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sidebar {
    pub default_side: SidebarSide,
    pub components: Vec<Component>,
}

/// A group of components with its own layout rules: a page of the grid or
/// the sidebar column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Container<'a> {
    /// A page of the grid, by the view that shows it: its deck and its id.
    Page { key: ViewKey, page: &'a Page },
    /// The sidebar column.
    Sidebar(&'a Sidebar),
}

impl<'a> Container<'a> {
    /// The components the container holds, in template order.
    pub fn components(&self) -> &'a [Component] {
        match self {
            Container::Page { page, .. } => {
                let page: &'a Page = page;
                &page.components
            }
            Container::Sidebar(sidebar) => &sidebar.components,
        }
    }
}

/// What one view shows: a page of its deck and the sidebar. The one
/// answer to "what is on screen" for the fit check and for a press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visible<'a> {
    key: ViewKey,
    page: &'a Page,
    sidebar: &'a Sidebar,
}

impl<'a> Visible<'a> {
    pub fn key(&self) -> &ViewKey {
        &self.key
    }

    pub fn page(&self) -> &'a Page {
        self.page
    }

    pub fn sidebar(&self) -> &'a Sidebar {
        self.sidebar
    }

    /// The page, then the sidebar, as `Template::containers` names them.
    pub fn containers(&self) -> [Container<'a>; 2] {
        [
            Container::Page {
                key: self.key.clone(),
                page: self.page,
            },
            Container::Sidebar(self.sidebar),
        ]
    }

    /// The component `id` if it is on screen in this view: on its page or
    /// in the sidebar.
    pub fn find(&self, id: &ComponentId) -> Option<&'a Component> {
        self.containers()
            .into_iter()
            .flat_map(|c| c.components().iter())
            .find(|c| &c.id == id)
    }
}

/// Every page of `pages` (the root deck) and of `folders`, each with the
/// key of its view: the root's pages in order, then each folder's pages,
/// in the order the folders are declared.
fn deck_pages<'a>(
    pages: &'a [Page],
    folders: &'a [Folder],
) -> impl Iterator<Item = (ViewKey, &'a Page)> + 'a {
    let root = pages
        .iter()
        .map(|page| (ViewKey::root(page.id().clone()), page));
    let folders = folders.iter().flat_map(|folder| {
        folder.pages.iter().map(move |page| {
            let deck = DeckId::Folder(folder.id.clone());
            (ViewKey::new(deck, page.id().clone()), page)
        })
    });
    root.chain(folders)
}

/// The containers of `pages`, `folders` and `sidebar`: the root's pages in
/// order, then each folder's pages, then the sidebar. The one walk every
/// check over all components goes through.
pub(crate) fn containers<'a>(
    pages: &'a [Page],
    folders: &'a [Folder],
    sidebar: &'a Sidebar,
) -> impl Iterator<Item = Container<'a>> + 'a {
    deck_pages(pages, folders)
        .map(|(key, page)| Container::Page { key, page })
        .chain(std::iter::once(Container::Sidebar(sidebar)))
}

/// How the panel changes from one page to another, from the template's
/// closed catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTransition {
    /// The pages slide across, the leaving one out and the new one in.
    Slide,
    /// The pages fade into each other, without moving.
    Fade,
    /// The new page replaces the old one at once.
    None,
}

/// How a button reacts while it is held down, from the template's closed
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressEffect {
    /// It takes `color.button.background.pressed`.
    Lighten,
    /// It shrinks a little and keeps its colour.
    Sink,
    /// No visual reaction.
    None,
}

/// How a button shows a long press coming, from the template's closed
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongPressEffect {
    /// A layer rises from the bottom of the button while it is held, and
    /// flashes when the long press fires.
    Fill,
    /// Only the flash when the long press fires.
    Pulse,
    /// No visual sign.
    None,
}

/// How a button shows the key it holds down, from the template's closed
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldEffect {
    /// A fixed border of `color.button.background.toggled`.
    Glow,
    /// No visual sign.
    None,
}

/// How a button shows the loop it runs, from the template's closed
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopEffect {
    /// A border of `color.button.background.toggled` that beats with the
    /// loop, never more than twice a second; fixed with Reduce motion.
    Pulse,
    /// A fixed border of `color.button.background.toggled`, as a held key's.
    Glow,
    /// No visual sign.
    None,
}

/// The template's effects, for every button and page: the change of page,
/// the feedback of a press, the coming of a long press, a held key and a
/// running loop. The durations stay the theme's `motion.page-transition.duration`
/// and `motion.press-feedback.duration`, and the template's
/// `GestureTimes::long_press`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    pub page_transition: PageTransition,
    pub press: PressEffect,
    pub long_press: LongPressEffect,
    pub hold: HoldEffect,
    /// The template's `effects.loop` (`loop` is a keyword).
    pub loop_effect: LoopEffect,
}

/// What a template without `effects` gets: the slide and the lighten of
/// before the catalogue, the fill, the glow and the pulse.
impl Default for Effects {
    fn default() -> Self {
        Self {
            page_transition: PageTransition::Slide,
            press: PressEffect::Lighten,
            long_press: LongPressEffect::Fill,
            hold: HoldEffect::Glow,
            loop_effect: LoopEffect::Pulse,
        }
    }
}

/// The only way to a `Template`. Every part is named; `build` checks them
/// all, so no part can be set after the checks.
#[derive(Debug, Clone)]
#[must_use]
pub struct TemplateBuilder {
    version: SchemaVersion,
    metadata: TemplateMetadata,
    pages: Vec<Page>,
    folders: Vec<Folder>,
    sidebar: Sidebar,
    theme: Theme,
    theme_base: Option<ThemeName>,
    images: Vec<ImageAsset>,
    background: Option<ImageRef>,
    panel_background: Option<ImageRef>,
    effects: Effects,
    gestures: GestureTimes,
    swipe_disabled_when_locked: Option<bool>,
    english_base: bool,
    widgets: BTreeMap<WidgetName, WidgetLooks>,
    widget_pictures: BTreeMap<ImagePath, ImageRef>,
}

impl TemplateBuilder {
    /// A template declared for `version`. Until a part is given it has no
    /// pages, no folders, a right sidebar with no buttons, an empty theme, no images,
    /// no default background, no panel background, `Effects::default()`, `GestureTimes::default()`,
    /// nothing said about the swipe while locked, and nothing said about the language it is in.
    pub fn new(version: SchemaVersion, metadata: TemplateMetadata) -> Self {
        Self {
            version,
            metadata,
            pages: Vec::new(),
            folders: Vec::new(),
            sidebar: Sidebar {
                default_side: SidebarSide::Right,
                components: Vec::new(),
            },
            theme: Theme::default(),
            theme_base: None,
            images: Vec::new(),
            background: None,
            panel_background: None,
            effects: Effects::default(),
            gestures: GestureTimes::default(),
            swipe_disabled_when_locked: None,
            english_base: false,
            widgets: BTreeMap::new(),
            widget_pictures: BTreeMap::new(),
        }
    }

    pub fn pages(mut self, pages: Vec<Page>) -> Self {
        self.pages = pages;
        self
    }

    /// The folders, in the order they are declared.
    pub fn folders(mut self, folders: Vec<Folder>) -> Self {
        self.folders = folders;
        self
    }

    pub fn sidebar(mut self, sidebar: Sidebar) -> Self {
        self.sidebar = sidebar;
        self
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// The theme of the catalog the template wrote as its base, `None`
    /// when it wrote none.
    pub fn theme_base(mut self, base: Option<ThemeName>) -> Self {
        self.theme_base = base;
        self
    }

    pub fn images(mut self, images: Vec<ImageAsset>) -> Self {
        self.images = images;
        self
    }

    /// What it changes of each widget, by its name.
    pub fn widgets(mut self, widgets: BTreeMap<WidgetName, WidgetLooks>) -> Self {
        self.widgets = widgets;
        self
    }

    /// Which of the images each picture of [`TemplateBuilder::widgets`] is, by its
    /// path from the template's folder ([`ImagePath::in_widget`]).
    pub fn widget_pictures(mut self, pictures: BTreeMap<ImagePath, ImageRef>) -> Self {
        self.widget_pictures = pictures;
        self
    }

    /// The background of every page that has none of its own.
    pub fn background(mut self, background: Option<ImageRef>) -> Self {
        self.background = background;
        self
    }

    /// The one image behind the whole panel, pages and sidebar alike, that
    /// stays still when the page changes.
    pub fn panel_background(mut self, panel_background: Option<ImageRef>) -> Self {
        self.panel_background = panel_background;
        self
    }

    pub fn effects(mut self, effects: Effects) -> Self {
        self.effects = effects;
        self
    }

    /// How long a press is held before it is a long press, and how soon a
    /// second tap makes a double tap.
    pub fn gestures(mut self, gestures: GestureTimes) -> Self {
        self.gestures = gestures;
        self
    }

    /// Whether what the parts say without a language is in English.
    pub fn english_base(mut self, english: bool) -> Self {
        self.english_base = english;
        self
    }

    /// What the template wrote for `swipe_disabled_when_locked`: whether a
    /// swipe stops changing page while the panel is locked. `None` when it
    /// does not say.
    pub fn swipe_disabled_when_locked(mut self, disabled: Option<bool>) -> Self {
        self.swipe_disabled_when_locked = disabled;
        self
    }

    /// Checks, in this order, and stops at the first that fails:
    /// 1. there is at least one page, no two pages of one deck (the root or
    ///    a folder) share an id, and no two folders share an id;
    /// 2. component ids are unique across the root's pages, the folders'
    ///    pages and the sidebar;
    /// 3. no cell of a page, of the root or of a folder, is under two
    ///    buttons;
    /// 4. what each button allows: no
    ///    `disabled_when_locked: true` on the lock toggle, then no gesture
    ///    but the tap on the quit button, the lock toggle or the mouse guard
    ///    toggle and no `app.quit`, `app.toggle_lock` or
    ///    `app.toggle_mouse_guard` as a gesture's action, then
    ///    no `steps` of any gesture or body of a loop longer than
    ///    `limits::MAX_PLAN`, then a `hold` of a single key or chord, a
    ///    `loop` with no panel step and at least `LoopAction::MIN_EVERY`
    ///    between rounds, and at most one action that keeps running on each
    ///    button, counting its tap and its gestures, then
    ///    what the sidebar allows;
    /// 5. every reference an action of any gesture makes
    ///    (`Action::references`) points to a page of the root or a folder
    ///    the template has;
    /// 6. folders: first every folder is reached, then every page of a
    ///    folder has a way back on screen, by the actions of every gesture;
    /// 7. every `ImageRef` (button image and icon, the backgrounds of every
    ///    page, the default one and the panel's) points to one of `images`;
    /// 8. what a button that shows a source or a widget, or has no tap,
    ///    allows, each over every button before the next: no `show`,
    ///    `sublabel` nor `icon` with a `widget`, then no `show` on a tap that is a
    ///    `hold`, a `loop` or a `repeat`, then none on a tap that is a panel
    ///    action, then no button with neither a tap, a `show` nor a `widget`,
    ///    then no `long_press` or `double_tap` without a tap or a `widget`,
    ///    then no `self.toggle`
    ///    without a tap, then no `every_ms` for `self.toggle`, then no
    ///    `states` for the clock, then no face with a condition its source does not
    ///    take, then no face with a tap on a button without one, then no
    ///    face whose tap is a panel action or has a panel step, then no
    ///    language that gives a tap to a button without one;
    /// 9. each face, counting from the first: checks 1 to 8 again, on the
    ///    template with every button that has that face in it
    ///    ([`Component::with_face`]). What fails there is
    ///    `InvalidCode::InState`, in the same place;
    /// 10. each language the template declares, in their order: checks 1
    ///     to 9 again, on the template as it is in that language, each
    ///     button that declares it doing and saying what its entry gives,
    ///     and each face saying the label its own entry gives.
    ///     What fails there is `InvalidCode::InLanguage`, in the same place.
    ///
    /// Every check walks the root's pages, then each folder's pages in the
    /// order they are declared, then the sidebar.
    ///
    /// The declared version needs no check: a `SchemaVersion` is always
    /// one this Plinth reads.
    pub fn build(self) -> Result<Template, TemplateInvalid> {
        self.check_all()?;
        self.check_languages()?;
        Ok(Template {
            schema_version: self.version,
            metadata: self.metadata,
            pages: self.pages,
            folders: self.folders,
            sidebar: self.sidebar,
            theme: self.theme,
            theme_base: self.theme_base,
            images: self.images,
            background: self.background,
            panel_background: self.panel_background,
            effects: self.effects,
            gestures: self.gestures,
            swipe_disabled_when_locked: self.swipe_disabled_when_locked,
            english_base: self.english_base,
            widgets: self.widgets,
            widget_pictures: self.widget_pictures,
            decimal_mark: '.',
        })
    }

    /// Checks 1 to 9 of [`TemplateBuilder::build`], in their order.
    fn check_all(&self) -> Result<(), TemplateInvalid> {
        self.check_up_to_shows()?;
        self.check_faces()
    }

    /// Checks 1 to 8 of [`TemplateBuilder::build`], in their order: what
    /// each face is checked again with.
    fn check_up_to_shows(&self) -> Result<(), TemplateInvalid> {
        self.check_pages()?;
        self.check_ids()?;
        self.check_overlaps()?;
        self.check_what_each_allows()?;
        self.check_references()?;
        self.check_folders()?;
        self.check_images()?;
        self.check_shows()
    }

    /// Checks 1 to 8 on the template with each button in its first face,
    /// then in its second, and so on to the most faces a button has: what
    /// fails is that error in that face, counting from 1. A button without
    /// that face stays as it is written.
    fn check_faces(&self) -> Result<(), TemplateInvalid> {
        let most = containers(&self.pages, &self.folders, &self.sidebar)
            .flat_map(|c| c.components().iter())
            .filter_map(|component| component.show.as_ref())
            .map(|show| show.faces.len())
            .max()
            .unwrap_or(0);
        for index in 0..most {
            let (pages, folders, sidebar) =
                each_button(&self.pages, &self.folders, &self.sidebar, |component| {
                    component.with_face(index)
                });
            let faced = TemplateBuilder {
                pages,
                folders,
                sidebar,
                ..self.clone()
            };
            faced.check_up_to_shows().map_err(|error| TemplateInvalid {
                at: error.at,
                code: InvalidCode::InState {
                    state: index + 1,
                    code: Box::new(error.code),
                },
            })?;
        }
        Ok(())
    }

    /// Checks 1 to 9 on the template in each language it declares, in
    /// their order: what fails is that error in that language.
    fn check_languages(&self) -> Result<(), TemplateInvalid> {
        let mut declared = text_languages(&self.pages, &self.folders, &self.sidebar);
        declared.extend(key_languages(&self.pages, &self.folders, &self.sidebar));
        for language in declared {
            let (pages, folders, sidebar) = localize(
                &self.pages,
                &self.folders,
                &self.sidebar,
                Some(&language),
                Some(&language),
            );
            let localized = TemplateBuilder {
                pages,
                folders,
                sidebar,
                ..self.clone()
            };
            localized.check_all().map_err(|error| TemplateInvalid {
                at: error.at,
                code: InvalidCode::InLanguage {
                    language: language.as_str().to_string(),
                    code: Box::new(error.code),
                },
            })?;
        }
        Ok(())
    }

    /// At least one page, page ids unique within each deck, and folder ids
    /// unique.
    fn check_pages(&self) -> Result<(), TemplateInvalid> {
        if self.pages.is_empty() {
            return Err(InvalidCode::EmptyTemplate.into());
        }
        let decks = std::iter::once(&self.pages).chain(self.folders.iter().map(|f| &f.pages));
        for pages in decks {
            let mut seen = std::collections::HashSet::new();
            for page in pages {
                if !seen.insert(page.id()) {
                    return Err(InvalidCode::DuplicatePageId(page.id().clone()).into());
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        for folder in &self.folders {
            if !seen.insert(folder.id()) {
                return Err(InvalidCode::DuplicateFolderId(folder.id().clone()).into());
            }
        }
        Ok(())
    }

    /// Component IDs unique across the whole template (the root's and the
    /// folders' pages, and the sidebar).
    fn check_ids(&self) -> Result<(), TemplateInvalid> {
        let mut seen = std::collections::BTreeSet::new();
        for component in containers(&self.pages, &self.folders, &self.sidebar)
            .flat_map(|c| c.components().iter())
        {
            if !seen.insert(component.id.clone()) {
                return Err(
                    InvalidCode::DuplicateComponentId(component.id.as_str().to_string()).into(),
                );
            }
        }
        Ok(())
    }

    /// No cell of a page under two buttons.
    fn check_overlaps(&self) -> Result<(), TemplateInvalid> {
        for container in containers(&self.pages, &self.folders, &self.sidebar) {
            match container {
                Container::Page { key, page } => {
                    let components = page.components();
                    for (later, b) in components.iter().enumerate() {
                        if let Some(a) = components[..later]
                            .iter()
                            .find(|a| overlap(&a.position, &b.position))
                        {
                            return Err(TemplateInvalid {
                                at: Location::View(key),
                                code: InvalidCode::CellsOverlap {
                                    a: a.id.as_str().to_string(),
                                    b: b.id.as_str().to_string(),
                                },
                            });
                        }
                    }
                }
                // The sidebar is a column ordered by `row`, so it is not
                // checked.
                Container::Sidebar(_) => {}
            }
        }
        Ok(())
    }

    /// What each button allows: the lock toggle is never disabled
    /// when locked, so the panel can always be unlocked; quitting and the
    /// lock are only ever a tap; a button's steps, of any gesture, take no
    /// more than a press may; and a sidebar button has neither a
    /// sublabel nor more than one cell.
    fn check_what_each_allows(&self) -> Result<(), TemplateInvalid> {
        let components = || {
            containers(&self.pages, &self.folders, &self.sidebar)
                .flat_map(|c| c.components().iter())
        };
        for component in components() {
            check_lock_toggle(component)?;
        }
        for component in components() {
            check_gestures(component)?;
        }
        for component in components() {
            check_steps_time(component)?;
        }
        for component in components() {
            check_running(component)?;
        }
        for container in containers(&self.pages, &self.folders, &self.sidebar) {
            match container {
                Container::Page { .. } => {}
                Container::Sidebar(bar) => {
                    for component in &bar.components {
                        for (field, used) in [
                            ("widget", component.widget.is_some()),
                            ("sublabel", component.visual.sublabel.is_some()),
                            ("row_span", component.position.row_span != 1),
                            ("col_span", component.position.col_span != 1),
                        ] {
                            if used {
                                return Err(TemplateInvalid {
                                    at: Location::Component(component.id.clone()),
                                    code: InvalidCode::NotAllowedInSidebar { field },
                                });
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Every reference an action of any gesture makes, in any of its steps,
    /// points to something the template has.
    fn check_references(&self) -> Result<(), TemplateInvalid> {
        for (_, action) in containers(&self.pages, &self.folders, &self.sidebar)
            .flat_map(|c| c.components().iter())
            .flat_map(Component::actions)
        {
            for reference in action.references() {
                match reference {
                    Ref::Page(id) => {
                        if !self.pages.iter().any(|p| p.id() == id) {
                            return Err(InvalidCode::InvalidPageReference(id.clone()).into());
                        }
                    }
                    Ref::Folder(id) => {
                        if !self.folders.iter().any(|f| f.id() == id) {
                            return Err(InvalidCode::InvalidFolderReference(id.clone()).into());
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Every folder is reached, then every page of a folder has a way back.
    ///
    /// A folder is reached when an `app.open_folder`, the action of a
    /// button's gesture or one of its steps, opens it from a page of the root, from the sidebar,
    /// or from a page of a folder that is reached. The walk goes breadth first and names the first folder it
    /// does not reach, in the order the folders are declared.
    ///
    /// A way back is a button that leaves the folder (`app.back`,
    /// `app.home` or `app.go_to_page`, as the action of one of its gestures
    /// or as one of its steps)
    /// on the page itself or in the sidebar.
    /// Swiping does not count.
    fn check_folders(&self) -> Result<(), TemplateInvalid> {
        let mut reached = std::collections::HashSet::new();
        let mut queue: std::collections::VecDeque<&FolderId> = self
            .pages
            .iter()
            .flat_map(|p| opened(p.components()))
            .chain(opened(&self.sidebar.components))
            .collect();
        while let Some(id) = queue.pop_front() {
            if !reached.insert(id) {
                continue;
            }
            if let Some(folder) = self.folders.iter().find(|f| f.id() == id) {
                queue.extend(folder.pages.iter().flat_map(|p| opened(p.components())));
            }
        }
        if let Some(folder) = self.folders.iter().find(|f| !reached.contains(f.id())) {
            return Err(InvalidCode::FolderUnreachable(folder.id().clone()).into());
        }

        let in_sidebar = self.sidebar.components.iter().any(is_way_back);
        for container in containers(&self.pages, &self.folders, &self.sidebar) {
            if let Container::Page { key, page } = container {
                let in_folder = matches!(key.deck(), DeckId::Folder(_));
                if in_folder && !in_sidebar && !page.components().iter().any(is_way_back) {
                    return Err(InvalidCode::FolderWithoutExit(key).into());
                }
            }
        }
        Ok(())
    }

    /// What a button that shows a source or a widget, or has no tap, allows: each
    /// check of step 8 of [`TemplateBuilder::build`] over every button, in
    /// order, before the next.
    fn check_shows(&self) -> Result<(), TemplateInvalid> {
        let checks: [fn(&Component) -> Option<InvalidCode>; 13] = [
            widget_with_field,
            show_with_running_action,
            show_on_panel_action,
            nothing_to_do_or_show,
            gesture_without_tap,
            toggle_without_tap,
            refresh_not_for_source,
            states_not_for_source,
            condition_not_for_source,
            state_adds_a_tap,
            panel_action_in_state,
            language_adds_a_tap,
            tap_in_panel_toggle,
        ];
        for check in checks {
            for component in containers(&self.pages, &self.folders, &self.sidebar)
                .flat_map(|c| c.components().iter())
            {
                if let Some(code) = check(component) {
                    return Err(TemplateInvalid {
                        at: Location::Component(component.id.clone()),
                        code,
                    });
                }
            }
        }
        Ok(())
    }

    /// Every image a component or a background points to is one of
    /// `images`.
    fn check_images(&self) -> Result<(), TemplateInvalid> {
        let refs = containers(&self.pages, &self.folders, &self.sidebar)
            .flat_map(|c| c.components().iter())
            .flat_map(|c| [c.visual.image, c.visual.icon])
            .chain(deck_pages(&self.pages, &self.folders).map(|(_, p)| p.background))
            .chain([self.background, self.panel_background])
            .flatten();
        for image in refs {
            if image.0 >= self.images.len() {
                return Err(InvalidCode::UnknownImage(image.0).into());
            }
        }
        Ok(())
    }
}

/// The theme of a template that writes no base.
static DEFAULT_THEME: std::sync::LazyLock<ThemeName> =
    std::sync::LazyLock::new(ThemeName::default_name);

/// The full template. Immutable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    schema_version: SchemaVersion,
    metadata: TemplateMetadata,
    pages: Vec<Page>,
    /// The folders, in the order they are declared.
    folders: Vec<Folder>,
    sidebar: Sidebar,
    /// The resolved theme. Empty unless the builder was given one.
    theme: Theme,
    /// The theme of the catalog the template wrote as its base: `None`
    /// when it wrote none, so it keeps what the author wrote.
    theme_base: Option<ThemeName>,
    /// The images the components point to, by `ImageRef`. None unless the
    /// builder was given them.
    images: Vec<ImageAsset>,
    /// The background of every page that has none of its own.
    background: Option<ImageRef>,
    /// The one image behind the whole panel, pages and sidebar alike.
    panel_background: Option<ImageRef>,
    /// The change of page and the press feedback of the whole panel.
    effects: Effects,
    /// The long press and double tap times. `GestureTimes::default()`
    /// unless the builder was given others.
    gestures: GestureTimes,
    /// What the template wrote for `swipe_disabled_when_locked`. `None` when
    /// it does not say, so the lock stops the swipe.
    swipe_disabled_when_locked: Option<bool>,
    /// Whether what it says without a language is in English: it is when one
    /// of its texts, or the keys of a gesture, has its languages beside it. Else nobody says which
    /// language it is in, as in the templates written before that.
    english_base: bool,
    /// What it changes of each widget its buttons have, by its name.
    widgets: BTreeMap<WidgetName, WidgetLooks>,
    widget_pictures: BTreeMap<ImagePath, ImageRef>,
    /// What goes before the decimals of the number of a widget.
    decimal_mark: char,
}

impl Template {
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The base the template wrote, `None` when it wrote none.
    pub fn theme_base(&self) -> Option<&ThemeName> {
        self.theme_base.as_ref()
    }

    /// The theme the template is drawn with: its base, or `default`.
    pub fn theme_name(&self) -> &ThemeName {
        self.theme_base.as_ref().unwrap_or(&DEFAULT_THEME)
    }

    pub fn effects(&self) -> Effects {
        self.effects
    }

    /// How long a press is held before it is a long press, and how soon a
    /// second tap makes a double tap: the template's `gestures`, or
    /// `GestureTimes::default()` when it writes none.
    pub fn gestures(&self) -> GestureTimes {
        self.gestures
    }

    /// What the lock does to a swipe: it `Allows` it only when the template
    /// wrote `swipe_disabled_when_locked: false`, and `Blocks` it otherwise,
    /// as it did before templates could choose.
    pub fn swipe_lock_rule(&self) -> LockRule {
        match self.swipe_disabled_when_locked {
            Some(false) => LockRule::Allows,
            Some(true) | None => LockRule::Blocks,
        }
    }

    /// The background the view `key` shows: its page's own, or else the
    /// template's default. `None` for a page with neither, or for a view
    /// the template does not have.
    pub fn page_background(&self, key: &ViewKey) -> Option<ImageRef> {
        let page = self.visible(key)?.page();
        page.background.or(self.background)
    }

    /// The background of the pages that have none of their own, even if all of
    /// them have one.
    pub fn every_page_background(&self) -> Option<ImageRef> {
        self.background
    }

    /// The one image behind the whole panel, pages and sidebar alike, that
    /// stays still when the page changes. `None` when the template has none.
    pub fn panel_background(&self) -> Option<ImageRef> {
        self.panel_background
    }

    /// What it changes of each widget, by its name.
    pub fn widgets(&self) -> &BTreeMap<WidgetName, WidgetLooks> {
        &self.widgets
    }

    /// The image at `path` in the folder of the widget `name`, if the template has
    /// it.
    pub fn widget_picture(&self, name: &WidgetName, path: &ImagePath) -> Option<ImageRef> {
        self.widget_pictures.get(&path.in_widget(name)).copied()
    }

    /// The template's images, in the order `ImageRef` counts them.
    pub fn images(&self) -> &[ImageAsset] {
        &self.images
    }

    /// The side of a page key, in pixels: `key` or the theme's
    /// `size.button.min`, whichever is larger.
    pub fn key_px(&self, key: u16) -> u32 {
        let min = self.theme.px("size.button.min").unwrap_or(0);
        u32::from(key.max(min))
    }

    /// How many keys of side [`Template::key_px`] fit the page area of
    /// `panel`, in rows and columns: the same sums as
    /// [`Template::check_fit_keys`], solved for the count. A layout token the
    /// theme lacks counts as 0.
    pub fn key_capacity(&self, panel: PanelSize, key: u16) -> GridSize {
        self.key_capacity_in(Room::beside(panel), key)
    }

    /// How many buttons the sidebar can have on `panel`: the same sums as
    /// [`Template::check_fit_keys`], solved for the count.
    pub fn sidebar_capacity(&self, panel: PanelSize) -> u32 {
        self.sidebar_capacity_in(Room::beside(panel))
    }

    /// Whether every page's grid and the sidebar fit `panel` with the theme's
    /// layout tokens. A template that does not fit is rejected, never cropped.
    pub fn check_fit(&self, panel: PanelSize) -> Result<(), TemplateInvalid> {
        self.check_fit_keys(panel, 0)
    }

    /// Like [`Template::check_fit`], with every page key of side
    /// [`Template::key_px`]: `key` or `size.button.min`, whichever is larger.
    pub fn check_fit_keys(&self, panel: PanelSize, key: u16) -> Result<(), TemplateInvalid> {
        self.check_fit_in(Room::beside(panel), key)
    }

    /// The format version the template declares.
    pub fn schema_version(&self) -> SchemaVersion {
        self.schema_version
    }

    pub fn metadata(&self) -> &TemplateMetadata {
        &self.metadata
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The folders, in the order they are declared.
    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    /// Whether the sidebar has its indicator strip: only when the template
    /// can show something in it, page dots with more than one page at the
    /// root, or a folder's trail. Decided on the template as it was loaded,
    /// so it does not change with the launchers a machine shows.
    pub fn has_indicator(&self) -> bool {
        self.pages().len() > 1 || !self.folders().is_empty()
    }

    /// The folder `id`, or `None` if the template has none by that id.
    pub fn folder(&self, id: &FolderId) -> Option<&Folder> {
        self.folders.iter().find(|folder| folder.id() == id)
    }

    pub fn sidebar(&self) -> &Sidebar {
        &self.sidebar
    }

    /// Every container of the template: the root's pages in order, then
    /// each folder's pages, then the sidebar.
    pub fn containers(&self) -> impl Iterator<Item = Container<'_>> + '_ {
        containers(&self.pages, &self.folders, &self.sidebar)
    }

    /// Every component of every container, in the order of `containers`.
    pub fn components(&self) -> impl Iterator<Item = &Component> + '_ {
        self.containers().flat_map(|c| c.components().iter())
    }

    /// Finds a component by id on any page, of the root or of a folder, or
    /// in the sidebar.
    pub fn find_component(&self, id: &ComponentId) -> Option<&Component> {
        self.components().find(|c| &c.id == id)
    }

    /// The first page of the root deck, where the panel opens.
    pub fn home(&self) -> &PageId {
        // `build` refuses a template with no pages.
        self.pages[0].id()
    }

    /// The pages of `deck`: the root's, or those of the folder it names.
    /// `None` for a folder the template does not have.
    fn deck(&self, deck: &DeckId) -> Option<&[Page]> {
        match deck {
            DeckId::Root => Some(&self.pages),
            DeckId::Folder(id) => self.folder(id).map(Folder::pages),
        }
    }

    /// What `key` shows, or `None` if the template has no such view.
    pub fn visible(&self, key: &ViewKey) -> Option<Visible<'_>> {
        self.deck(key.deck())?
            .iter()
            .find(|page| page.id() == key.page())
            .map(|page| Visible {
                key: key.clone(),
                page,
                sidebar: &self.sidebar,
            })
    }

    /// Every view the template can show, in order: the root's pages, then
    /// each folder's pages.
    pub fn views(&self) -> impl Iterator<Item = Visible<'_>> + '_ {
        deck_pages(&self.pages, &self.folders).map(|(key, page)| Visible {
            key,
            page,
            sidebar: &self.sidebar,
        })
    }
}

impl Template {
    /// The template as the panel shows it, with only the launchers `shows`
    /// lets through, and without what is left with nothing to show.
    ///
    /// An action goes when it opens a launcher `shows` hides, or when it, or
    /// one of its steps, points to a page or a folder that went. A button
    /// whose tap goes is not there, and its cells stay empty, as every page
    /// keeps its grid; a long press or a double tap that goes is not there,
    /// and its button stays with its other gestures. A page left with no
    /// button goes (a navigation button counts); a folder left with no page,
    /// or with a page that has no way back (on the page or in the sidebar),
    /// goes. That repeats until nothing changes. If no page of the root is
    /// left, the template's first stays, empty, with its grid; `home` is
    /// always the first page left. The rest is the template's.
    ///
    /// Fit checks go on the template itself, so a template that fits keeps
    /// fitting whatever is shown.
    pub fn shown(&self, shows: impl Fn(&LauncherName) -> bool) -> Template {
        let mut parts = Shown {
            pages: self.pages.clone(),
            folders: self.folders.clone(),
            sidebar: self.sidebar.clone(),
        };
        while let Some(next) = parts.pruned(&shows) {
            parts = next;
        }
        if parts.pages.is_empty() {
            // `build` refuses a template with no pages.
            parts.pages.push(self.pages[0].keeping(Vec::new()));
        }
        Template {
            pages: parts.pages,
            folders: parts.folders,
            sidebar: parts.sidebar,
            ..self.clone()
        }
    }
}

impl Template {
    /// Every language a text of the template is written in besides its own:
    /// a language that only changes keys is not one.
    pub fn text_languages(&self) -> BTreeSet<LanguageTag> {
        text_languages(&self.pages, &self.folders, &self.sidebar)
    }

    /// Every language that changes what a gesture fires.
    pub fn key_languages(&self) -> BTreeSet<LanguageTag> {
        key_languages(&self.pages, &self.folders, &self.sidebar)
    }

    /// Whether what the template says without a language is in English.
    pub fn english_base(&self) -> bool {
        self.english_base
    }

    /// The one language the texts of the whole template are shown in, for who
    /// prefers `preferred`, in that order; `None` for its own texts.
    ///
    /// With its own texts in English, it is the first of `preferred` it has
    /// ([`choose`]), and English counts as one it has. Else nobody says which
    /// language its own are in, so only the first of `preferred` counts, as
    /// before a template could say it: its exact form (`es-ES`), or its base
    /// (`es`).
    pub fn language_for(&self, preferred: &[LanguageTag]) -> Option<LanguageTag> {
        let mut declared = self.text_languages();
        if self.english_base {
            declared.insert(LanguageTag::english());
            choose(preferred, &declared)
        } else {
            self.only_language_for(preferred.first()?)
                .filter(|language| declared.contains(language))
        }
    }

    /// The one language a template that does not say which its own is takes for
    /// who has `first`, for its texts and its keys alike: the exact form or
    /// the base of `first`, of every language it declares for anything.
    fn only_language_for(&self, first: &LanguageTag) -> Option<LanguageTag> {
        let declared = declared_languages(&self.pages, &self.folders, &self.sidebar);
        exact_or_base(first, &declared)
    }

    /// The language of the keys of the template, for who has `first` as the
    /// first language of the system: one of those that change a key, or none
    /// for the button's own. Only the first counts, since the keys depend on
    /// the application that gets them, which speaks that one. It is chosen as
    /// [`Template::language_for`] chooses the one of the texts.
    pub fn keys_language_for(&self, first: Option<&LanguageTag>) -> Option<LanguageTag> {
        let first = first?;
        let mut declared = self.key_languages();
        if self.english_base {
            declared.insert(LanguageTag::english());
            choose(std::slice::from_ref(first), &declared)
        } else {
            self.only_language_for(first)
                .filter(|language| declared.contains(language))
        }
    }

    /// The language the template is read in by who prefers `preferred`:
    /// English when it has none of them and its own texts are in English, and
    /// `None` when nothing says which it is.
    pub fn spoken_language(&self, preferred: &[LanguageTag]) -> Option<LanguageTag> {
        self.language_for(preferred)
            .or_else(|| self.english_base.then(LanguageTag::english))
    }

    /// For each language the template has, English too when its own texts are
    /// in it, how many of its translated texts do not have it. A text no
    /// language changes counts for none: it is the same in all of them. No
    /// English is missing from texts that are in English: each has its own.
    pub fn missing_texts(&self) -> BTreeMap<LanguageTag, usize> {
        let texts: Vec<BTreeSet<&LanguageTag>> =
            texts_by_language(&self.pages, &self.folders, &self.sidebar)
                .into_iter()
                .filter(|languages| !languages.is_empty())
                .collect();
        let mut missing: BTreeMap<LanguageTag, usize> = self
            .text_languages()
            .into_iter()
            .map(|language| {
                let lacks = |has: &&BTreeSet<&LanguageTag>| !has.contains(&language);
                let without = match self.english_base && language.is_english() {
                    true => 0,
                    false => texts.iter().filter(lacks).count(),
                };
                (language, without)
            })
            .collect();
        if self.english_base {
            missing.insert(LanguageTag::english(), 0);
        }
        missing
    }

    /// The template with its texts in `texts` and its keys in `keys`: each
    /// button that declares them takes from them its label and its sublabel,
    /// and the actions of its gestures, where they say them, and keeps its
    /// `languages`; each face, page and folder takes its texts too, and keeps
    /// the others. Its numbers are written as `texts` writes them. `None`, or
    /// a language a button, page or folder does not declare, leaves it as it
    /// is.
    pub fn in_language(&self, texts: Option<&LanguageTag>, keys: Option<&LanguageTag>) -> Template {
        let (pages, folders, sidebar) =
            localize(&self.pages, &self.folders, &self.sidebar, texts, keys);
        let template = Template {
            pages,
            folders,
            sidebar,
            ..self.clone()
        };
        match texts {
            Some(language) => template.writing_numbers_in(language),
            None => template,
        }
    }

    /// The template with every number its buttons read written as `language`
    /// writes it.
    pub fn writing_numbers_in(&self, language: &LanguageTag) -> Template {
        let mark = decimal_mark(language);
        let has_widgets = containers(&self.pages, &self.folders, &self.sidebar)
            .any(|c| c.components().iter().any(|one| one.widget.is_some()));
        let (pages, folders, sidebar) =
            each_button(&self.pages, &self.folders, &self.sidebar, |component| {
                let mut component = component.clone();
                if let Some(show) = &mut component.show {
                    show.decimal_mark = mark;
                }
                component
            });
        Template {
            pages,
            folders,
            sidebar,
            // Without a widget nobody writes with it: the template is the same.
            decimal_mark: if has_widgets { mark } else { self.decimal_mark },
            ..self.clone()
        }
    }

    /// What goes before the decimals of the number of a widget: `.` until
    /// [`Template::writing_numbers_in`] says another.
    pub fn decimal_mark(&self) -> char {
        self.decimal_mark
    }
}

/// Which way the sidebar goes: down one side of the page, or in a row over or
/// under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarShape {
    Column,
    Row,
}

/// What a template has to fit: the size of the panel, which way its sidebar
/// goes, and the least a button of it may measure where the theme asks for less.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub panel: PanelSize,
    pub bar: BarShape,
    pub bar_button: u16,
}

impl Room {
    /// The one of the panel of this computer: the sidebar beside the page, with
    /// the buttons the theme asks for.
    pub fn beside(panel: PanelSize) -> Self {
        Self {
            panel,
            bar: BarShape::Column,
            bar_button: 0,
        }
    }
}

impl From<PanelSize> for Room {
    fn from(panel: PanelSize) -> Self {
        Self::beside(panel)
    }
}

/// The layout tokens of a theme, in pixels, with the buttons of the sidebar and
/// the keys of the page as large as they are asked for.
struct Lengths {
    touch: u32,
    button: u32,
    sidebar_width: u32,
    gap: u32,
    pad: u32,
    sidebar_gap: u32,
    sidebar_pad: u32,
    indicator: u32,
}

impl Lengths {
    /// `px` gives each token, or why it cannot.
    fn read<E>(room: Room, key: u16, px: impl Fn(&str) -> Result<u16, E>) -> Result<Self, E> {
        let mut read = [0u32; LAYOUT_TOKENS.len()];
        for (value, path) in read.iter_mut().zip(LAYOUT_TOKENS) {
            *value = u32::from(px(path)?);
        }
        let [touch, button, sidebar_width, gap, pad, sidebar_gap, sidebar_pad, indicator] = read;
        Ok(Self {
            touch: touch.max(u32::from(room.bar_button)),
            button: button.max(u32::from(key)),
            sidebar_width,
            gap,
            pad,
            sidebar_gap,
            sidebar_pad,
            indicator,
        })
    }

    /// The same, where a token the theme lacks counts as 0.
    fn of(theme: &Theme, room: Room, key: u16) -> Self {
        let px = |path: &str| Ok::<_, Infallible>(theme.px(path).unwrap_or(0));
        match Self::read(room, key, px) {
            Ok(lengths) => lengths,
            Err(never) => match never {},
        }
    }

    /// What the strip takes, with the gap that separates it from the buttons.
    fn strip(&self, has_strip: bool) -> u32 {
        match has_strip {
            true => self.indicator.saturating_add(self.sidebar_gap),
            false => 0,
        }
    }

    /// The width and the height the sidebar leaves to the page.
    fn page(&self, room: Room, has_strip: bool) -> (u32, u32) {
        let (width, height) = (u32::from(room.panel.width), u32::from(room.panel.height));
        match room.bar {
            BarShape::Column => (width.saturating_sub(self.sidebar_width), height),
            BarShape::Row => {
                let row = span(1, self.touch, 0, self.sidebar_pad);
                let row = row.saturating_add(self.strip(has_strip));
                (width, height.saturating_sub(row))
            }
        }
    }

    /// How many keys fit the page, in rows and columns.
    fn keys(&self, room: Room, has_strip: bool) -> GridSize {
        let (width, height) = self.page(room, has_strip);
        let count = |length| capacity(length, self.button, self.gap, self.pad);
        GridSize {
            rows: count(height),
            cols: count(width),
        }
    }
}

impl Template {
    /// [`Template::check_fit_keys`] in `room`. In a row, the sidebar takes its
    /// height from the page and none of the width, and its buttons have the
    /// whole width.
    pub fn check_fit_in(&self, room: Room, key: u16) -> Result<(), TemplateInvalid> {
        let px = Lengths::read(room, key, |path| {
            self.theme
                .px(path)
                .ok_or_else(|| TemplateInvalid::from(InvalidCode::UnknownToken(path.to_string())))
        })?;
        let has_strip = self.has_indicator();
        let (width, height) = px.page(room, has_strip);
        // Every page first, then the sidebar: the 1.0 order, which decides
        // the error of a template with several.
        for view in self.views() {
            let grid = view.page().grid_size();
            let needed = |count| span(count, px.button, px.gap, px.pad);
            fits(FitArea::PageHeight, needed(grid.rows), height)?;
            fits(FitArea::PageWidth, needed(grid.cols), width)?;
        }
        let buttons = u32::try_from(self.sidebar.components.len()).unwrap_or(u32::MAX);
        let along = |count| span(count, px.touch, px.sidebar_gap, px.sidebar_pad);
        match room.bar {
            BarShape::Row => fits(
                FitArea::SidebarWidth,
                along(buttons),
                u32::from(room.panel.width),
            ),
            BarShape::Column => {
                // Over no buttons, the strip has no gap after it.
                let strip = match buttons {
                    0 if has_strip => px.indicator,
                    _ => px.strip(has_strip),
                };
                let needed = along(buttons).saturating_add(strip);
                fits(FitArea::SidebarHeight, needed, u32::from(room.panel.height))?;
                fits(
                    FitArea::SidebarWidth,
                    px.touch,
                    px.sidebar_width
                        .saturating_sub(px.sidebar_pad.saturating_mul(2)),
                )
            }
        }
    }

    /// [`Template::key_capacity`] in `room`.
    pub fn key_capacity_in(&self, room: Room, key: u16) -> GridSize {
        Lengths::of(&self.theme, room, key).keys(room, self.has_indicator())
    }

    /// [`Template::sidebar_capacity`] in `room`.
    pub fn sidebar_capacity_in(&self, room: Room) -> u32 {
        sidebar_capacity_of(&self.theme, room, self.has_indicator())
    }
}

/// Every language that `pages`, `folders` or `sidebar` declare for anything,
/// even for nothing.
fn declared_languages(
    pages: &[Page],
    folders: &[Folder],
    sidebar: &Sidebar,
) -> BTreeSet<LanguageTag> {
    let buttons = containers(pages, folders, sidebar)
        .flat_map(|container| container.components().iter())
        .flat_map(|component| {
            let faces = faces(component).iter();
            let of_faces = faces.flat_map(|face| face.languages.keys());
            component.languages.keys().chain(of_faces)
        });
    let page_names = pages
        .iter()
        .chain(folders.iter().flat_map(|folder| folder.pages.iter()))
        .flat_map(|page| page.names.keys());
    let folder_names = folders.iter().flat_map(|folder| folder.names.keys());
    buttons
        .chain(page_names)
        .chain(folder_names)
        .cloned()
        .collect()
}

/// `wanted` as it is, or without what follows its language, if `declared` has
/// it.
fn exact_or_base(wanted: &LanguageTag, declared: &BTreeSet<LanguageTag>) -> Option<LanguageTag> {
    [wanted.clone(), wanted.base()]
        .into_iter()
        .find(|candidate| declared.contains(candidate))
}

/// Every text of `pages`, `folders` and `sidebar` that may have other
/// languages, as the languages it has: the label and the sublabel of each
/// button and of each of its faces, and the name of each page and folder.
fn texts_by_language<'a>(
    pages: &'a [Page],
    folders: &'a [Folder],
    sidebar: &'a Sidebar,
) -> Vec<BTreeSet<&'a LanguageTag>> {
    /// The languages of `entries` that say what `text` picks.
    fn with<E>(
        entries: &BTreeMap<LanguageTag, E>,
        text: fn(&E) -> &Option<String>,
    ) -> BTreeSet<&LanguageTag> {
        entries
            .iter()
            .filter(|(_, entry)| text(entry).is_some())
            .map(|(language, _)| language)
            .collect()
    }
    let mut texts = Vec::new();
    for component in
        containers(pages, folders, sidebar).flat_map(|container| container.components().iter())
    {
        texts.push(with(&component.languages, |entry| &entry.label));
        texts.push(with(&component.languages, |entry| &entry.sublabel));
        for face in faces(component) {
            texts.push(with(&face.languages, |entry| &entry.label));
            texts.push(with(&face.languages, |entry| &entry.sublabel));
        }
    }
    let of_folders = folders.iter().flat_map(|folder| folder.pages.iter());
    texts.extend(
        pages
            .iter()
            .chain(of_folders)
            .map(|page| page.names.keys().collect()),
    );
    texts.extend(folders.iter().map(|folder| folder.names.keys().collect()));
    texts
}

/// Every language a text of `pages`, `folders` or `sidebar` has.
fn text_languages(pages: &[Page], folders: &[Folder], sidebar: &Sidebar) -> BTreeSet<LanguageTag> {
    texts_by_language(pages, folders, sidebar)
        .into_iter()
        .flatten()
        .cloned()
        .collect()
}

/// Every language that changes what a gesture of `pages`, `folders` or
/// `sidebar` fires.
fn key_languages(pages: &[Page], folders: &[Folder], sidebar: &Sidebar) -> BTreeSet<LanguageTag> {
    containers(pages, folders, sidebar)
        .flat_map(|container| container.components().iter())
        .flat_map(|component| component.languages.iter())
        .filter(|(_, entry)| {
            [&entry.action, &entry.long_press, &entry.double_tap]
                .iter()
                .any(|action| action.is_some())
        })
        .map(|(language, _)| language.clone())
        .collect()
}

/// `pages`, `folders` and `sidebar` with each button as `button` makes it,
/// and the rest as it is.
fn each_button(
    pages: &[Page],
    folders: &[Folder],
    sidebar: &Sidebar,
    button: impl Fn(&Component) -> Component,
) -> (Vec<Page>, Vec<Folder>, Sidebar) {
    let page = |page: &Page| Page {
        components: page.components.iter().map(&button).collect(),
        ..page.clone()
    };
    let pages = pages.iter().map(page).collect();
    let folders = folders
        .iter()
        .map(|folder| Folder {
            pages: folder.pages.iter().map(page).collect(),
            ..folder.clone()
        })
        .collect();
    let sidebar = Sidebar {
        default_side: sidebar.default_side,
        components: sidebar.components.iter().map(&button).collect(),
    };
    (pages, folders, sidebar)
}

/// `pages`, `folders` and `sidebar` with their texts in `texts` and their
/// keys in `keys`: each button with the label and the sublabel of its entry
/// in the first and the actions of its gestures of its entry in the second,
/// where they say them; each face with the label and the sublabel of its own entry,
/// which go over the button's; and each page and folder with its name. `None`
/// changes nothing.
fn localize(
    pages: &[Page],
    folders: &[Folder],
    sidebar: &Sidebar,
    texts: Option<&LanguageTag>,
    keys: Option<&LanguageTag>,
) -> (Vec<Page>, Vec<Folder>, Sidebar) {
    /// Puts `other` in the place of `text`, if there is one.
    fn take<T: Clone>(text: &mut Option<T>, other: Option<&T>) {
        if let Some(other) = other {
            *text = Some(other.clone());
        }
    }
    let component = |original: &Component| -> Component {
        let mut component = original.clone();
        if let Some(entry) = keys.and_then(|language| original.languages.get(language)) {
            take(&mut component.action, entry.action.as_ref());
            take(&mut component.long_press, entry.long_press.as_ref());
            take(&mut component.double_tap, entry.double_tap.as_ref());
        }
        if let Some(entry) = texts.and_then(|language| original.languages.get(language)) {
            take(&mut component.visual.label, entry.label.as_ref());
            take(&mut component.visual.sublabel, entry.sublabel.as_ref());
        }
        for face in component.show.iter_mut().flat_map(|show| &mut show.faces) {
            if let Some(entry) = texts.and_then(|language| face.languages.get(language)) {
                take(&mut face.label, entry.label.as_ref());
                take(&mut face.sublabel, entry.sublabel.as_ref());
            }
        }
        component
    };
    let named = |name: &Option<DisplayName>, names: &BTreeMap<LanguageTag, DisplayName>| {
        texts
            .and_then(|language| names.get(language).cloned())
            .or_else(|| name.clone())
    };
    let page = |page: &Page| Page {
        components: page.components.iter().map(component).collect(),
        name: named(&page.name, &page.names),
        ..page.clone()
    };
    let pages = pages.iter().map(page).collect();
    let folders = folders
        .iter()
        .map(|folder| Folder {
            pages: folder.pages.iter().map(page).collect(),
            name: named(&folder.name, &folder.names),
            ..folder.clone()
        })
        .collect();
    let sidebar = Sidebar {
        default_side: sidebar.default_side,
        components: sidebar.components.iter().map(component).collect(),
    };
    (pages, folders, sidebar)
}

/// What [`Template::shown`] prunes: the root's pages, the folders and the
/// sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    pages: Vec<Page>,
    folders: Vec<Folder>,
    sidebar: Sidebar,
}

impl Shown {
    /// One pass of [`Template::shown`] over these parts: the actions that
    /// open a hidden launcher or point to what is not here go, then the
    /// pages with no button and the folders with no page or with a page
    /// without a way back. `None` when it changes nothing.
    fn pruned(&self, shows: &impl Fn(&LauncherName) -> bool) -> Option<Shown> {
        let gone = |action: &Action| {
            matches!(action, Action::App(AppAction::Launch(name)) if !shows(name))
                || action.references().any(|reference| match reference {
                    Ref::Page(id) => !self.pages.iter().any(|page| page.id() == id),
                    Ref::Folder(id) => !self.folders.iter().any(|folder| folder.id() == id),
                })
        };
        let keep = |components: &[Component]| -> Vec<Component> {
            components
                .iter()
                // A button with no tap only shows: nothing of it can go.
                .filter(|component| !component.action.as_ref().is_some_and(gone))
                .map(|component| {
                    let mut component = component.clone();
                    if component.long_press.as_ref().is_some_and(gone) {
                        component.long_press = None;
                    }
                    if component.double_tap.as_ref().is_some_and(gone) {
                        component.double_tap = None;
                    }
                    component
                })
                .collect()
        };
        let pages = |pages: &[Page]| -> Vec<Page> {
            pages
                .iter()
                .map(|page| page.keeping(keep(&page.components)))
                .filter(|page| !page.components.is_empty())
                .collect()
        };
        let sidebar = Sidebar {
            default_side: self.sidebar.default_side,
            components: keep(&self.sidebar.components),
        };
        let in_sidebar = sidebar.components.iter().any(is_way_back);
        let folders = self
            .folders
            .iter()
            .filter_map(|folder| {
                let pages = pages(&folder.pages);
                let exits = in_sidebar
                    || pages
                        .iter()
                        .all(|page| page.components.iter().any(is_way_back));
                (!pages.is_empty() && exits).then(|| Folder {
                    pages,
                    ..folder.clone()
                })
            })
            .collect();
        let next = Shown {
            pages: pages(&self.pages),
            folders,
            sidebar,
        };
        (&next != self).then_some(next)
    }
}

/// The root deck is the template's pages; a folder's deck, its pages. A
/// folder the template does not have has none.
impl DeckIndex for Template {
    fn page_count(&self, deck: &DeckId) -> usize {
        self.deck(deck).map_or(0, <[Page]>::len)
    }

    fn page_at(&self, deck: &DeckId, position: usize) -> Option<&PageId> {
        self.deck(deck)?.get(position).map(Page::id)
    }
}

/// Page constructor with validation (non-empty).
impl Page {
    pub fn new(id: PageId, components: Vec<Component>) -> Result<Self, TemplateInvalid> {
        if components.is_empty() {
            // An empty page makes no sense; we reuse EmptyTemplate at the
            // template level, but a standalone empty page is rejected by its
            // own constructor.
            return Err(InvalidCode::EmptyTemplate.into());
        }
        Ok(Self {
            id,
            components,
            min_grid: GridSize { rows: 0, cols: 0 },
            background: None,
            name: None,
            names: BTreeMap::new(),
        })
    }
}

/// The lock toggle cannot be disabled when locked: that would leave the
/// panel locked for good.
fn check_lock_toggle(component: &Component) -> Result<(), TemplateInvalid> {
    if matches!(component.action, Some(Action::App(AppAction::ToggleLock)))
        && component.disabled_when_locked == Some(true)
    {
        return Err(TemplateInvalid {
            at: Location::Component(component.id.clone()),
            code: InvalidCode::LockCannotBeDisabled,
        });
    }
    Ok(())
}

/// Quitting, the lock and the mouse guard are only ever a tap: their
/// buttons have no other gesture, so a long press on Quit cannot ask to close
/// Plinth, and no other gesture fires `app.quit`, `app.toggle_lock` or
/// `app.toggle_mouse_guard`.
fn check_gestures(component: &Component) -> Result<(), TemplateInvalid> {
    let only_tap = matches!(
        component.action,
        Some(Action::App(
            AppAction::Quit | AppAction::ToggleLock | AppAction::ToggleMouseGuard
        ))
    );
    let at = || Location::Component(component.id.clone());
    for (gesture, action) in component
        .actions()
        .filter(|(gesture, _)| *gesture != Gesture::Tap)
    {
        if only_tap {
            return Err(TemplateInvalid {
                at: at(),
                code: InvalidCode::OnlyTap { gesture },
            });
        }
        if let Action::App(
            app @ (AppAction::Quit | AppAction::ToggleLock | AppAction::ToggleMouseGuard),
        ) = action
        {
            return Err(TemplateInvalid {
                at: at(),
                code: InvalidCode::NotAllowedInGesture {
                    gesture,
                    action: app.clone(),
                },
            });
        }
    }
    Ok(())
}

/// The steps of each of a button's gestures, and the body of a loop, take
/// no more than `limits::MAX_PLAN`, counted with `Sequence::min_duration`;
/// the message says how long they take.
fn check_steps_time(component: &Component) -> Result<(), TemplateInvalid> {
    for (_, action) in component.actions() {
        let sequence = match action {
            Action::Sequence(sequence) => sequence,
            Action::Loop(looped) => &looped.body,
            Action::App(_)
            | Action::Game(_)
            | Action::Keys(_)
            | Action::Hold(_)
            | Action::Repeat(_) => continue,
        };
        let took = sequence.min_duration();
        if took > limits::MAX_PLAN {
            return Err(TemplateInvalid {
                at: Location::Component(component.id.clone()),
                code: InvalidCode::SequenceTooSlow {
                    ms: u64::try_from(took.as_millis()).unwrap_or(u64::MAX),
                    max: u64::try_from(limits::MAX_PLAN.as_millis()).unwrap_or(u64::MAX),
                },
            });
        }
    }
    Ok(())
}

/// A button's `hold`, of any gesture, holds a single key or chord; its
/// `loop` starts a round every `LoopAction::MIN_EVERY` at the most often and
/// has no panel step, as it only sends keys; its `repeat` sends no more
/// often than that either, and a button with one has no `long_press` or
/// `double_tap`, as the repeat starts as soon as the pointer goes down; and
/// the button has at most one action that keeps running (`Action::Hold`,
/// `Action::Loop` or `Action::Repeat`), counting its tap and its gestures,
/// so one gesture of it always stops what it runs. Only a button with a
/// `hold` can write `stop_on_key`.
fn check_running(component: &Component) -> Result<(), TemplateInvalid> {
    let refuse = |code: InvalidCode| {
        Err(TemplateInvalid {
            at: Location::Component(component.id.clone()),
            code,
        })
    };
    let mut running = 0;
    let mut holds = 0;
    for (_, action) in component.actions() {
        match action {
            Action::Hold(keys) => {
                if keys.steps().len() > 1 {
                    return refuse(InvalidCode::HoldNeedsOneChord { field: "hold" });
                }
                holds += 1;
            }
            Action::Loop(looped) => {
                if looped.every < LoopAction::MIN_EVERY {
                    return refuse(InvalidCode::EveryTooShort {
                        ms: u64::try_from(looped.every.as_millis()).unwrap_or(u64::MAX),
                    });
                }
                if let Some(app) = looped.body.apps().next() {
                    return refuse(InvalidCode::NotAllowedInLoop {
                        action: app.reserved_name(),
                    });
                }
            }
            Action::Repeat(repeat) => {
                if repeat.every < LoopAction::MIN_EVERY {
                    return refuse(InvalidCode::EveryTooShort {
                        ms: u64::try_from(repeat.every.as_millis()).unwrap_or(u64::MAX),
                    });
                }
                if component.long_press.is_some() || component.double_tap.is_some() {
                    return refuse(InvalidCode::RepeatWithGestures);
                }
            }
            Action::App(_) | Action::Game(_) | Action::Keys(_) | Action::Sequence(_) => continue,
        }
        running += 1;
    }
    if running > 1 {
        return refuse(InvalidCode::TwoRunningActions);
    }
    if component.stop_on_key.is_some() && holds == 0 {
        return refuse(InvalidCode::StopOnKeyWithoutHold);
    }
    Ok(())
}

/// A button that shows a source cannot keep anything running with its tap:
/// a `hold`, a `loop` or a `repeat`.
fn show_with_running_action(component: &Component) -> Option<InvalidCode> {
    let running = matches!(
        component.action,
        Some(Action::Hold(_) | Action::Loop(_) | Action::Repeat(_))
    );
    (component.show.is_some() && running).then_some(InvalidCode::ShowWithRunningAction)
}

/// A button that shows a source cannot have a panel action as its tap:
/// quitting, the lock, navigation, the sidebar or a launcher. The lock and
/// the mouse guard only show whether they are on.
fn show_on_panel_action(component: &Component) -> Option<InvalidCode> {
    let show = component.show.as_ref()?;
    let panel = matches!(component.action, Some(Action::App(_)));
    let shows_itself = component.panel_toggle().is_some() && show.source == Source::SelfToggle;
    (panel && !shows_itself).then_some(InvalidCode::ShowOnPanelAction)
}

/// A button with a widget has nothing else to show: no source, no second text,
/// in any language, and no icon, whose place is that of the drawing.
fn widget_with_field(component: &Component) -> Option<InvalidCode> {
    component.widget.as_ref()?;
    let has_sublabel = component.visual.sublabel.is_some()
        || component
            .languages
            .values()
            .any(|entry| entry.sublabel.is_some());
    [
        ("show", component.show.is_some()),
        ("sublabel", has_sublabel),
        ("icon", component.visual.icon.is_some()),
    ]
    .into_iter()
    .find(|(_, used)| *used)
    .map(|(field, _)| InvalidCode::WidgetWithField { field })
}

/// A button has a tap, something to show, a source or a widget, or both.
fn nothing_to_do_or_show(component: &Component) -> Option<InvalidCode> {
    (component.action.is_none() && component.show.is_none() && component.widget.is_none())
        .then_some(InvalidCode::NothingToDoOrShow)
}

/// A button without a tap has no other gesture either, but for one with a
/// widget: its template says which gesture does something.
fn gesture_without_tap(component: &Component) -> Option<InvalidCode> {
    let gesture = component.long_press.is_some() || component.double_tap.is_some();
    (component.action.is_none() && component.widget.is_none() && gesture)
        .then_some(InvalidCode::GestureWithoutTap)
}

/// A button that shows `self.toggle` has a tap to switch it.
fn toggle_without_tap(component: &Component) -> Option<InvalidCode> {
    let toggle = matches!(
        component.show,
        Some(Show {
            source: Source::SelfToggle,
            ..
        })
    );
    (toggle && component.action.is_none()).then_some(InvalidCode::ToggleWithoutTap)
}

/// `self.toggle` is not read again: it has no `every_ms`.
fn refresh_not_for_source(component: &Component) -> Option<InvalidCode> {
    let show = component.show.as_ref()?;
    (show.source == Source::SelfToggle && show.every_ms.is_some())
        .then_some(InvalidCode::RefreshNotForSource)
}

/// The faces of the button, none for a button that shows no source.
fn faces(component: &Component) -> &[Face] {
    component
        .show
        .as_ref()
        .map_or(&[], |show| show.faces.as_slice())
}

/// The clock shows text: it has no faces.
fn states_not_for_source(component: &Component) -> Option<InvalidCode> {
    let show = component.show.as_ref()?;
    (matches!(show.source, Source::Clock(_)) && !show.faces.is_empty()).then(|| {
        InvalidCode::StatesNotForSource {
            source_name: show.source.name(),
        }
    })
}

/// Each face has a condition its source takes: `when` for the CPU and the
/// memory, `value` for `self.toggle`. The first face that does not is named by its kind of condition.
fn condition_not_for_source(component: &Component) -> Option<InvalidCode> {
    let show = component.show.as_ref()?;
    show.faces
        .iter()
        .find(|face| !show.source.takes(&face.condition))
        .map(|face| InvalidCode::ConditionNotForSource {
            condition: face.condition.written(),
            source_name: show.source.name(),
        })
}

/// No face gives a tap to a button without one: a button that only shows
/// stays so with every reading.
fn state_adds_a_tap(component: &Component) -> Option<InvalidCode> {
    (component.action.is_none() && faces(component).iter().any(|face| face.tap.is_some()))
        .then_some(InvalidCode::StateAddsATap)
}

/// The tap of a face only sends keys: it is no panel action and has no
/// panel step. The first face that does is told by its number.
fn panel_action_in_state(component: &Component) -> Option<InvalidCode> {
    faces(component)
        .iter()
        .position(|face| match &face.tap {
            Some(Action::App(_)) => true,
            Some(Action::Sequence(sequence)) => sequence.apps().next().is_some(),
            _ => false,
        })
        .map(|at| InvalidCode::InState {
            state: at + 1,
            code: Box::new(InvalidCode::PanelActionInState),
        })
}

/// No language gives a tap to a button without one: a button that only
/// shows stays so in every language. The first language that does is named.
fn language_adds_a_tap(component: &Component) -> Option<InvalidCode> {
    if component.action.is_some() {
        return None;
    }
    component
        .languages
        .iter()
        .find(|(_, entry)| entry.action.is_some())
        .map(|(language, _)| InvalidCode::LanguageAddsATap {
            language: language.as_str().to_string(),
        })
}

/// The lock and the mouse guard do the same whether they are on or off: no
/// face changes their tap. The first face that does is told by its number.
fn tap_in_panel_toggle(component: &Component) -> Option<InvalidCode> {
    component.panel_toggle()?;
    faces(component)
        .iter()
        .position(|face| face.tap.is_some())
        .map(|at| InvalidCode::InState {
            state: at + 1,
            code: Box::new(InvalidCode::TapInPanelToggle),
        })
}

/// The folders the buttons of `components` open, by any gesture, in their
/// order.
fn opened(components: &[Component]) -> impl Iterator<Item = &FolderId> + '_ {
    components
        .iter()
        .flat_map(Component::actions)
        .flat_map(|(_, action)| action.references())
        .filter_map(|reference| match reference {
            Ref::Folder(id) => Some(id),
            Ref::Page(_) => None,
        })
}

/// Whether `component` leaves a folder: `app.back`, `app.home` or
/// `app.go_to_page`, as the action of one of its gestures or as one of its
/// steps.
fn is_way_back(component: &Component) -> bool {
    let leaves = |app: &AppAction| {
        matches!(
            app,
            AppAction::Navigate(NavIntent::Back | NavIntent::Home | NavIntent::GoToPage(_))
        )
    };
    component.actions().any(|(_, action)| match action {
        Action::App(app) => leaves(app),
        Action::Sequence(sequence) => sequence.apps().any(leaves),
        // A loop never moves: `build` refuses its panel steps.
        Action::Game(_)
        | Action::Keys(_)
        | Action::Hold(_)
        | Action::Loop(_)
        | Action::Repeat(_) => false,
    })
}

/// Whether two buttons cover at least one same cell: their rows and their
/// columns both intersect. Counted in `u32`, so no span wraps around.
fn overlap(a: &ComponentPosition, b: &ComponentPosition) -> bool {
    let meet = |start_a: u16, span_a: u16, start_b: u16, span_b: u16| {
        let (start_a, start_b) = (u32::from(start_a), u32::from(start_b));
        start_a < start_b + u32::from(span_b) && start_b < start_a + u32::from(span_a)
    };
    meet(a.row, a.row_span, b.row, b.row_span) && meet(a.col, a.col_span, b.col, b.col_span)
}

/// How many keys fit the page area of `panel` with the layout tokens of
/// `theme`, in rows and columns: the same sums as
/// [`Template::check_fit_keys`], solved for the count. A key's side is `key`
/// or the theme's `size.button.min`, whichever is larger, and a layout token
/// the theme lacks counts as 0.
pub fn key_capacity_with(theme: &Theme, panel: PanelSize, key: u16) -> GridSize {
    let room = Room::beside(panel);
    // Beside the page, the strip takes nothing from it.
    Lengths::of(theme, room, key).keys(room, false)
}

/// How many buttons of `size` fit in a line of `length`: [`span`], solved for
/// the count.
fn capacity(length: u32, size: u32, gap: u32, pad: u32) -> u32 {
    length
        .saturating_sub(pad.saturating_mul(2))
        .saturating_add(gap)
        / size.saturating_add(gap).max(1)
}

/// How many buttons the sidebar can have on `panel` with the layout tokens of
/// `theme`, with its indicator strip or without it: the same sums as
/// [`Template::check_fit_keys`], solved for the count.
pub fn sidebar_capacity_with(theme: &Theme, panel: PanelSize, has_indicator: bool) -> u32 {
    sidebar_capacity_of(theme, Room::beside(panel), has_indicator)
}

/// [`sidebar_capacity_with`] in `room`.
fn sidebar_capacity_of(theme: &Theme, room: Room, has_indicator: bool) -> u32 {
    let px = Lengths::of(theme, room, 0);
    let along = match room.bar {
        BarShape::Row => u32::from(room.panel.width),
        BarShape::Column => u32::from(room.panel.height).saturating_sub(px.strip(has_indicator)),
    };
    capacity(along, px.touch, px.sidebar_gap, px.sidebar_pad)
}

/// The room `count` buttons of `size` need in a line: the buttons, the gaps
/// between them and the padding on both ends. `count` is at least 1.
fn span(count: u32, size: u32, gap: u32, pad: u32) -> u32 {
    count
        .saturating_mul(size)
        .saturating_add(count.saturating_sub(1).saturating_mul(gap))
        .saturating_add(pad.saturating_mul(2))
}

fn fits(area: FitArea, needed: u32, available: u32) -> Result<(), TemplateInvalid> {
    if needed <= available {
        Ok(())
    } else {
        Err(InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::ImageKind;
    use crate::image::ImageRef;
    use crate::key::{KeyChord, KeyMacro, ScanCode};
    use crate::language::FaceEntry;
    use crate::show::Condition;
    use crate::testing::{performance_meter, ComponentBuilder, TemplateFixture};
    use crate::theme::{Srgb8, ThemeCatalog, TokenPath, TokenRule, TokenSpec, TokenValue};
    use crate::view::FolderId;

    fn image(path: &str) -> ImageAsset {
        ImageAsset {
            origin: crate::ImageOrigin::File(ImagePath::parse(path).unwrap()),
            kind: ImageKind::Png,
            width: 1,
            height: 1,
            animated: false,
            bytes: vec![1u8, 2, 3].into(),
        }
    }

    /// The id `p<n>`, which `TemplateFixture::page` gives the page at `n`.
    fn page_id(n: usize) -> PageId {
        PageId::declared(&format!("p{n}")).unwrap()
    }

    fn one_page(id: &str) -> Vec<Page> {
        vec![Page::new(page_id(0), vec![ComponentBuilder::button(id).build()]).unwrap()]
    }

    #[test]
    fn build_refuses_a_background_given_after_the_images() {
        let built = TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
            .pages(one_page("btn"))
            .images(Vec::new())
            .background(Some(ImageRef(5)))
            .build();

        assert_eq!(built, Err(InvalidCode::UnknownImage(5).into()));
    }

    #[test]
    fn build_checks_in_the_documented_order() {
        // One failure of each kind; `attempt(fixed)` mends the first `fixed`.
        let attempt = |fixed: usize| {
            let page = Page::new(
                page_id(0),
                vec![
                    ComponentBuilder::button("a").build(),
                    ComponentBuilder::button("b")
                        .at(0, if fixed >= 3 { 2 } else { 0 })
                        .build(),
                    {
                        let jump = ComponentBuilder::button("jump").at(0, 1).tap(Action::App(
                            AppAction::Navigate(NavIntent::GoToPage(page_id(if fixed >= 6 {
                                0
                            } else {
                                5
                            }))),
                        ));
                        if fixed >= 12 {
                            jump.build()
                        } else {
                            let to_7 =
                                Action::App(AppAction::Navigate(NavIntent::GoToPage(page_id(7))));
                            jump.language("es", Some(to_7), None).build()
                        }
                    },
                    open("open_raid", "raid", 1, 0),
                    ComponentBuilder::button("open_marks")
                        .at(1, 1)
                        .tap(if fixed >= 7 {
                            Action::App(AppAction::Navigate(NavIntent::OpenFolder(
                                FolderId::new("marks").unwrap(),
                            )))
                        } else {
                            Action::App(AppAction::Navigate(NavIntent::NextPage))
                        })
                        .build(),
                    {
                        // Nothing to fire and, until mended, nothing to show;
                        // then a face with an image the template does not have.
                        let idle = ComponentBuilder::button("idle").at(2, 0).no_tap();
                        if fixed >= 10 {
                            idle.show(cpu_show(vec![Face {
                                image: Some(ImageRef(if fixed >= 11 { 0 } else { 9 })),
                                ..face(Condition::Above(80))
                            }]))
                            .build()
                        } else {
                            idle.build()
                        }
                    },
                ],
            )
            .unwrap();
            let raid_out = ComponentBuilder::button("raid_out")
                .tap(Action::App(AppAction::Navigate(if fixed >= 8 {
                    NavIntent::Back
                } else {
                    NavIntent::NextPage
                })))
                .build();
            let folders = vec![
                Folder::new(
                    raid(),
                    AfterPress::Close,
                    vec![Page::new(page_id(0), vec![raid_out]).unwrap()],
                )
                .unwrap(),
                Folder::new(
                    FolderId::new(if fixed >= 1 { "marks" } else { "raid" }).unwrap(),
                    AfterPress::Close,
                    vec![Page::new(page_id(0), vec![back("marks_back")]).unwrap()],
                )
                .unwrap(),
            ];
            let mut quit = ComponentBuilder::button("quit")
                .at(1, 0)
                .tap(Action::App(AppAction::Quit))
                .build();
            quit.visual.sublabel = (fixed < 5).then(|| "Bye".into());
            let mut lock = ComponentBuilder::button(if fixed >= 2 { "lock" } else { "a" })
                .tap(Action::App(AppAction::ToggleLock))
                .build();
            lock.disabled_when_locked = Some(fixed < 4);
            let images = if fixed >= 9 {
                vec![image("a.png")]
            } else {
                Vec::new()
            };
            TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
                .pages(vec![page])
                .folders(folders)
                .sidebar(Sidebar {
                    default_side: SidebarSide::Right,
                    components: vec![lock, quit],
                })
                .background(Some(ImageRef(0)))
                .images(images)
                .build()
        };

        let expected = [
            InvalidCode::DuplicateFolderId(raid()).into(),
            InvalidCode::DuplicateComponentId("a".into()).into(),
            TemplateInvalid {
                at: Location::View(ViewKey::root(page_id(0))),
                code: InvalidCode::CellsOverlap {
                    a: "a".into(),
                    b: "b".into(),
                },
            },
            TemplateInvalid {
                at: Location::Component(ComponentId::new("lock")),
                code: InvalidCode::LockCannotBeDisabled,
            },
            TemplateInvalid {
                at: Location::Component(ComponentId::new("quit")),
                code: InvalidCode::NotAllowedInSidebar { field: "sublabel" },
            },
            InvalidCode::InvalidPageReference(page_id(5)).into(),
            InvalidCode::FolderUnreachable(FolderId::new("marks").unwrap()).into(),
            InvalidCode::FolderWithoutExit(in_raid(0)).into(),
            InvalidCode::UnknownImage(0).into(),
            TemplateInvalid {
                at: Location::Component(ComponentId::new("idle")),
                code: InvalidCode::NothingToDoOrShow,
            },
            TemplateInvalid {
                at: Location::Template,
                code: InvalidCode::InState {
                    state: 1,
                    code: Box::new(InvalidCode::UnknownImage(9)),
                },
            },
            in_language(
                "es",
                Location::Template,
                InvalidCode::InvalidPageReference(page_id(7)),
            ),
        ];
        for (fixed, error) in expected.into_iter().enumerate() {
            assert_eq!(attempt(fixed).err(), Some(error), "attempt({fixed})");
        }
        assert!(attempt(12).is_ok(), "attempt(12): {:?}", attempt(12).err());

        // No pages is found before two buttons with one id.
        let lock = || {
            ComponentBuilder::button("lock")
                .tap(Action::App(AppAction::ToggleLock))
                .build()
        };
        let empty = TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
            .sidebar(Sidebar {
                default_side: SidebarSide::Right,
                components: vec![lock(), lock()],
            })
            .build();
        assert_eq!(empty, Err(InvalidCode::EmptyTemplate.into()));
    }

    fn tag(raw: &str) -> LanguageTag {
        LanguageTag::parse(raw).unwrap()
    }

    /// What a face says in a language.
    fn says(label: Option<&str>, sublabel: Option<&str>) -> FaceEntry {
        FaceEntry {
            label: label.map(str::to_string),
            sublabel: sublabel.map(str::to_string),
        }
    }

    /// The clock in its own format, read as often as it says.
    fn clock_show() -> Show {
        Show {
            source: crate::show::Source::Clock(crate::show::ClockFormat::default()),
            every_ms: None,
            faces: Vec::new(),
            decimal_mark: '.',
        }
    }

    /// A face with `condition` that changes nothing else.
    fn face(condition: Condition) -> Face {
        Face {
            condition,
            label: None,
            sublabel: None,
            icon: None,
            image: None,
            style: ThemeOverrides::default(),
            tone: None,
            tap: None,
            languages: BTreeMap::new(),
        }
    }

    /// The CPU, with `faces`.
    fn cpu_show(faces: Vec<Face>) -> Show {
        Show {
            source: crate::show::Source::SystemCpu,
            every_ms: None,
            faces,
            decimal_mark: '.',
        }
    }

    /// A style of the colours `tokens` give, each `#rrggbb` written as its
    /// three numbers.
    fn style_of(tokens: &[(&str, (u8, u8, u8))]) -> ThemeOverrides {
        let specs = crate::theme::STYLE_TOKENS
            .iter()
            .map(|path| TokenSpec {
                path: TokenPath::new(path).unwrap(),
                default: TokenValue::Color(Srgb8 { r: 0, g: 0, b: 0 }.into()),
                themeable: true,
                fixed: false,
                rule: TokenRule::Any,
                alias: None,
            })
            .collect();
        ThemeCatalog::new(specs)
            .unwrap()
            .resolve_partial(
                tokens
                    .iter()
                    .map(|(path, (r, g, b))| {
                        (
                            path.to_string(),
                            TokenValue::Color(
                                Srgb8 {
                                    r: *r,
                                    g: *g,
                                    b: *b,
                                }
                                .into(),
                            ),
                        )
                    })
                    .collect(),
            )
            .unwrap()
    }

    /// Steps of Q held `hold` ms and then M: `hold` + 30 ms.
    fn q_then_m(hold: u64) -> Action {
        Action::Sequence(
            crate::step::Sequence::new(vec![key_step(16, hold), key_step(50, 0)]).unwrap(),
        )
    }

    /// 2026-12-10 at `hour`:`minute`.
    fn time_at(hour: u8, minute: u8) -> Reading {
        Reading::Time(crate::show::LocalTime {
            year: 2026,
            month: 12,
            day: 10,
            hour,
            minute,
            second: 0,
        })
    }

    /// A template of one page with `button`, or what `build` says of it.
    fn only(button: ComponentBuilder) -> Result<Template, TemplateInvalid> {
        TemplateFixture::new()
            .page(vec![button.build()])
            .try_build()
    }

    fn on_button(id: &str, code: InvalidCode) -> TemplateInvalid {
        TemplateInvalid {
            at: Location::Component(ComponentId::new(id)),
            code,
        }
    }

    #[test]
    fn a_button_that_shows_writes_its_value_in_its_label() {
        let clock = ComponentBuilder::button("clock")
            .no_tap()
            .label("Hora {value}")
            .show(clock_show())
            .build();
        let faced = clock.faced(Some(&time_at(13, 5)));
        assert_eq!(faced.visual.label.as_deref(), Some("Hora 13:05"));
        assert_eq!(
            clock.faced(None).visual.label.as_deref(),
            Some("Hora \u{2013}")
        );
        // The rest is the button's.
        assert_eq!(faced.id, clock.id);
        assert_eq!(faced.action, None);
        // Without a label it stays without one: the view shows its id.
        let unlabelled = ComponentBuilder::button("clock")
            .no_tap()
            .show(clock_show())
            .build();
        assert_eq!(unlabelled.faced(Some(&time_at(13, 5))), unlabelled);
        // A button that shows nothing is as it is written, `{value}` and all.
        let plain = ComponentBuilder::button("b").label("Hora {value}").build();
        assert_eq!(plain.faced(Some(&time_at(13, 5))), plain);
        assert_eq!(plain.with_face(0), plain);
    }

    #[test]
    fn a_button_without_a_tap_fires_nothing() {
        let mut clock = ComponentBuilder::button("clock")
            .no_tap()
            .show(clock_show())
            .build();
        for gesture in [
            Gesture::Tap,
            Gesture::LongPress,
            Gesture::DoubleTap,
            Gesture::Down,
        ] {
            assert_eq!(clock.action_for(gesture), None, "{gesture:?}");
            assert_eq!(
                clock.lock_rule_for(gesture),
                LockRule::Allows,
                "{gesture:?}"
            );
        }
        assert_eq!(clock.actions().count(), 0);
        clock.disabled_when_locked = Some(true);
        assert_eq!(clock.lock_rule(), LockRule::Allows);
    }

    #[test]
    fn shown_keeps_a_button_without_a_tap() {
        use crate::testing::launch;
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("clock")
                    .no_tap()
                    .show(clock_show())
                    .build(),
                ComponentBuilder::button("hidden")
                    .at(0, 1)
                    .tap(launch("y"))
                    .build(),
            ])
            .build();

        let shown = template.shown(only_x);

        let page = shown.pages()[0].components();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0], template.pages()[0].components()[0]);
    }

    #[test]
    fn a_button_that_shows_or_has_no_tap_keeps_its_rules() {
        let shows = || ComponentBuilder::button("x").show(clock_show());
        assert_eq!(
            only(shows().tap(hold_of(&[17]))).unwrap_err(),
            on_button("x", InvalidCode::ShowWithRunningAction)
        );
        assert_eq!(
            only(shows().tap(repeat_of(100))).unwrap_err(),
            on_button("x", InvalidCode::ShowWithRunningAction)
        );
        assert_eq!(
            only(shows().tap(Action::App(AppAction::ToggleLock))).unwrap_err(),
            on_button("x", InvalidCode::ShowOnPanelAction)
        );
        assert_eq!(
            only(ComponentBuilder::button("x").no_tap()).unwrap_err(),
            on_button("x", InvalidCode::NothingToDoOrShow)
        );
        assert_eq!(
            only(shows().no_tap().long_press(keys_m())).unwrap_err(),
            on_button("x", InvalidCode::GestureWithoutTap)
        );
        assert_eq!(
            only(shows().no_tap().double_tap(keys_m())).unwrap_err(),
            on_button("x", InvalidCode::GestureWithoutTap)
        );
        assert_eq!(
            only(shows().no_tap().language("es", Some(keys_m()), None)).unwrap_err(),
            on_button(
                "x",
                InvalidCode::LanguageAddsATap {
                    language: "es".into()
                }
            )
        );
        // What they allow: only showing, showing over keys, and a label by
        // language on a button without a tap.
        assert!(only(shows().no_tap()).is_ok());
        assert!(only(shows().tap(keys_m())).is_ok());
        assert!(only(shows().no_tap().language("es", None, Some("Hora"))).is_ok());
    }

    #[test]
    fn the_rules_of_a_button_that_shows_go_in_their_order() {
        // `a` breaks the third, `b` the first: the first rule goes over
        // every button before the next.
        let built = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("a").no_tap().build(),
                ComponentBuilder::button("b")
                    .at(0, 1)
                    .show(clock_show())
                    .tap(hold_of(&[17]))
                    .build(),
            ])
            .try_build();
        assert_eq!(
            built.unwrap_err(),
            on_button("b", InvalidCode::ShowWithRunningAction)
        );
    }

    // --- Widgets ---

    fn meter() -> ComponentBuilder {
        ComponentBuilder::button("cpu").widget(performance_meter(&[]))
    }

    fn a_picture() -> ImageAsset {
        ImageAsset {
            origin: crate::image::ImageOrigin::File(
                crate::image::ImagePath::parse("a.png").unwrap(),
            ),
            kind: crate::image::ImageKind::Png,
            width: 1,
            height: 1,
            animated: false,
            bytes: vec![1u8].into(),
        }
    }

    #[test]
    fn a_widget_needs_no_tap() {
        let template = only(meter().no_tap()).unwrap();
        let button = &template.pages()[0].components()[0];
        assert_eq!(button.action, None);
        assert_eq!(button.widget, Some(performance_meter(&[])));
        // And it may have any.
        for tap in [
            keys_m(),
            hold_of(&[17]),
            repeat_of(100),
            Action::App(AppAction::ToggleLock),
        ] {
            assert!(only(meter().tap(tap.clone())).is_ok(), "{tap:?}");
        }
    }

    #[test]
    fn a_widget_takes_a_long_press_without_a_tap() {
        let template = only(meter().no_tap().long_press(keys_m())).unwrap();
        let button = &template.pages()[0].components()[0];
        assert_eq!(button.action_for(Gesture::LongPress), Some(&keys_m()));
        assert_eq!(button.action_for(Gesture::Tap), None);
        assert!(only(meter().no_tap().double_tap(keys_m())).is_ok());
        // Without the widget it still needs one.
        let plain = ComponentBuilder::button("cpu").show(clock_show()).no_tap();
        assert_eq!(
            only(plain.long_press(keys_m())).unwrap_err(),
            on_button("cpu", InvalidCode::GestureWithoutTap)
        );
    }

    /// A gesture with no tap beside it is as any other for the lock.
    #[test]
    fn the_lock_stops_a_gesture_of_a_widget_without_a_tap() {
        let next_page = || Action::App(AppAction::Navigate(NavIntent::NextPage));
        let build = |button: ComponentBuilder| button.build();
        for (gesture, moves, sends) in [
            (
                Gesture::LongPress,
                meter().no_tap().long_press(next_page()),
                meter().no_tap().long_press(keys_m()),
            ),
            (
                Gesture::DoubleTap,
                meter().no_tap().double_tap(next_page()),
                meter().no_tap().double_tap(keys_m()),
            ),
        ] {
            let rule = |button: ComponentBuilder| build(button).lock_rule_for(gesture);
            assert_eq!(rule(moves.clone()), LockRule::Blocks, "{gesture:?}");
            assert_eq!(rule(sends.clone()), LockRule::Allows, "{gesture:?}");
            // What the template says counts more.
            let said =
                |button: ComponentBuilder, disabled| rule(button.disabled_when_locked(disabled));
            assert_eq!(said(moves, false), LockRule::Allows, "{gesture:?}");
            assert_eq!(said(sends, true), LockRule::Blocks, "{gesture:?}");
        }
    }

    #[test]
    fn a_widget_takes_no_show() {
        let refused = |button: ComponentBuilder| only(button).unwrap_err();
        let with = |field| on_button("cpu", InvalidCode::WidgetWithField { field });
        assert_eq!(refused(meter().no_tap().show(clock_show())), with("show"));
        assert_eq!(refused(meter().show(clock_show())), with("show"));
        let built = TemplateFixture::new()
            .page(vec![meter().icon(ImageRef(0)).build()])
            .builder()
            .images(vec![a_picture()])
            .build();
        assert_eq!(built.unwrap_err(), with("icon"));
        let mut two_lines = meter().build();
        two_lines.visual.sublabel = Some("GPU".into());
        let built = TemplateFixture::new().page(vec![two_lines]).try_build();
        assert_eq!(built.unwrap_err(), with("sublabel"));
        // Nor in another language.
        let mut in_spanish = meter().language("es", None, Some("Procesador")).build();
        let spanish = LanguageTag::parse("es").unwrap();
        let entry = in_spanish.languages.get_mut(&spanish).unwrap();
        entry.sublabel = Some("GPU".into());
        let built = TemplateFixture::new().page(vec![in_spanish]).try_build();
        assert_eq!(built.unwrap_err(), with("sublabel"));
    }

    /// A picture goes under the drawing, and its name has its languages.
    #[test]
    fn a_widget_takes_the_looks_of_a_button() {
        let mut button = meter()
            .no_tap()
            .image(ImageRef(0))
            .label("CPU")
            .language("es", None, Some("Procesador"))
            .build();
        button.visual.hide_label = true;
        button.tone = Some(Tone::Success);
        let built = TemplateFixture::new()
            .page(vec![button.clone()])
            .builder()
            .images(vec![a_picture()])
            .build();
        assert_eq!(built.unwrap().pages()[0].components(), [button]);
    }

    #[test]
    fn a_widget_is_not_for_the_sidebar() {
        let built = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("map").build()])
            .sidebar(vec![meter().build()])
            .try_build();
        assert_eq!(
            built.unwrap_err(),
            on_button("cpu", InvalidCode::NotAllowedInSidebar { field: "widget" })
        );
    }

    /// Its cells would be a hole.
    #[test]
    fn shown_keeps_a_widget_without_a_tap() {
        let template = only(meter().no_tap()).unwrap();
        let shown = template.shown(|_| false);
        assert_eq!(
            shown.pages()[0].components(),
            template.pages()[0].components()
        );
    }

    const BACKGROUND: &str = "color.button.background.rest";
    const TEXT: &str = "color.button.text.rest";
    const BORDER: &str = "color.button.border";

    #[test]
    fn a_face_tone_replaces_the_button_tone_and_no_tone_keeps_it() {
        let mut button = ComponentBuilder::button("cpu").tap(keys_m()).build();
        button.tone = Some(Tone::Danger);
        let hot = Face {
            tone: Some(Tone::Success),
            ..face(Condition::Above(80))
        };
        button.show = Some(cpu_show(vec![hot, face(Condition::Below(10))]));
        assert_eq!(button.with_face(0).tone, Some(Tone::Success));
        assert_eq!(button.with_face(1).tone, Some(Tone::Danger));
        assert_eq!(button.with_face(2).tone, Some(Tone::Danger));
    }

    /// Every look a button may have but its second text: an icon, a hidden name, an image, a tone
    /// and a colour of its own.
    fn dressed(id: &str, action: Action) -> Component {
        let mut button = ComponentBuilder::button(id)
            .tap(action)
            .label("Its name")
            .icon(ImageRef(0))
            .image(ImageRef(1))
            .build();
        button.visual.hide_label = true;
        button.tone = Some(Tone::Info);
        button.style = red_background();
        button
    }

    /// A style with one colour of its own.
    fn red_background() -> ThemeOverrides {
        let red = Srgb8 { r: 255, g: 0, b: 0 };
        [(
            TokenPath::new(BACKGROUND).unwrap(),
            TokenValue::Color(red.into()),
        )]
        .into_iter()
        .collect()
    }

    /// A template with `page` on its one page, after a button of a game, `sidebar` in its sidebar, and
    /// the images `a.png` and `b.png`.
    fn dressing(
        page: Vec<Component>,
        sidebar: Vec<Component>,
    ) -> Result<Template, TemplateInvalid> {
        let mut buttons = vec![ComponentBuilder::button("game")
            .at(5, 5)
            .tap(keys_m())
            .build()];
        buttons.extend(page);
        TemplateFixture::new()
            .page(buttons)
            .sidebar(sidebar)
            .builder()
            .images(vec![image("a.png"), image("b.png")])
            .build()
    }

    #[test]
    fn the_sidebar_takes_an_image_a_tone_and_colours() {
        let lock = dressed("lock", Action::App(AppAction::ToggleLock));
        let built = dressing(vec![], vec![lock.clone()]).unwrap();
        assert_eq!(built.sidebar().components, [lock]);

        // Each of them alone, in a state too.
        let mut only_image = ComponentBuilder::button("x").tap(keys_m()).build();
        only_image.visual.image = Some(ImageRef(0));
        let mut only_tone = ComponentBuilder::button("x").tap(keys_m()).build();
        only_tone.tone = Some(Tone::Danger);
        let mut only_style = ComponentBuilder::button("x").tap(keys_m()).build();
        only_style.style = red_background();
        let with = |change: Face| {
            ComponentBuilder::button("x")
                .tap(keys_m())
                .show(cpu_show(vec![change]))
                .build()
        };
        let hot = || face(Condition::Above(80));
        for button in [
            only_image,
            only_tone,
            only_style,
            with(Face {
                image: Some(ImageRef(0)),
                ..hot()
            }),
            with(Face {
                tone: Some(Tone::Danger),
                ..hot()
            }),
            with(Face {
                style: red_background(),
                ..hot()
            }),
        ] {
            let built = dressing(vec![], vec![button.clone()]);
            assert_eq!(built.map(|_| ()), Ok(()), "{button:?}");
        }
    }

    #[test]
    fn quit_takes_all_a_button_does() {
        let quit = || dressed("quit", Action::App(AppAction::Quit));
        let in_sidebar = dressing(vec![], vec![quit()]).unwrap();
        assert_eq!(in_sidebar.sidebar().components, [quit()]);
        let on_page = dressing(vec![quit()], vec![]).unwrap();
        assert_eq!(on_page.pages()[0].components()[1], quit());

        // Its second text only on a page, as any other button's.
        let mut told = quit();
        told.visual.hide_label = false;
        told.visual.sublabel = Some("Closes Plinth".into());
        let built = dressing(vec![told.clone()], vec![]);
        assert_eq!(built.map(|_| ()), Ok(()));
        assert_eq!(
            dressing(vec![], vec![told]).unwrap_err(),
            on_button(
                "quit",
                InvalidCode::NotAllowedInSidebar { field: "sublabel" }
            )
        );
    }

    #[test]
    fn the_sidebar_still_refuses_a_second_text_and_a_size() {
        for quits in [false, true] {
            let action = || {
                if quits {
                    Action::App(AppAction::Quit)
                } else {
                    keys_m()
                }
            };
            let plain = || ComponentBuilder::button("x").tap(action());
            let mut told = plain().build();
            told.visual.sublabel = Some("More".into());
            for (field, button) in [
                ("sublabel", told),
                ("row_span", plain().span(2, 1).build()),
                ("col_span", plain().span(1, 2).build()),
            ] {
                assert_eq!(
                    dressing(vec![], vec![button]).unwrap_err(),
                    on_button("x", InvalidCode::NotAllowedInSidebar { field }),
                    "{field}, quits: {quits}"
                );
            }
        }

        // In a state too.
        let cpu = ComponentBuilder::button("cpu")
            .tap(keys_m())
            .show(cpu_show(vec![
                face(Condition::Above(80)),
                Face {
                    sublabel: Some("Hot".into()),
                    ..face(Condition::Below(10))
                },
            ]))
            .build();
        assert_eq!(
            dressing(vec![], vec![cpu]).unwrap_err(),
            in_state(
                2,
                "cpu",
                InvalidCode::NotAllowedInSidebar { field: "sublabel" }
            )
        );
    }

    #[test]
    fn only_the_tap_that_closes_plinth_quits() {
        let button = |action| ComponentBuilder::button("x").tap(action).build();
        assert!(button(Action::App(AppAction::Quit)).quits());
        assert!(!button(Action::App(AppAction::ToggleLock)).quits());
        assert!(!button(keys_m()).quits());
        let idle = ComponentBuilder::button("x")
            .no_tap()
            .show(cpu_show(vec![]));
        assert!(!idle.build().quits());
    }

    #[test]
    fn the_template_keeps_the_theme_base_it_was_given() {
        let bare = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").tap(keys_m()).build()])
            .build();
        assert_eq!(bare.theme_base(), None);
        assert_eq!(bare.theme_name(), &ThemeName::default_name());
        let named = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").tap(keys_m()).build()])
            .builder()
            .theme_base(Some(ThemeName::new("default").unwrap()))
            .build()
            .unwrap();
        assert_eq!(named.theme_base(), Some(&ThemeName::default_name()));
        assert_eq!(named.theme_name(), &ThemeName::default_name());
    }

    #[test]
    fn a_face_changes_what_it_says_and_keeps_the_rest() {
        let button = ComponentBuilder::button("cpu")
            .tap(keys_m())
            .label("CPU {value}%")
            .icon(ImageRef(0))
            .disabled_when_locked(true)
            .build();
        let mut button = button;
        button.style = style_of(&[(BACKGROUND, (1, 1, 1)), (TEXT, (2, 2, 2))]);
        let hot = Face {
            label: Some("Hot {value}%".into()),
            icon: Some(ImageRef(1)),
            style: style_of(&[(BORDER, (3, 3, 3)), (BACKGROUND, (122, 31, 31))]),
            tap: Some(ctrl(1)),
            ..face(Condition::Above(80))
        };
        let pictured = Face {
            image: Some(ImageRef(2)),
            ..face(Condition::Below(10))
        };
        button.show = Some(cpu_show(vec![hot, pictured]));

        let first = button.with_face(0);
        assert_eq!(first.visual.label.as_deref(), Some("Hot {value}%"));
        assert_eq!(first.visual.icon, Some(ImageRef(1)));
        assert_eq!(first.visual.image, None);
        assert_eq!(first.action, Some(ctrl(1)));
        assert_eq!(
            first.style,
            style_of(&[
                (BACKGROUND, (122, 31, 31)),
                (TEXT, (2, 2, 2)),
                (BORDER, (3, 3, 3)),
            ])
        );
        // What it does not say is the button's.
        assert_eq!(first.id, button.id);
        assert_eq!(first.position, button.position);
        assert_eq!(first.disabled_when_locked, Some(true));
        assert_eq!(first.show, button.show);

        let second = button.with_face(1);
        assert_eq!(second.visual.label.as_deref(), Some("CPU {value}%"));
        assert_eq!(second.visual.icon, Some(ImageRef(0)));
        assert_eq!(second.visual.image, Some(ImageRef(2)));
        assert_eq!(second.action, Some(keys_m()));
        assert_eq!(second.style, button.style);
        // A face it does not have leaves it as it is.
        assert_eq!(button.with_face(2), button);

        // The reading chooses the face, then writes its value.
        let faced = button.faced(Some(&Reading::Percent(90)));
        assert_eq!(faced.visual.label.as_deref(), Some("Hot 90%"));
        assert_eq!(faced.action, Some(ctrl(1)));
        assert_eq!(faced.visual.icon, Some(ImageRef(1)));
        let cool = button.faced(Some(&Reading::Percent(50)));
        assert_eq!(cool.visual.label.as_deref(), Some("CPU 50%"));
        assert_eq!(cool.action, Some(keys_m()));
        assert_eq!(cool.style, button.style);
        assert_eq!(
            button.faced(Some(&Reading::Percent(5))).visual.image,
            Some(ImageRef(2))
        );
        assert_eq!(
            button.faced(None).visual.label.as_deref(),
            Some("CPU \u{2013}%")
        );
    }

    #[test]
    fn a_face_says_its_label_in_its_language() {
        let mut spanish_face = face(Condition::Above(80));
        spanish_face.label = Some("Hot".into());
        spanish_face
            .languages
            .insert(tag("es"), says(Some("Caliente {value}"), None));
        let own_face = Face {
            label: Some("Busy".into()),
            ..face(Condition::Above(50))
        };
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("cpu")
                .tap(keys_m())
                .label("CPU")
                .language("es", None, Some("Procesador"))
                .show(cpu_show(vec![spanish_face, own_face]))
                .build()])
            .build();
        let spanish = template.in_language(Some(&tag("es")), Some(&tag("es")));
        let cpu = spanish.find_component(&ComponentId::new("cpu")).unwrap();
        // The face's in the language, then the face's own, then the
        // button's in the language.
        assert_eq!(
            cpu.faced(Some(&Reading::Percent(90)))
                .visual
                .label
                .as_deref(),
            Some("Caliente 90")
        );
        assert_eq!(
            cpu.faced(Some(&Reading::Percent(60)))
                .visual
                .label
                .as_deref(),
            Some("Busy")
        );
        assert_eq!(
            cpu.faced(Some(&Reading::Percent(10)))
                .visual
                .label
                .as_deref(),
            Some("Procesador")
        );
        // As written, the face says its own label.
        let english = template.find_component(&ComponentId::new("cpu")).unwrap();
        assert_eq!(
            english
                .faced(Some(&Reading::Percent(90)))
                .visual
                .label
                .as_deref(),
            Some("Hot")
        );
        // A language only a face declares is the template's too.
        let only_face = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("cpu")
                .tap(keys_m())
                .label("CPU")
                .show(cpu_show(vec![Face {
                    languages: BTreeMap::from([(tag("fr"), says(Some("Chaud"), None))]),
                    ..face(Condition::Above(80))
                }]))
                .build()])
            .build();
        assert_eq!(only_face.text_languages(), BTreeSet::from([tag("fr")]));
        let french = only_face.in_language(Some(&tag("fr")), Some(&tag("fr")));
        let cpu = french.find_component(&ComponentId::new("cpu")).unwrap();
        assert_eq!(
            cpu.faced(Some(&Reading::Percent(90)))
                .visual
                .label
                .as_deref(),
            Some("Chaud")
        );
    }

    #[test]
    fn a_face_keeps_the_rules_of_its_button() {
        let cpu = |faces: Vec<Face>| ComponentBuilder::button("x").show(cpu_show(faces));
        let tapping = |tap: Action| Face {
            tap: Some(tap),
            ..face(Condition::Above(80))
        };
        // The clock shows text, so it has no faces, whatever they say.
        assert_eq!(
            only(ComponentBuilder::button("x").tap(keys_m()).show(Show {
                faces: vec![face(Condition::Above(80))],
                ..clock_show()
            }))
            .unwrap_err(),
            on_button(
                "x",
                InvalidCode::StatesNotForSource {
                    source_name: "clock"
                }
            )
        );
        assert_eq!(
            only(
                cpu(vec![
                    face(Condition::Above(80)),
                    face(Condition::Value(true))
                ])
                .tap(keys_m())
            )
            .unwrap_err(),
            on_button(
                "x",
                InvalidCode::ConditionNotForSource {
                    condition: "value",
                    source_name: "system.cpu"
                }
            )
        );
        assert_eq!(
            only(cpu(vec![tapping(keys_m())]).no_tap()).unwrap_err(),
            on_button("x", InvalidCode::StateAddsATap)
        );
        let home = Action::App(AppAction::Navigate(NavIntent::Home));
        // Before a panel action, a tap on a button without one.
        assert_eq!(
            only(cpu(vec![tapping(home.clone())]).no_tap()).unwrap_err(),
            on_button("x", InvalidCode::StateAddsATap)
        );
        assert_eq!(
            only(cpu(vec![face(Condition::Below(5)), tapping(home)]).tap(keys_m())).unwrap_err(),
            // It says which state, as what else is wrong with one: it did not.
            in_state(2, "x", InvalidCode::PanelActionInState)
        );
        let home_step = Action::Sequence(
            crate::step::Sequence::new(vec![
                key_step(50, 0),
                crate::step::Step::App(AppAction::Navigate(NavIntent::Home)),
            ])
            .unwrap(),
        );
        assert_eq!(
            only(cpu(vec![tapping(home_step)]).tap(keys_m())).unwrap_err(),
            in_state(1, "x", InvalidCode::PanelActionInState)
        );
        // What they allow: a face over a button without a tap that changes
        // only what it shows, and keys, steps of keys or a game action over
        // a tap.
        assert!(only(cpu(vec![face(Condition::Above(80))]).no_tap()).is_ok());
        assert!(only(cpu(vec![tapping(ctrl(1)), tapping(q_then_m(100))]).tap(keys_m())).is_ok());
    }

    /// `self.toggle`, with `faces`, read as often as it says.
    fn toggle_show(every_ms: Option<u32>, faces: Vec<Face>) -> Show {
        Show {
            source: crate::show::Source::SelfToggle,
            every_ms,
            faces,
            decimal_mark: '.',
        }
    }

    #[test]
    fn a_toggle_keeps_its_rules() {
        let toggle = |every_ms: Option<u32>, faces: Vec<Face>| {
            ComponentBuilder::button("x").show(toggle_show(every_ms, faces))
        };
        // No tap to switch it, before an `every_ms`.
        assert_eq!(
            only(toggle(Some(1000), vec![]).no_tap()).unwrap_err(),
            on_button("x", InvalidCode::ToggleWithoutTap)
        );
        assert_eq!(
            only(toggle(Some(1000), vec![]).tap(keys_m())).unwrap_err(),
            on_button("x", InvalidCode::RefreshNotForSource)
        );
        // Before the faces: an `every_ms` on a toggle whose face has `when`.
        assert_eq!(
            only(toggle(Some(1000), vec![face(Condition::Above(80))]).tap(keys_m())).unwrap_err(),
            on_button("x", InvalidCode::RefreshNotForSource)
        );
        assert_eq!(
            only(
                toggle(
                    None,
                    vec![face(Condition::Value(true)), face(Condition::Above(80))]
                )
                .tap(keys_m())
            )
            .unwrap_err(),
            on_button(
                "x",
                InvalidCode::ConditionNotForSource {
                    condition: "when",
                    source_name: "self.toggle"
                }
            )
        );
        // What it allows: a tap and faces with `value`, which may send keys.
        let on_keys = Face {
            tap: Some(ctrl(1)),
            label: Some("On".into()),
            ..face(Condition::Value(true))
        };
        assert!(only(toggle(None, vec![]).tap(keys_m())).is_ok());
        assert!(
            only(toggle(None, vec![on_keys, face(Condition::Value(false))]).tap(keys_m())).is_ok()
        );
        // A toggle without a tap breaks the rule of the toggle, not the
        // one of a button with nothing to do: it shows.
        assert_eq!(
            only(toggle(None, vec![]).no_tap().long_press(keys_m())).unwrap_err(),
            on_button("x", InvalidCode::GestureWithoutTap)
        );
    }

    #[test]
    fn a_toggle_shows_its_face_for_its_state() {
        let button = ComponentBuilder::button("full_screen")
            .tap(keys_m())
            .label("Full screen {value}")
            .show(toggle_show(
                None,
                vec![Face {
                    label: Some("Exit full screen {value}".into()),
                    tap: Some(ctrl(1)),
                    ..face(Condition::Value(true))
                }],
            ))
            .build();
        let off = button.faced(None);
        assert_eq!(off.visual.label.as_deref(), Some("Full screen off"));
        assert_eq!(off.action, Some(keys_m()));
        let on = button.faced(Some(&Reading::Toggle(true)));
        assert_eq!(on.visual.label.as_deref(), Some("Exit full screen on"));
        assert_eq!(on.action, Some(ctrl(1)));
        let back = button.faced(Some(&Reading::Toggle(false)));
        assert_eq!(back.visual.label.as_deref(), Some("Full screen off"));
    }

    /// The two buttons that turn something of the panel on and off.
    const PANEL_TOGGLES: [(AppAction, PanelToggle); 2] = [
        (AppAction::ToggleLock, PanelToggle::Lock),
        (AppAction::ToggleMouseGuard, PanelToggle::MouseGuard),
    ];

    /// A face with all the look a button of the sidebar may have.
    fn dressed_face(on: bool) -> Face {
        Face {
            label: Some("Another name".into()),
            icon: Some(ImageRef(0)),
            image: Some(ImageRef(1)),
            tone: Some(Tone::Warning),
            style: red_background(),
            ..face(Condition::Value(on))
        }
    }

    #[test]
    fn the_lock_and_the_mouse_button_show_themselves() {
        for (action, toggle) in PANEL_TOGGLES {
            let plain = || ComponentBuilder::button("x").tap(Action::App(action.clone()));
            assert_eq!(plain().build().panel_toggle(), Some(toggle));
            for faces in [
                vec![],
                vec![dressed_face(true)],
                vec![dressed_face(false)],
                vec![dressed_face(true), dressed_face(false)],
            ] {
                let one = || plain().show(toggle_show(None, faces.clone())).build();
                assert_eq!(one().panel_toggle(), Some(toggle));
                let in_sidebar = dressing(vec![], vec![one()]);
                assert_eq!(in_sidebar.map(|_| ()), Ok(()), "{toggle:?}: {faces:?}");
                let on_page = dressing(vec![one()], vec![]);
                assert_eq!(on_page.map(|_| ()), Ok(()), "{toggle:?}: {faces:?}");
            }
        }
        for action in [
            keys_m(),
            Action::App(AppAction::Quit),
            Action::App(AppAction::SwitchSidebarSide),
        ] {
            let other = ComponentBuilder::button("x").tap(action).build();
            assert_eq!(other.panel_toggle(), None, "{other:?}");
        }
        let shows = ComponentBuilder::button("x").no_tap().show(clock_show());
        assert_eq!(shows.build().panel_toggle(), None);
    }

    /// Which of its faces, or the button itself, is what is seen while it is on.
    #[test]
    fn what_is_seen_on_is_the_face_of_on_or_the_button_without_the_one_of_off() {
        let of = |action: Action, values: &[bool]| {
            let faces = values.iter().map(|on| face(Condition::Value(*on)));
            let show = toggle_show(None, faces.collect());
            let button = ComponentBuilder::button("x").tap(action).show(show).build();
            let faces = (0..values.len()).map(|at| button.is_on_with(Some(at)));
            (button.is_on_with(None), faces.collect::<Vec<_>>())
        };
        for (action, _) in PANEL_TOGGLES {
            let tap = || Action::App(action.clone());
            // Without states of its own it is on as the theme says, and this is of none of them.
            let plain = ComponentBuilder::button("x").tap(tap()).build();
            assert!(!plain.is_on_with(None), "{action:?}");
            assert!(!plain.is_on_with(Some(0)), "{action:?}");

            assert_eq!(of(tap(), &[true]), (false, vec![true]));
            assert_eq!(of(tap(), &[false]), (true, vec![false]));
            assert_eq!(of(tap(), &[true, false]), (false, vec![true, false]));
            assert_eq!(of(tap(), &[false, true]), (false, vec![false, true]));
            // One it does not have.
            let one = toggle_show(None, vec![face(Condition::Value(true))]);
            let one = ComponentBuilder::button("x").tap(tap()).show(one).build();
            assert!(!one.is_on_with(Some(1)), "{action:?}");
        }
        // One that counts its taps is never painted as on.
        assert_eq!(of(keys_m(), &[true]), (false, vec![false]));
        assert_eq!(of(keys_m(), &[false]), (false, vec![false]));
    }

    #[test]
    fn no_other_panel_action_shows_anything() {
        use crate::testing::launch;
        let shows = [
            toggle_show(None, vec![]),
            toggle_show(None, vec![face(Condition::Value(true))]),
            clock_show(),
            cpu_show(vec![face(Condition::Above(80))]),
        ];
        for action in [
            Action::App(AppAction::Quit),
            Action::App(AppAction::SwitchSidebarSide),
            Action::App(AppAction::Navigate(NavIntent::NextPage)),
            Action::App(AppAction::Navigate(NavIntent::Home)),
            launch("x"),
        ] {
            for show in &shows {
                let button = ComponentBuilder::button("x")
                    .tap(action.clone())
                    .show(show.clone());
                assert_eq!(
                    only(button).unwrap_err(),
                    on_button("x", InvalidCode::ShowOnPanelAction),
                    "{action:?}, {show:?}"
                );
            }
        }
    }

    #[test]
    fn the_lock_shows_no_other_source() {
        use crate::show::{MemoryUnit, Source};
        let memory = |unit| Show {
            source: Source::SystemMemory(unit),
            ..cpu_show(vec![])
        };
        for (action, _) in PANEL_TOGGLES {
            for show in [
                clock_show(),
                cpu_show(vec![]),
                cpu_show(vec![face(Condition::Above(80))]),
                memory(MemoryUnit::Percent),
                memory(MemoryUnit::Gb),
            ] {
                let button = ComponentBuilder::button("x").tap(Action::App(action.clone()));
                assert_eq!(
                    only(button.show(show.clone())).unwrap_err(),
                    on_button("x", InvalidCode::ShowOnPanelAction),
                    "{action:?}, {show:?}"
                );
            }
            // Its own state keeps the rules of any other button that shows it.
            let button = || ComponentBuilder::button("x").tap(Action::App(action.clone()));
            assert_eq!(
                only(button().show(toggle_show(Some(1000), vec![]))).unwrap_err(),
                on_button("x", InvalidCode::RefreshNotForSource)
            );
            let over = toggle_show(None, vec![face(Condition::Above(80))]);
            assert_eq!(
                only(button().show(over)).unwrap_err(),
                on_button(
                    "x",
                    InvalidCode::ConditionNotForSource {
                        condition: "when",
                        source_name: "self.toggle"
                    }
                )
            );
        }
    }

    #[test]
    fn a_state_of_the_lock_has_no_tap() {
        let tapping = |on: bool, tap: Action| Face {
            tap: Some(tap),
            ..face(Condition::Value(on))
        };
        let ends = |action: &AppAction, faces: Vec<Face>| {
            let button = ComponentBuilder::button("x").tap(Action::App(action.clone()));
            only(button.show(toggle_show(None, faces))).unwrap_err()
        };
        for (action, _) in PANEL_TOGGLES {
            for tap in [keys_m(), q_then_m(100)] {
                assert_eq!(
                    ends(&action, vec![tapping(true, tap.clone())]),
                    in_state(1, "x", InvalidCode::TapInPanelToggle)
                );
                // It says which one.
                assert_eq!(
                    ends(
                        &action,
                        vec![face(Condition::Value(true)), tapping(false, tap)]
                    ),
                    in_state(2, "x", InvalidCode::TapInPanelToggle)
                );
            }
            // A panel action is still what is wrong with it first.
            assert_eq!(
                ends(
                    &action,
                    vec![tapping(true, Action::App(AppAction::ToggleLock))]
                ),
                in_state(1, "x", InvalidCode::PanelActionInState)
            );
        }
        // A button that counts its taps sends other keys in each state, as before.
        let counts = toggle_show(None, vec![tapping(true, ctrl(1))]);
        assert!(only(ComponentBuilder::button("x").tap(keys_m()).show(counts)).is_ok());
    }

    #[test]
    fn a_face_in_a_folder_is_checked() {
        let slow = Face {
            tap: Some(q_then_m(3000)),
            ..face(Condition::Above(50))
        };
        let in_folder = |faces: Vec<Face>| {
            TemplateFixture::new()
                .page(vec![open("open_raid", "raid", 0, 0)])
                .folder(
                    "raid",
                    AfterPress::Stay,
                    vec![vec![
                        back("raid_back"),
                        ComponentBuilder::button("x")
                            .at(0, 1)
                            .tap(keys_m())
                            .show(cpu_show(faces))
                            .build(),
                    ]],
                )
                .try_build()
        };
        assert_eq!(
            in_folder(vec![face(Condition::Above(80)), slow]).unwrap_err(),
            in_state(
                2,
                "x",
                InvalidCode::SequenceTooSlow {
                    ms: 3030,
                    max: 3000
                }
            )
        );
        assert!(in_folder(vec![face(Condition::Above(80))]).is_ok());
    }

    /// A template of one page with `button` and the images `a.png` and
    /// `b.png`, or what `build` says of it.
    fn with_images(button: ComponentBuilder) -> Result<Template, TemplateInvalid> {
        TemplateFixture::new()
            .page(vec![button.build()])
            .builder()
            .images(vec![image("a.png"), image("b.png")])
            .build()
    }

    fn in_state(state: usize, id: &str, code: InvalidCode) -> TemplateInvalid {
        TemplateInvalid {
            at: Location::Component(ComponentId::new(id)),
            code: InvalidCode::InState {
                state,
                code: Box::new(code),
            },
        }
    }

    #[test]
    fn each_face_is_checked() {
        let iconic = Face {
            icon: Some(ImageRef(1)),
            ..face(Condition::Above(80))
        };
        let slow = |hold: u64| Face {
            tap: Some(q_then_m(hold)),
            ..face(Condition::Above(50))
        };
        let plain = |faces: Vec<Face>| {
            ComponentBuilder::button("x")
                .tap(keys_m())
                .show(cpu_show(faces))
        };
        // An image the template does not have, in the first face.
        let unknown = Face {
            image: Some(ImageRef(9)),
            ..face(Condition::Above(80))
        };
        let err = with_images(plain(vec![unknown])).unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::Template,
                code: InvalidCode::InState {
                    state: 1,
                    code: Box::new(InvalidCode::UnknownImage(9)),
                },
            }
        );
        // Steps longer than a press, in the second.
        let err = with_images(plain(vec![iconic.clone(), slow(3000)])).unwrap_err();
        assert_eq!(
            err,
            in_state(
                2,
                "x",
                InvalidCode::SequenceTooSlow {
                    ms: 3030,
                    max: 3000
                }
            )
        );
        assert_eq!(
            err.to_string(),
            "`x` takes 3030 ms, more than the 3000 ms a press may take (state 2)"
        );
        assert!(with_images(plain(vec![iconic, slow(2970)])).is_ok());

        // A second text in the sidebar, in a face.
        let in_sidebar = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").tap(keys_m()).build()])
            .sidebar(vec![ComponentBuilder::button("x")
                .tap(keys_m())
                .show(cpu_show(vec![Face {
                    sublabel: Some("Hot".into()),
                    ..face(Condition::Above(80))
                }]))
                .build()])
            .try_build();
        let err = in_sidebar.unwrap_err();
        assert_eq!(
            err,
            in_state(
                1,
                "x",
                InvalidCode::NotAllowedInSidebar { field: "sublabel" }
            )
        );
        assert_eq!(
            err.to_string(),
            "`x` is in the sidebar, which does not allow `sublabel` (state 1)"
        );
    }

    /// A tap of `ctrl` and the key `code`.
    fn ctrl(code: u16) -> Action {
        Action::Keys(
            KeyMacro::new(vec![
                KeyChord::new(vec![ScanCode(29)], ScanCode(code)).unwrap()
            ])
            .unwrap(),
        )
    }

    /// A template whose one button, `b`, declares each of `languages` with
    /// only a label.
    fn declaring(languages: &[&str]) -> Template {
        let button = languages
            .iter()
            .fold(ComponentBuilder::button("b"), |button, language| {
                button.language(language, None, Some(language))
            });
        TemplateFixture::new().page(vec![button.build()]).build()
    }

    #[test]
    fn language_for_follows_windows_order() {
        let tags = |raw: &[&str]| raw.iter().map(|t| tag(t)).collect::<Vec<_>>();
        let es_en = declaring(&["es", "en"]);
        assert_eq!(es_en.text_languages(), [tag("en"), tag("es")].into());
        // Windows in Spanish, then English: Spanish, by its base.
        assert_eq!(
            es_en.language_for(&tags(&["es-ES", "en-US"])),
            Some(tag("es"))
        );
        // The same languages the other way round: English.
        assert_eq!(
            es_en.language_for(&tags(&["en-US", "es-ES"])),
            Some(tag("en"))
        );
        // The exact one before its base.
        let exact = declaring(&["en", "en-US"]);
        assert_eq!(exact.language_for(&tags(&["en-US"])), Some(tag("en-US")));
        assert_eq!(
            declaring(&["en"]).language_for(&tags(&["en-US"])),
            Some(tag("en"))
        );
        // Only the first language of Windows counts: in English with
        // Spanish added second, a template that declares only Spanish stays
        // as written, as Windows shows itself in English.
        assert_eq!(
            declaring(&["es"]).language_for(&tags(&["en-GB", "es-ES"])),
            None
        );
        assert_eq!(es_en.language_for(&tags(&["pt-BR", "es-ES"])), None);
        // A language the template does not declare, nor its base: none.
        assert_eq!(es_en.language_for(&tags(&["pt-BR"])), None);
        assert_eq!(es_en.language_for(&[]), None);
        // A template without languages declares none.
        let none = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("b").build()])
            .build();
        assert!(none.text_languages().is_empty());
        assert_eq!(none.language_for(&tags(&["es-ES"])), None);
    }

    /// `select_all`, in the root, a folder and the sidebar: Ctrl+A,
    /// "Select all", and in Spanish Ctrl+E, "Seleccionar todo".
    fn select_all(id: &str) -> ComponentBuilder {
        ComponentBuilder::button(id)
            .tap(ctrl(30))
            .label("Select all")
            .language("es", Some(ctrl(18)), Some("Seleccionar todo"))
    }

    #[test]
    fn in_language_changes_keys_and_label() {
        let template = TemplateFixture::new()
            .page(vec![select_all("a").build(), back_at("b").at(0, 1).build()])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![back("raid_back"), select_all("c").at(0, 1).build()]],
            )
            .sidebar(vec![
                ComponentBuilder::button("open").tap(open_raid()).build(),
                select_all("d").at(1, 0).build(),
            ])
            .build();
        let spanish = template.in_language(Some(&tag("es")), Some(&tag("es")));
        for id in ["a", "c", "d"] {
            let before = template.find_component(&ComponentId::new(id)).unwrap();
            let after = spanish.find_component(&ComponentId::new(id)).unwrap();
            assert_eq!(after.action, Some(ctrl(18)), "{id}");
            assert_eq!(
                after.visual.label.as_deref(),
                Some("Seleccionar todo"),
                "{id}"
            );
            // The rest is the button's, its languages too.
            assert_eq!(after.languages, before.languages, "{id}");
            assert_eq!(after.position, before.position, "{id}");
        }
        // A language no button declares, or none, changes nothing.
        assert_eq!(
            template.in_language(Some(&tag("fr")), Some(&tag("fr"))),
            template
        );
        assert_eq!(template.in_language(None, None), template);
        // The rest of the template stays.
        assert_eq!(spanish.home(), template.home());
        assert_eq!(spanish.folders().len(), 1);
    }

    /// A button that goes back, `id`, at row 0 and column 0.
    fn back_at(id: &str) -> ComponentBuilder {
        ComponentBuilder::button(id).tap(Action::App(AppAction::Navigate(NavIntent::Back)))
    }

    #[test]
    fn a_language_entry_keeps_what_it_does_not_say() {
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("label_only")
                    .tap(ctrl(30))
                    .label("Select all")
                    .long_press(keys_m())
                    .language("fr", None, Some("Tout sélectionner"))
                    .build(),
                ComponentBuilder::button("keys_only")
                    .at(0, 1)
                    .tap(ctrl(33))
                    .label("Find")
                    .language("fr", Some(ctrl(16)), None)
                    .build(),
            ])
            .build();
        let french = template.in_language(Some(&tag("fr")), Some(&tag("fr")));
        let label_only = french
            .find_component(&ComponentId::new("label_only"))
            .unwrap();
        assert_eq!(label_only.action, Some(ctrl(30)));
        assert_eq!(label_only.long_press, Some(keys_m()));
        assert_eq!(
            label_only.visual.label.as_deref(),
            Some("Tout sélectionner")
        );
        let keys_only = french
            .find_component(&ComponentId::new("keys_only"))
            .unwrap();
        assert_eq!(keys_only.action, Some(ctrl(16)));
        assert_eq!(keys_only.visual.label.as_deref(), Some("Find"));
    }

    /// `run` with `action` on `gesture` in Spanish, over the M of its tap, its
    /// long press and its double tap; a repeat goes on a tap of its own.
    fn in_spanish(gesture: Gesture, action: Action) -> Result<Template, TemplateInvalid> {
        let run = ComponentBuilder::button("run").tap(keys_m());
        let run = match gesture {
            Gesture::LongPress => run.long_press(keys_m()).language_long_press("es", action),
            Gesture::DoubleTap => run.double_tap(keys_m()).language_double_tap("es", action),
            Gesture::Tap | Gesture::Down => run.language("es", Some(action), None),
        };
        TemplateFixture::new().page(vec![run.build()]).try_build()
    }

    #[test]
    fn a_running_action_changes_by_language() {
        let running = [
            (hold_of(&[17]), hold_of(&[18])),
            (
                loop_of(vec![key_step(33, 0)], 100),
                loop_of(vec![key_step(34, 0)], 100),
            ),
            (
                repeat_of(100),
                Action::Repeat(crate::action::RepeatAction {
                    keys: KeyMacro::new(vec![KeyChord::single(ScanCode(16))]).unwrap(),
                    every: std::time::Duration::from_millis(100),
                }),
            ),
        ];
        for (own, spanish) in running {
            let template = TemplateFixture::new()
                .page(vec![ComponentBuilder::button("run")
                    .tap(own.clone())
                    .label("Run")
                    .language("es", Some(spanish.clone()), Some("Correr"))
                    .build()])
                .try_build()
                .unwrap_or_else(|e| panic!("{own:?}: {e}"));
            let es = tag("es");
            let run = |texts: Option<&LanguageTag>, keys: Option<&LanguageTag>| {
                let run = template
                    .in_language(texts, keys)
                    .find_component(&ComponentId::new("run"))
                    .unwrap()
                    .clone();
                (run.action.unwrap(), run.visual.label.unwrap())
            };
            assert_eq!(run(None, None), (own.clone(), "Run".into()));
            assert_eq!(run(None, Some(&es)), (spanish.clone(), "Run".into()));
            assert_eq!(run(Some(&es), None), (own, "Correr".into()));
            assert_eq!(run(Some(&es), Some(&es)), (spanish, "Correr".into()));
        }
    }

    /// `b` sends A, C on a long press and D on a double tap; in Spanish it
    /// sends another key on each, in German only on the long press, and in
    /// French it only says another label.
    fn every_gesture() -> Template {
        TemplateFixture::new()
            .page(vec![ComponentBuilder::button("b")
                .tap(ctrl(30))
                .long_press(ctrl(46))
                .double_tap(ctrl(32))
                .label("Edit")
                .language("es", Some(ctrl(18)), Some("Editar"))
                .language_long_press("es", ctrl(19))
                .language_double_tap("es", ctrl(20))
                .language_long_press("de", ctrl(21))
                .language("fr", None, Some("Modifier"))
                .build()])
            .build()
    }

    #[test]
    fn every_gesture_takes_the_keys_of_the_language_of_the_keys() {
        let template = every_gesture();
        let seen = |texts: Option<&str>, keys: Option<&str>| {
            let b = template
                .in_language(texts.map(tag).as_ref(), keys.map(tag).as_ref())
                .find_component(&ComponentId::new("b"))
                .unwrap()
                .clone();
            (
                b.visual.label.unwrap(),
                b.action.unwrap(),
                b.long_press.unwrap(),
                b.double_tap.unwrap(),
            )
        };
        let own = (ctrl(30), ctrl(46), ctrl(32));
        let spanish = (ctrl(18), ctrl(19), ctrl(20));
        for (texts, keys, label, (tap, long, double)) in [
            (None, None, "Edit", own.clone()),
            (Some("es"), None, "Editar", own.clone()),
            (None, Some("es"), "Edit", spanish.clone()),
            (Some("es"), Some("es"), "Editar", spanish.clone()),
            (Some("fr"), Some("es"), "Modifier", spanish),
            // What German does not say is the button's own.
            (
                Some("es"),
                Some("de"),
                "Editar",
                (ctrl(30), ctrl(21), ctrl(32)),
            ),
            (Some("es"), Some("fr"), "Editar", own),
        ] {
            assert_eq!(
                seen(texts, keys),
                (label.to_string(), tap, long, double),
                "texts {texts:?}, keys {keys:?}"
            );
        }
    }

    #[test]
    fn a_language_of_any_gesture_is_one_of_the_keys() {
        let template = every_gesture();
        assert_eq!(template.key_languages(), [tag("de"), tag("es")].into());
        assert_eq!(template.text_languages(), [tag("es"), tag("fr")].into());
        assert_eq!(
            template.keys_language_for(Some(&tag("de-DE"))),
            Some(tag("de"))
        );
        let double = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("b")
                .tap(keys_m())
                .double_tap(keys_m())
                .language_double_tap("pl", ctrl(18))
                .build()])
            .build();
        assert_eq!(double.key_languages(), [tag("pl")].into());
        assert!(double.text_languages().is_empty());
    }

    /// The tap `b` has, of A and in each of `languages` of B, for who has
    /// `first` as the first language of Windows.
    fn tap_for(english: bool, languages: &[&str], first: &str) -> Action {
        let b = languages.iter().fold(
            ComponentBuilder::button("b").tap(keys_m()),
            |button, language| button.language(language, Some(ctrl(48)), Some("x")),
        );
        let template = based(english, vec![b.build()]);
        let keys = template.keys_language_for(Some(&tag(first)));
        let shown = template.in_language(None, keys.as_ref());
        let b = shown.find_component(&ComponentId::new("b")).unwrap();
        b.action.clone().unwrap()
    }

    #[test]
    fn the_keys_of_a_template_in_english_follow_the_one_rule() {
        for (first, languages, other) in [
            ("es-ES", &["es"][..], true),
            ("es", &["es"], true),
            // Another one of the same language, as for the texts.
            ("pt-PT", &["pt-BR"], true),
            ("en-US", &["es"], false),
            ("fr-FR", &["es"], false),
            // Another script is another writing.
            ("zh-TW", &["zh-Hans"], false),
            ("zh-CN", &["zh-Hans"], true),
        ] {
            let expected = if other { ctrl(48) } else { keys_m() };
            assert_eq!(
                tap_for(true, languages, first),
                expected,
                "{first} of {languages:?}"
            );
        }
    }

    #[test]
    fn the_keys_of_a_template_as_before_need_the_exact_language_or_its_base() {
        assert_eq!(tap_for(false, &["es"], "es-ES"), ctrl(48));
        assert_eq!(tap_for(false, &["pt-BR"], "pt-BR"), ctrl(48));
        assert_eq!(tap_for(false, &["pt-BR"], "pt-PT"), keys_m());
        assert_eq!(tap_for(false, &["es"], "en-US"), keys_m());
    }

    #[test]
    fn each_gesture_of_a_language_keeps_the_limits_of_a_button() {
        use crate::step::Sequence;
        let at_run = || Location::Component(ComponentId::new("run"));
        let slow = || vec![key_step(16, 3000), key_step(50, 0)];
        let too_slow = || InvalidCode::SequenceTooSlow {
            ms: 3030,
            max: 3000,
        };
        for gesture in Gesture::ALL {
            for (action, at, code) in [
                (
                    Action::Sequence(Sequence::new(slow()).unwrap()),
                    at_run(),
                    too_slow(),
                ),
                (loop_of(slow(), 5000), at_run(), too_slow()),
                (
                    loop_of(vec![key_step(17, 0)], 9),
                    at_run(),
                    InvalidCode::EveryTooShort { ms: 9 },
                ),
                (
                    hold_of(&[17, 30]),
                    at_run(),
                    InvalidCode::HoldNeedsOneChord { field: "hold" },
                ),
                (
                    open_folder("nada"),
                    Location::Template,
                    InvalidCode::InvalidFolderReference(FolderId::new("nada").unwrap()),
                ),
            ] {
                assert_eq!(
                    in_spanish(gesture, action.clone()).err(),
                    Some(in_language("es", at, code)),
                    "{gesture} {action:?}"
                );
            }
            // Within them, it loads: 2970 and 30 are the 3000 of a press.
            let just = vec![key_step(16, 2970), key_step(50, 0)];
            for action in [
                Action::Sequence(Sequence::new(just.clone()).unwrap()),
                loop_of(just, 10),
                hold_of(&[17]),
            ] {
                let built = in_spanish(gesture, action.clone());
                assert!(built.is_ok(), "{gesture} {action:?}: {built:?}");
            }
        }
        // A repeat goes only on a tap.
        assert_eq!(
            in_spanish(Gesture::Tap, repeat_of(9)).err(),
            Some(in_language(
                "es",
                at_run(),
                InvalidCode::EveryTooShort { ms: 9 }
            ))
        );
        assert!(in_spanish(Gesture::Tap, repeat_of(10)).is_ok());
    }

    fn display(raw: &str) -> DisplayName {
        DisplayName::new(raw).unwrap()
    }

    /// Display names by language, from `(language, name)` pairs.
    fn names(entries: &[(&str, &str)]) -> BTreeMap<LanguageTag, DisplayName> {
        entries
            .iter()
            .map(|(language, name)| (tag(language), display(name)))
            .collect()
    }

    /// A page `id` with one button, `button`, that sends `m`.
    fn page_of(id: &str, button: &str) -> Page {
        Page::new(
            PageId::declared(id).unwrap(),
            vec![ComponentBuilder::button(button).tap(keys_m()).build()],
        )
        .unwrap()
    }

    /// A page `id` of a folder whose one button, `raid_back`, goes back.
    fn back_page(id: &str) -> Page {
        Page::new(
            PageId::declared(id).unwrap(),
            vec![ComponentBuilder::button("raid_back")
                .tap(Action::App(AppAction::Navigate(NavIntent::Back)))
                .build()],
        )
        .unwrap()
    }

    /// A template whose one root button, `open`, opens `raid`.
    fn raid_template(raid: Folder) -> Template {
        TemplateFixture::new()
            .page(vec![ComponentBuilder::button("open")
                .tap(open_raid())
                .build()])
            .builder()
            .folders(vec![raid])
            .build()
            .unwrap()
    }

    /// The display name of `name`, as text.
    fn shown_name(name: Option<&DisplayName>) -> Option<&str> {
        name.map(DisplayName::as_str)
    }

    #[test]
    fn a_page_name_changes_by_language() {
        let spells = page_of("spells", "a")
            .with_name(Some(display("Spells")))
            .with_names(names(&[("es", "Hechizos"), ("fr", "Sorts")]));
        let template = TemplateFixture::new()
            .builder()
            .pages(vec![spells, page_of("travel", "b")])
            .build()
            .unwrap();
        let spanish = template.in_language(Some(&tag("es")), Some(&tag("es")));
        assert_eq!(shown_name(spanish.pages()[0].name()), Some("Hechizos"));
        assert_eq!(
            shown_name(
                template
                    .in_language(Some(&tag("fr")), Some(&tag("fr")))
                    .pages()[0]
                    .name()
            ),
            Some("Sorts")
        );
        // The rest of the page stays, its names too.
        assert_eq!(spanish.pages()[0].names(), template.pages()[0].names());
        assert_eq!(
            spanish.pages()[0].components(),
            template.pages()[0].components()
        );
        // A page that does not name itself in that language keeps its own.
        assert_eq!(spanish.pages()[1], template.pages()[1]);
        // A language the page does not declare, or none, changes nothing.
        assert_eq!(
            template.in_language(Some(&tag("de")), Some(&tag("de"))),
            template
        );
        assert_eq!(template.in_language(None, None), template);
    }

    #[test]
    fn a_folder_name_changes_by_language() {
        let template = raid_template(
            Folder::new(
                FolderId::new("raid").unwrap(),
                AfterPress::Close,
                vec![back_page("boss").with_names(names(&[("es", "Jefe")]))],
            )
            .unwrap()
            .with_name(Some(display("Raid")))
            .with_names(names(&[("es", "Banda")])),
        );
        let spanish = template.in_language(Some(&tag("es")), Some(&tag("es")));
        let folder = &spanish.folders()[0];
        assert_eq!(shown_name(folder.name()), Some("Banda"));
        assert_eq!(shown_name(folder.pages()[0].name()), Some("Jefe"));
        // The rest of the folder stays, its names too.
        assert_eq!(folder.names(), template.folders()[0].names());
        assert_eq!(folder.after_press(), AfterPress::Close);
        assert_eq!(folder.id(), template.folders()[0].id());
        // In a language it does not declare, its own name.
        let english = template.in_language(Some(&tag("en")), Some(&tag("en")));
        assert_eq!(shown_name(english.folders()[0].name()), Some("Raid"));
        assert_eq!(shown_name(english.folders()[0].pages()[0].name()), None);
    }

    #[test]
    fn a_page_without_a_name_takes_one_by_language() {
        let unnamed = page_of("edit", "a").with_names(names(&[("es", "Edición")]));
        let template = TemplateFixture::new()
            .builder()
            .pages(vec![unnamed])
            .build()
            .unwrap();
        assert_eq!(shown_name(template.pages()[0].name()), None);
        let spanish = template.in_language(Some(&tag("es")), Some(&tag("es")));
        assert_eq!(shown_name(spanish.pages()[0].name()), Some("Edición"));
        // Without the language, still none.
        let english = template.in_language(Some(&tag("en")), Some(&tag("en")));
        assert_eq!(shown_name(english.pages()[0].name()), None);
    }

    #[test]
    fn a_name_counts_as_a_declared_language() {
        let preferred = [tag("es-ES"), tag("en-US")];
        // Its only `es` is in the name of a page.
        let page_only = TemplateFixture::new()
            .builder()
            .pages(vec![
                page_of("main", "a"),
                page_of("edit", "b").with_names(names(&[("es", "Edición")])),
            ])
            .build()
            .unwrap();
        assert_eq!(page_only.text_languages(), [tag("es")].into());
        assert_eq!(page_only.language_for(&preferred), Some(tag("es")));
        // Its only `fr` is in the name of a folder, and its only `de` in
        // the name of one of its pages.
        let folder_only = raid_template(
            Folder::new(
                FolderId::new("raid").unwrap(),
                AfterPress::Close,
                vec![back_page("boss").with_names(names(&[("de", "Boss")]))],
            )
            .unwrap()
            .with_names(names(&[("fr", "Raid")])),
        );
        assert_eq!(folder_only.text_languages(), [tag("de"), tag("fr")].into());
        assert_eq!(folder_only.language_for(&[tag("fr-FR")]), Some(tag("fr")));
        assert_eq!(folder_only.language_for(&[tag("de-AT")]), Some(tag("de")));
    }

    fn tags(raw: &[&str]) -> Vec<LanguageTag> {
        raw.iter().map(|raw| tag(raw)).collect()
    }

    /// A button `id` that sends `m`, says `label` and `sublabel`, and says
    /// each of `texts`, `(language, label, sublabel)`, in its language.
    fn saying(
        (id, col): (&str, u16),
        (label, sublabel): (&str, Option<&str>),
        texts: &[(&str, Option<&str>, Option<&str>)],
    ) -> Component {
        let mut button = ComponentBuilder::button(id)
            .at(0, col)
            .tap(keys_m())
            .label(label)
            .build();
        button.visual.sublabel = sublabel.map(str::to_string);
        for (language, label, sublabel) in texts {
            button.languages.insert(
                tag(language),
                LanguageEntry {
                    label: label.map(str::to_string),
                    sublabel: sublabel.map(str::to_string),
                    ..LanguageEntry::default()
                },
            );
        }
        button
    }

    /// `buttons` on one page of a template whose own texts are in English,
    /// or in a language nobody says.
    fn based(english: bool, buttons: Vec<Component>) -> Template {
        TemplateFixture::new()
            .page(buttons)
            .builder()
            .english_base(english)
            .build()
            .unwrap()
    }

    /// One button for each of `languages`, on a template in English.
    fn english_with(languages: &[&str]) -> Template {
        let texts: Vec<_> = languages
            .iter()
            .map(|language| (*language, Some("x"), None))
            .collect();
        based(true, vec![saying(("b", 0), ("Jump", None), &texts)])
    }

    /// The label of the button `id` for who prefers `preferred`.
    fn read_by(template: &Template, preferred: &[&str], id: &str) -> Option<String> {
        template
            .in_language(template.language_for(&tags(preferred)).as_ref(), None)
            .find_component(&ComponentId::new(id))
            .and_then(|button| button.visual.label.clone())
    }

    #[test]
    fn a_template_says_whether_its_own_texts_are_in_english() {
        let button = || vec![saying(("b", 0), ("Jump", None), &[])];
        assert!(based(true, button()).english_base());
        assert!(!based(false, button()).english_base());
        // It does not say so unless it is told.
        assert!(!TemplateFixture::new().page(button()).build().english_base());
        // What is shown of it is as the template.
        let template = based(true, button());
        assert!(template
            .in_language(Some(&tag("es")), Some(&tag("es")))
            .english_base());
        assert!(template.in_language(None, None).english_base());
    }

    #[test]
    fn a_language_that_only_changes_keys_has_no_texts() {
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("find")
                    .tap(keys_m())
                    .label("Find")
                    .language("de", Some(ctrl(18)), None)
                    .language("es", Some(ctrl(18)), Some("Buscar"))
                    .language("fr", None, Some("Chercher"))
                    // It says nothing at all.
                    .language("it", None, None)
                    .build(),
                saying(("save", 1), ("Save", None), &[("pl", None, Some("Ctrl"))]),
            ])
            .build();
        assert_eq!(
            template.text_languages(),
            [tag("es"), tag("fr"), tag("pl")].into()
        );
        assert_eq!(template.key_languages(), [tag("de"), tag("es")].into());
        // So it does not decide the texts.
        assert_eq!(template.language_for(&tags(&["de-DE"])), None);
        assert_eq!(template.language_for(&tags(&["es-ES"])), Some(tag("es")));
    }

    /// Its own texts may be in Spanish: English is a language as any other.
    #[test]
    fn english_can_be_missing_from_a_template_that_does_not_say_its_language() {
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("jump")
                    .tap(keys_m())
                    .label("Saltar")
                    .language("en", None, Some("Jump"))
                    .language("fr", None, Some("Sauter"))
                    .build(),
                saying(
                    ("find", 1),
                    ("Buscar", None),
                    &[("fr", Some("Chercher"), None)],
                ),
            ])
            .build();
        assert_eq!(
            template.missing_texts(),
            [(tag("en"), 1), (tag("fr"), 0)].into()
        );
    }

    /// As before a template could say its own language: one, for all of it.
    #[test]
    fn a_template_that_does_not_say_its_language_takes_one_for_its_texts_and_its_keys() {
        // (what `es` changes, what `es-ES` changes, the label and the keys)
        let (label, keys) = ((None, Some("Buscar")), (Some(ctrl(48)), None));
        for (es, es_es, shown) in [
            (label.clone(), keys.clone(), ("Find", ctrl(48))),
            (keys.clone(), label.clone(), ("Buscar", ctrl(33))),
            // One that says nothing is one it declares, all the same.
            (label.clone(), (None, None), ("Find", ctrl(33))),
            (
                (Some(ctrl(48)), Some("Buscar")),
                (None, None),
                ("Find", ctrl(33)),
            ),
        ] {
            let find = ComponentBuilder::button("find").tap(ctrl(33)).label("Find");
            let find = find.language("es", es.0, es.1);
            let find = find.language("es-ES", es_es.0, es_es.1).build();
            let template = TemplateFixture::new().page(vec![find]).build();
            let system = tags(&["es-ES"]);
            let texts = template.language_for(&system);
            let keys = template.keys_language_for(system.first());
            let template = template.in_language(texts.as_ref(), keys.as_ref());
            let find = &template.pages()[0].components()[0];
            assert_eq!(find.visual.label.as_deref(), Some(shown.0));
            assert_eq!(find.action, Some(shown.1));
        }
    }

    #[test]
    fn every_text_counts_for_the_languages_of_the_texts() {
        let of_a_face = |entry: FaceEntry| {
            let mut hot = face(Condition::Above(80));
            hot.languages.insert(tag("ru"), entry);
            TemplateFixture::new()
                .page(vec![ComponentBuilder::button("cpu")
                    .tap(keys_m())
                    .show(cpu_show(vec![hot]))
                    .build()])
                .build()
        };
        for entry in [says(Some("Жарко"), None), says(None, Some("Жарко"))] {
            let template = of_a_face(entry);
            assert_eq!(template.text_languages(), [tag("ru")].into());
            assert!(template.key_languages().is_empty());
        }
        let in_the_sidebar = TemplateFixture::new()
            .page(vec![saying(("a", 0), ("A", None), &[])])
            .sidebar(vec![saying(
                ("b", 0),
                ("B", None),
                &[("ko", Some("나"), None)],
            )])
            .build();
        assert_eq!(in_the_sidebar.text_languages(), [tag("ko")].into());
    }

    #[test]
    fn a_template_in_english_takes_the_first_language_it_has() {
        for (preferred, languages, expected) in [
            // English counts as declared, though no text says it.
            (&["en-US", "es-ES"][..], &["es"][..], "en"),
            (&["es-ES", "en-US"], &["es"], "es"),
            (&["ca-ES", "es-ES"], &["es"], "es"),
            // The language chosen goes first, and Windows' after it.
            (&["fr", "es-ES"], &["es"], "es"),
            (&["fr", "es-ES"], &["es", "fr"], "fr"),
            // English is asked for before Spanish.
            (&["fr", "en-US", "es-ES"], &["es"], "en"),
            // Another variant of the same language, and never another script.
            (&["pt-PT"], &["pt-BR"], "pt-BR"),
            (&["zh-TW", "es-ES"], &["es", "zh-Hans"], "es"),
            (&["en-GB"], &["en-GB", "es"], "en-GB"),
            // None of them: the English it is written in.
            (&["ja"], &["es", "fr"], "en"),
            (&[], &["es"], "en"),
        ] {
            let template = english_with(languages);
            assert_eq!(
                template.spoken_language(&tags(preferred)),
                Some(tag(expected)),
                "{preferred:?} of en and {languages:?}"
            );
            let shown = if languages.contains(&expected) {
                "x"
            } else {
                "Jump"
            };
            assert_eq!(
                read_by(&template, preferred, "b").as_deref(),
                Some(shown),
                "{preferred:?} of en and {languages:?}"
            );
        }
    }

    /// The rule of the templates written before a text could have its
    /// languages beside it: their own texts may be in Spanish.
    #[test]
    fn a_template_that_does_not_say_its_language_keeps_its_rule() {
        let spanish = based(
            false,
            vec![saying(
                ("b", 0),
                ("Saltar", None),
                &[("en", Some("Jump"), None)],
            )],
        );
        for (preferred, expected, label) in [
            (&["es-ES", "en-US"][..], None, "Saltar"),
            (&["en-US", "es-ES"], Some("en"), "Jump"),
            (&["en"], Some("en"), "Jump"),
            (&["fr", "en-US"], None, "Saltar"),
            (&[], None, "Saltar"),
        ] {
            assert_eq!(
                spanish.language_for(&tags(preferred)),
                expected.map(tag),
                "{preferred:?}"
            );
            // Written as it is, nobody knows in which language it is.
            assert_eq!(
                spanish.spoken_language(&tags(preferred)),
                expected.map(tag),
                "{preferred:?}"
            );
            assert_eq!(
                read_by(&spanish, preferred, "b").as_deref(),
                Some(label),
                "{preferred:?}"
            );
        }
        // Only the exact one or its base, never another variant.
        let brazilian = based(
            false,
            vec![saying(
                ("b", 0),
                ("Jump", None),
                &[("pt-BR", Some("Pular"), None)],
            )],
        );
        assert_eq!(brazilian.language_for(&tags(&["pt-PT"])), None);
        assert_eq!(brazilian.spoken_language(&tags(&["pt-PT"])), None);
        assert_eq!(
            brazilian.language_for(&tags(&["pt-BR"])),
            Some(tag("pt-BR"))
        );
        // One with no languages at all.
        let plain = based(false, vec![saying(("b", 0), ("Jump", None), &[])]);
        assert_eq!(plain.spoken_language(&tags(&["en-US"])), None);
    }

    #[test]
    fn a_text_without_the_language_of_the_template_is_in_english() {
        let template = based(
            true,
            vec![
                saying(
                    ("jump", 0),
                    ("Jump", Some("Space")),
                    &[
                        ("es", Some("Saltar"), None),
                        ("fr", Some("Sauter"), Some("Espace")),
                    ],
                ),
                saying(("run", 1), ("Run", None), &[("es", Some("Correr"), None)]),
                saying(("name", 2), ("Stormwind", None), &[]),
            ],
        );
        // French on Windows in Spanish: never a Spanish text among the French.
        let read = |id| read_by(&template, &["fr", "es-ES"], id);
        assert_eq!(read("jump").as_deref(), Some("Sauter"));
        assert_eq!(read("run").as_deref(), Some("Run"));
        assert_eq!(read("name").as_deref(), Some("Stormwind"));
        // `Space` has French and not Spanish; the loose text counts for none.
        assert_eq!(
            template.missing_texts(),
            [(tag("en"), 0), (tag("es"), 1), (tag("fr"), 1)].into()
        );
    }

    #[test]
    fn every_kind_of_text_is_counted_when_it_is_missing() {
        let mut hot = face(Condition::Above(80));
        hot.label = Some("Hot".into());
        hot.sublabel = Some("Now".into());
        hot.languages
            .insert(tag("es"), says(Some("Caliente"), Some("Ahora")));
        let mut cpu = saying(
            ("cpu", 0),
            ("CPU", Some("Load")),
            &[("es", Some("Procesador"), Some("Carga"))],
        );
        cpu.show = Some(cpu_show(vec![hot]));
        // Keys are not a text.
        cpu.languages.insert(
            tag("de"),
            LanguageEntry {
                action: Some(ctrl(18)),
                ..LanguageEntry::default()
            },
        );
        let raid = Folder::new(
            FolderId::new("raid").unwrap(),
            AfterPress::Close,
            vec![back_page("boss")
                .with_name(Some(display("Boss")))
                .with_names(names(&[("es", "Jefe")]))],
        )
        .unwrap()
        .with_name(Some(display("Raid")))
        .with_names(names(&[("es", "Banda")]));
        let page = Page::new(
            PageId::declared("main").unwrap(),
            vec![
                cpu,
                ComponentBuilder::button("open")
                    .at(0, 1)
                    .tap(open_raid())
                    .build(),
            ],
        )
        .unwrap()
        .with_name(Some(display("Main")))
        .with_names(names(&[("es", "Principal"), ("fr", "Accueil")]));
        let sidebar = Sidebar {
            default_side: SidebarSide::Right,
            components: vec![saying(
                ("lock", 0),
                ("Lock", None),
                &[("es", Some("Bloquear"), None)],
            )],
        };
        let of = |english| {
            TemplateFixture::new()
                .builder()
                .pages(vec![page.clone()])
                .folders(vec![raid.clone()])
                .sidebar(sidebar.clone())
                .english_base(english)
                .build()
                .unwrap()
                .missing_texts()
        };
        // Eight texts: two of the button, two of its face, three names and
        // the one of the sidebar. French has only the name of the page.
        assert_eq!(
            of(true),
            [(tag("en"), 0), (tag("es"), 0), (tag("fr"), 7)].into()
        );
        // The same when the template does not say that its own are English.
        assert_eq!(of(false), [(tag("es"), 0), (tag("fr"), 7)].into());
    }

    #[test]
    fn a_template_with_no_translated_text_lacks_none() {
        let plain = based(false, vec![saying(("b", 0), ("Jump", None), &[])]);
        assert!(plain.missing_texts().is_empty());
        assert!(plain.text_languages().is_empty());
        assert!(plain.key_languages().is_empty());
    }

    #[test]
    fn a_face_says_its_sublabel_in_its_language() {
        let mut hot = face(Condition::Above(80));
        hot.label = Some("Hot".into());
        hot.sublabel = Some("Now {value}".into());
        hot.languages
            .insert(tag("es"), says(None, Some("Ahora {value}")));
        hot.languages.insert(tag("fr"), says(Some("Chaud"), None));
        let mut cpu = saying(
            ("cpu", 0),
            ("CPU", Some("Load")),
            &[("es", Some("Procesador"), Some("Carga"))],
        );
        cpu.show = Some(cpu_show(vec![hot]));
        let template = based(true, vec![cpu]);
        let shown = |language: &str| {
            let button = template
                .in_language(Some(&tag(language)), Some(&tag(language)))
                .find_component(&ComponentId::new("cpu"))
                .unwrap()
                .faced(Some(&Reading::Percent(90)));
            (button.visual.label, button.visual.sublabel)
        };
        let text = |raw: &str| Some(raw.to_string());
        // What the face does not say in a language is the face's own.
        assert_eq!(shown("es"), (text("Hot"), text("Ahora 90")));
        assert_eq!(shown("fr"), (text("Chaud"), text("Now 90")));
        assert_eq!(shown("en"), (text("Hot"), text("Now 90")));
    }

    #[test]
    fn a_number_is_written_as_the_language_of_the_template_writes_it() {
        let mut memory = saying(
            ("memory", 0),
            ("{value} GB", Some("{value}")),
            &[("es", Some("{value} GB en uso"), None)],
        );
        memory.show = Some(Show {
            source: crate::show::Source::SystemMemory(crate::show::MemoryUnit::Gb),
            every_ms: None,
            faces: Vec::new(),
            decimal_mark: '.',
        });
        let mut clock = saying(("clock", 1), ("{value}", None), &[("es", None, None)]);
        clock.show = Some(Show {
            source: crate::show::Source::Clock(
                crate::show::ClockFormat::parse("dd.MM.yyyy HH:mm").unwrap(),
            ),
            every_ms: None,
            faces: Vec::new(),
            decimal_mark: '.',
        });
        let template = based(true, vec![memory, clock]);
        let shown = |language: &str, id: &str, reading: Reading| {
            let button = template
                .in_language(Some(&tag(language)), Some(&tag(language)))
                .find_component(&ComponentId::new(id))
                .unwrap()
                .faced(Some(&reading));
            (button.visual.label, button.visual.sublabel)
        };
        let gb = || Reading::Gigabytes { tenths: 240 };
        let text = |raw: &str| Some(raw.to_string());
        assert_eq!(
            shown("es", "memory", gb()),
            (text("24,0 GB en uso"), text("24,0"))
        );
        assert_eq!(shown("en", "memory", gb()), (text("24.0 GB"), text("24.0")));
        // A date is as the template writes it, in any language.
        let time = || {
            Reading::Time(crate::show::LocalTime {
                year: 2026,
                month: 7,
                day: 5,
                hour: 13,
                minute: 5,
                second: 9,
            })
        };
        assert_eq!(shown("es", "clock", time()).0, text("05.07.2026 13:05"));
        assert_eq!(shown("en", "clock", time()).0, text("05.07.2026 13:05"));
    }

    /// `code`, found in the template as it is in `language`.
    fn in_language(language: &str, at: Location, code: InvalidCode) -> TemplateInvalid {
        TemplateInvalid {
            at,
            code: InvalidCode::InLanguage {
                language: language.into(),
                code: Box::new(code),
            },
        }
    }

    /// A tap that opens the folder `folder`.
    fn open_folder(folder: &str) -> Action {
        Action::App(AppAction::Navigate(NavIntent::OpenFolder(
            FolderId::new(folder).unwrap(),
        )))
    }

    #[test]
    fn each_language_is_checked() {
        let err = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("b")
                .tap(keys_m())
                .language("es", Some(open_folder("nada")), Some("Nada"))
                .build()])
            .try_build()
            .unwrap_err();
        assert_eq!(
            err,
            in_language(
                "es",
                Location::Template,
                InvalidCode::InvalidFolderReference(FolderId::new("nada").unwrap()),
            )
        );
        assert_eq!(
            err.to_string(),
            "invalid folder reference: nada (language `es`)"
        );

        // Each language in its order: `de` before `es`.
        let both = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("b")
                .tap(keys_m())
                .language("es", Some(open_folder("nada")), None)
                .language("de", Some(open_folder("nichts")), None)
                .build()])
            .try_build();
        assert_eq!(
            both.unwrap_err().to_string(),
            "invalid folder reference: nichts (language `de`)"
        );

        // A language that changes only the label, or a tap that is fine in
        // it, loads.
        let fine = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("b")
                    .tap(keys_m())
                    .language("es", Some(open_folder("raid")), None)
                    .language("fr", None, Some("Carte"))
                    .build(),
                open("raid_open", "raid", 0, 1),
            ])
            .folder("raid", AfterPress::Close, vec![vec![back("raid_back")]])
            .try_build();
        assert!(fine.is_ok(), "{fine:?}");
    }

    #[test]
    fn a_language_entry_takes_steps() {
        use crate::step::Sequence;
        let steps = |hold: u64| {
            Action::Sequence(Sequence::new(vec![key_step(16, hold), key_step(50, 0)]).unwrap())
        };
        let template = |hold: u64| {
            TemplateFixture::new()
                .page(vec![ComponentBuilder::button("b")
                    .tap(keys_m())
                    .label("Map")
                    .language("es", Some(steps(hold)), None)
                    .build()])
                .try_build()
        };
        let template_ok = template(100).unwrap();
        let spanish = template_ok.in_language(Some(&tag("es")), Some(&tag("es")));
        let b = spanish.find_component(&ComponentId::new("b")).unwrap();
        assert_eq!(b.action, Some(steps(100)));
        assert_eq!(b.visual.label.as_deref(), Some("Map"));
        // Its steps take no more than a press may, in its language: Q held
        // 3000 ms, a gap of 30 ms, then M.
        let err = template(3000).unwrap_err();
        assert_eq!(
            err,
            in_language(
                "es",
                Location::Component(ComponentId::new("b")),
                InvalidCode::SequenceTooSlow {
                    ms: 3030,
                    max: 3000
                },
            )
        );
        assert_eq!(
            err.to_string(),
            "`b` takes 3030 ms, more than the 3000 ms a press may take (language `es`)"
        );
    }

    #[test]
    fn a_language_check_comes_last() {
        let nowhere = || {
            ComponentBuilder::button("nowhere")
                .at(0, 1)
                .tap(keys_m())
                .language("es", Some(open_folder("nada")), None)
                .build()
        };
        // The last check of the shows, then a language.
        let shows = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("clock")
                    .no_tap()
                    .show(clock_show())
                    .language("es", Some(ctrl(18)), None)
                    .build(),
                nowhere(),
            ])
            .try_build();
        assert_eq!(
            shows,
            Err(TemplateInvalid {
                at: Location::Component(ComponentId::new("clock")),
                code: InvalidCode::LanguageAddsATap {
                    language: "es".into()
                },
            })
        );
        // The first check of every template, then a language.
        let twice = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("nowhere").build(), nowhere()])
            .try_build();
        assert_eq!(
            twice,
            Err(InvalidCode::DuplicateComponentId("nowhere".into()).into())
        );
    }

    #[test]
    fn a_language_cannot_take_a_folder_way_out() {
        let template = |entry: Option<Action>| {
            TemplateFixture::new()
                .page(vec![open("open", "raid", 0, 0)])
                .folder(
                    "raid",
                    AfterPress::Close,
                    vec![vec![back_at("raid_back")
                        .language("es", entry, Some("Volver"))
                        .build()]],
                )
                .try_build()
        };
        let err = template(Some(keys_m())).unwrap_err();
        assert_eq!(
            err,
            in_language(
                "es",
                Location::Template,
                InvalidCode::FolderWithoutExit(in_raid(0)),
            )
        );
        assert_eq!(
            err.to_string(),
            "page p0 of folder raid has no way back: put `app.back`, `app.home` or \
             `app.go_to_page` on it or in the sidebar (language `es`)"
        );
        // Another way back in Spanish, or only a label, keeps the way out.
        assert!(template(Some(Action::App(AppAction::Navigate(NavIntent::Home)))).is_ok());
        assert!(template(None).is_ok());
    }

    #[test]
    fn a_sequence_longer_than_three_seconds_is_refused() {
        use crate::step::{Sequence, Step};
        use std::time::Duration;
        let key = |code: u16, hold: u64| Step::Keys {
            keys: KeyMacro::new(vec![KeyChord::single(ScanCode(code))]).unwrap(),
            hold: Duration::from_millis(hold),
        };
        // Q held 3000 ms, a gap of 30 ms, then M: 3030 ms.
        let template = |steps: Vec<Step>| {
            TemplateFixture::new()
                .page(vec![ComponentBuilder::button("slow")
                    .tap(Action::Sequence(Sequence::new(steps).unwrap()))
                    .build()])
                .try_build()
        };
        let err = template(vec![key(16, 3000), key(50, 0)]).unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::Component(ComponentId::new("slow")),
                code: InvalidCode::SequenceTooSlow {
                    ms: 3030,
                    max: 3000
                },
            }
        );
        assert_eq!(
            err.to_string(),
            "`slow` takes 3030 ms, more than the 3000 ms a press may take"
        );
        // 2970 + 30 is just a press.
        assert!(template(vec![key(16, 2970), key(50, 0)]).is_ok());
    }

    /// A tap of M.
    fn keys_m() -> Action {
        Action::Keys(KeyMacro::new(vec![KeyChord::single(ScanCode(50))]).unwrap())
    }

    #[test]
    fn a_button_holds_its_long_press() {
        let next = Action::App(AppAction::Navigate(NavIntent::NextPage));
        let with = ComponentBuilder::button("b")
            .tap(keys_m())
            .long_press(next.clone())
            .build();
        assert_eq!(with.action_for(Gesture::Tap), Some(&keys_m()));
        assert_eq!(with.action_for(Gesture::LongPress), Some(&next));
        assert_eq!(with.action_for(Gesture::DoubleTap), None);
        let gestures: Vec<Gesture> = with.actions().map(|(gesture, _)| gesture).collect();
        assert_eq!(gestures, vec![Gesture::Tap, Gesture::LongPress]);

        let without = ComponentBuilder::button("b").tap(keys_m()).build();
        assert_eq!(without.action_for(Gesture::Tap), Some(&keys_m()));
        assert_eq!(without.action_for(Gesture::LongPress), None);
    }

    /// `builder` with `action` as what `gesture` fires, a long press or a
    /// double tap.
    fn with_gesture(
        builder: ComponentBuilder,
        gesture: Gesture,
        action: Action,
    ) -> ComponentBuilder {
        match gesture {
            Gesture::LongPress => builder.long_press(action),
            Gesture::DoubleTap => builder.double_tap(action),
            Gesture::Tap | Gesture::Down => builder.tap(action),
        }
    }

    #[test]
    fn a_button_holds_its_double_tap() {
        let next = Action::App(AppAction::Navigate(NavIntent::NextPage));
        let with = ComponentBuilder::button("b")
            .tap(keys_m())
            .double_tap(next.clone())
            .build();
        assert_eq!(with.action_for(Gesture::Tap), Some(&keys_m()));
        assert_eq!(with.action_for(Gesture::DoubleTap), Some(&next));
        assert_eq!(with.action_for(Gesture::LongPress), None);
        let gestures: Vec<Gesture> = with.actions().map(|(gesture, _)| gesture).collect();
        assert_eq!(gestures, vec![Gesture::Tap, Gesture::DoubleTap]);

        // Both, in the order of `Gesture::ALL`.
        let both = ComponentBuilder::button("b")
            .tap(keys_m())
            .long_press(keys_m())
            .double_tap(next)
            .build();
        let gestures: Vec<Gesture> = both.actions().map(|(gesture, _)| gesture).collect();
        assert_eq!(
            gestures,
            vec![Gesture::Tap, Gesture::LongPress, Gesture::DoubleTap]
        );

        let without = ComponentBuilder::button("b").tap(keys_m()).build();
        assert_eq!(without.action_for(Gesture::DoubleTap), None);
    }

    #[test]
    fn quit_and_the_lock_are_only_taps() {
        for gesture in [Gesture::LongPress, Gesture::DoubleTap] {
            // Neither can be what a long press or a double tap fires…
            for (app, name) in [
                (AppAction::Quit, "app.quit"),
                (AppAction::ToggleLock, "app.toggle_lock"),
                (AppAction::ToggleMouseGuard, "app.toggle_mouse_guard"),
            ] {
                let button = with_gesture(
                    ComponentBuilder::button("x").tap(keys_m()),
                    gesture,
                    Action::App(app.clone()),
                );
                let err = TemplateFixture::new()
                    .page(vec![button.build()])
                    .try_build()
                    .unwrap_err();
                assert_eq!(
                    err,
                    TemplateInvalid {
                        at: Location::Component(ComponentId::new("x")),
                        code: InvalidCode::NotAllowedInGesture {
                            gesture,
                            action: app,
                        },
                    }
                );
                assert_eq!(
                    err.to_string(),
                    format!("`x` cannot have `{name}` in its {gesture}")
                );
            }
            // …and neither button can have one.
            for (id, app) in [
                ("quit", AppAction::Quit),
                ("lock", AppAction::ToggleLock),
                ("mouse", AppAction::ToggleMouseGuard),
            ] {
                let button = with_gesture(
                    ComponentBuilder::button(id).tap(Action::App(app)),
                    gesture,
                    keys_m(),
                );
                let err = TemplateFixture::new()
                    .page(vec![ComponentBuilder::button("a").build()])
                    .sidebar(vec![button.build()])
                    .try_build()
                    .unwrap_err();
                assert_eq!(
                    err,
                    TemplateInvalid {
                        at: Location::Component(ComponentId::new(id)),
                        code: InvalidCode::OnlyTap { gesture },
                    }
                );
                assert_eq!(
                    err.to_string(),
                    format!("`{id}` takes only a tap, so it cannot have a {gesture}")
                );
            }
        }
    }

    /// A `hold` of `codes`, one chord each.
    fn hold_of(codes: &[u16]) -> Action {
        Action::Hold(
            KeyMacro::new(
                codes
                    .iter()
                    .map(|code| KeyChord::single(ScanCode(*code)))
                    .collect(),
            )
            .unwrap(),
        )
    }

    #[test]
    fn a_hold_with_a_list_is_refused() {
        let built = |action: Action, gesture: Gesture| {
            let button = with_gesture(
                ComponentBuilder::button("run").tap(keys_m()),
                gesture,
                action,
            );
            TemplateFixture::new()
                .page(vec![button.build()])
                .try_build()
        };
        // A list of two keys, the tap's or a gesture's, is refused by the
        // builder, not by its type: a `KeyMacro` holds a list.
        for gesture in Gesture::ALL {
            assert_eq!(
                built(hold_of(&[17, 30]), gesture).err(),
                Some(TemplateInvalid {
                    at: Location::Component(ComponentId::new("run")),
                    code: InvalidCode::HoldNeedsOneChord { field: "hold" },
                }),
                "{gesture}"
            );
            // A single key, or a single chord, is held.
            assert!(built(hold_of(&[17]), gesture).is_ok(), "{gesture}");
        }
        let chord = Action::Hold(
            KeyMacro::new(vec![
                KeyChord::new(vec![ScanCode(42)], ScanCode(17)).unwrap()
            ])
            .unwrap(),
        );
        assert!(built(chord, Gesture::Tap).is_ok());
    }

    #[test]
    fn a_button_has_one_running_action() {
        let refused = Some(TemplateInvalid {
            at: Location::Component(ComponentId::new("run")),
            code: InvalidCode::TwoRunningActions,
        });
        // A hold on the tap and another on the long press.
        let two = ComponentBuilder::button("run")
            .tap(hold_of(&[17]))
            .long_press(hold_of(&[30]))
            .build();
        assert_eq!(
            TemplateFixture::new().page(vec![two]).try_build().err(),
            refused
        );
        // On the long press and the double tap, with keys on the tap.
        let gestures = ComponentBuilder::button("run")
            .tap(keys_m())
            .long_press(hold_of(&[17]))
            .double_tap(hold_of(&[17]))
            .build();
        assert_eq!(
            TemplateFixture::new()
                .page(vec![gestures])
                .try_build()
                .err(),
            refused
        );
        // A hold and a loop, on the tap and the double tap.
        let mixed = ComponentBuilder::button("run")
            .tap(hold_of(&[17]))
            .double_tap(loop_of(vec![key_step(30, 0)], 100))
            .build();
        assert_eq!(
            TemplateFixture::new().page(vec![mixed]).try_build().err(),
            refused
        );
        // Two loops, on the long press and the double tap.
        let loops = ComponentBuilder::button("run")
            .tap(keys_m())
            .long_press(loop_of(vec![key_step(30, 0)], 100))
            .double_tap(loop_of(vec![key_step(17, 0)], 100))
            .build();
        assert_eq!(
            TemplateFixture::new().page(vec![loops]).try_build().err(),
            refused
        );
        // One hold, with other actions on the other gestures, is a button.
        let one = ComponentBuilder::button("run")
            .tap(hold_of(&[17]))
            .long_press(keys_m())
            .double_tap(Action::App(AppAction::Navigate(NavIntent::NextPage)))
            .build();
        assert!(TemplateFixture::new().page(vec![one]).try_build().is_ok());
    }

    #[test]
    fn stop_on_key_needs_a_hold() {
        let built = |button: ComponentBuilder| {
            TemplateFixture::new()
                .page(vec![button.build()])
                .try_build()
                .err()
        };
        // Written on a button without a hold, either way, it is refused.
        for stops in [true, false] {
            assert_eq!(
                built(
                    ComponentBuilder::button("run")
                        .tap(keys_m())
                        .stop_on_key(stops)
                ),
                Some(TemplateInvalid {
                    at: Location::Component(ComponentId::new("run")),
                    code: InvalidCode::StopOnKeyWithoutHold,
                }),
                "{stops}"
            );
        }
        // With a hold on the tap or on another gesture, it is a button.
        assert_eq!(
            built(
                ComponentBuilder::button("run")
                    .tap(hold_of(&[17]))
                    .stop_on_key(false)
            ),
            None
        );
        assert_eq!(
            built(
                ComponentBuilder::button("run")
                    .tap(keys_m())
                    .long_press(hold_of(&[17]))
                    .stop_on_key(true)
            ),
            None
        );
        // Unwritten, a button stops on its key.
        let button = ComponentBuilder::button("run").tap(hold_of(&[17])).build();
        assert!(button.stops_on_key());
        let button = ComponentBuilder::button("run")
            .tap(hold_of(&[17]))
            .stop_on_key(false)
            .build();
        assert!(!button.stops_on_key());
    }

    /// A loop of `steps`, a round every `every_ms`.
    fn loop_of(steps: Vec<crate::step::Step>, every_ms: u64) -> Action {
        Action::Loop(crate::action::LoopAction {
            body: crate::step::Sequence::new(steps).unwrap(),
            every: std::time::Duration::from_millis(every_ms),
        })
    }

    /// A step that taps `code`, or holds it `hold_ms`.
    fn key_step(code: u16, hold_ms: u64) -> crate::step::Step {
        crate::step::Step::Keys {
            keys: KeyMacro::new(vec![KeyChord::single(ScanCode(code))]).unwrap(),
            hold: std::time::Duration::from_millis(hold_ms),
        }
    }

    /// `run` with `action` on `gesture`, M on its tap if that is another.
    fn loop_button(gesture: Gesture, action: Action) -> Result<Template, TemplateInvalid> {
        let button = if gesture == Gesture::Tap {
            ComponentBuilder::button("run").tap(action)
        } else {
            with_gesture(
                ComponentBuilder::button("run").tap(keys_m()),
                gesture,
                action,
            )
        };
        TemplateFixture::new()
            .page(vec![button.build()])
            .try_build()
    }

    #[test]
    fn every_ms_is_at_least_ten() {
        for gesture in Gesture::ALL {
            for every in [0, 1, 9] {
                assert_eq!(
                    loop_button(gesture, loop_of(vec![key_step(17, 0)], every)).err(),
                    Some(TemplateInvalid {
                        at: Location::Component(ComponentId::new("run")),
                        code: InvalidCode::EveryTooShort { ms: every },
                    }),
                    "{gesture} {every}"
                );
            }
            // Ten is the least, and there is no most.
            for every in [10, 1000, 86_400_000] {
                assert!(
                    loop_button(gesture, loop_of(vec![key_step(17, 0)], every)).is_ok(),
                    "{gesture} {every}"
                );
            }
        }
        let error = loop_button(Gesture::Tap, loop_of(vec![key_step(17, 0)], 5)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "`run` repeats every 5 ms; the least is 10 ms"
        );
    }

    #[test]
    fn a_loop_cannot_have_panel_steps() {
        use crate::action::{ActionId, GameAction};
        use crate::step::Step;
        let page = PageId::declared("p0").unwrap();
        let panel_steps = [
            (AppAction::Navigate(NavIntent::NextPage), "app.next_page"),
            (AppAction::Navigate(NavIntent::PrevPage), "app.prev_page"),
            (
                AppAction::Navigate(NavIntent::GoToPage(page)),
                "app.go_to_page",
            ),
            (AppAction::Navigate(NavIntent::Home), "app.home"),
            (AppAction::SwitchSidebarSide, "app.switch_sidebar"),
        ];
        for gesture in Gesture::ALL {
            for (app, name) in &panel_steps {
                // After a key, as its only step, on any gesture.
                for steps in [
                    vec![key_step(17, 0), Step::App(app.clone())],
                    vec![Step::App(app.clone())],
                ] {
                    assert_eq!(
                        loop_button(gesture, loop_of(steps, 100)).err(),
                        Some(TemplateInvalid {
                            at: Location::Component(ComponentId::new("run")),
                            code: InvalidCode::NotAllowedInLoop { action: name },
                        }),
                        "{gesture} {name}"
                    );
                }
            }
            // Keys, game actions and waits make a loop.
            let sends = vec![
                key_step(17, 0),
                Step::Wait(std::time::Duration::from_millis(100)),
                Step::Game(GameAction(ActionId::new("v_eject"))),
            ];
            assert!(
                loop_button(gesture, loop_of(sends, 100)).is_ok(),
                "{gesture}"
            );
        }
        let error = loop_button(
            Gesture::Tap,
            loop_of(vec![Step::App(AppAction::SwitchSidebarSide)], 100),
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "`run` cannot have `app.switch_sidebar` in its loop"
        );
    }

    #[test]
    fn a_loop_body_fits_three_seconds() {
        // Q held 3000 ms, a gap of 30 ms, then M: 3030 ms, on any gesture.
        for gesture in Gesture::ALL {
            assert_eq!(
                loop_button(
                    gesture,
                    loop_of(vec![key_step(16, 3000), key_step(50, 0)], 5000)
                )
                .err(),
                Some(TemplateInvalid {
                    at: Location::Component(ComponentId::new("run")),
                    code: InvalidCode::SequenceTooSlow {
                        ms: 3030,
                        max: 3000
                    },
                }),
                "{gesture}"
            );
            // 2970 + 30 is a round, even every 10 ms: the next starts when it ends.
            assert!(
                loop_button(
                    gesture,
                    loop_of(vec![key_step(16, 2970), key_step(50, 0)], 10)
                )
                .is_ok(),
                "{gesture}"
            );
        }
    }

    /// A repeat of M every `every_ms`.
    fn repeat_of(every_ms: u64) -> Action {
        Action::Repeat(crate::action::RepeatAction {
            keys: KeyMacro::new(vec![KeyChord::single(ScanCode(50))]).unwrap(),
            every: std::time::Duration::from_millis(every_ms),
        })
    }

    #[test]
    fn repeat_has_no_gestures() {
        let built = |button: ComponentBuilder| {
            TemplateFixture::new()
                .page(vec![button.build()])
                .try_build()
        };
        let refused = |code: InvalidCode| {
            Some(TemplateInvalid {
                at: Location::Component(ComponentId::new("run")),
                code,
            })
        };
        // On its own, as the tap, a repeat is a button.
        let template = built(ComponentBuilder::button("run").tap(repeat_of(100))).unwrap();
        let button = template.find_component(&ComponentId::new("run")).unwrap();
        // The pointer going down fires the repeat; no template writes it.
        assert_eq!(button.action_for(Gesture::Down), Some(&repeat_of(100)));
        assert_eq!(button.lock_rule_for(Gesture::Down), LockRule::Allows);
        assert!(!Gesture::ALL.contains(&Gesture::Down));
        assert_eq!(
            button.actions().map(|(g, _)| g).collect::<Vec<_>>(),
            vec![Gesture::Tap]
        );
        // With a long press or a double tap, refused, whichever holds the repeat.
        for gesture in [Gesture::LongPress, Gesture::DoubleTap] {
            let other = with_gesture(
                ComponentBuilder::button("run").tap(repeat_of(100)),
                gesture,
                keys_m(),
            );
            assert_eq!(
                built(other).err(),
                refused(InvalidCode::RepeatWithGestures),
                "{gesture}"
            );
            let inside = with_gesture(
                ComponentBuilder::button("run").tap(keys_m()),
                gesture,
                repeat_of(100),
            );
            assert_eq!(
                built(inside).err(),
                refused(InvalidCode::RepeatWithGestures),
                "{gesture}"
            );
        }
        let error = built(
            ComponentBuilder::button("run")
                .tap(repeat_of(100))
                .double_tap(keys_m()),
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "`run` repeats while held, so it cannot have a long_press or a double_tap"
        );
        // Every ten milliseconds at the most often, as a loop.
        for every in [0, 9] {
            assert_eq!(
                built(ComponentBuilder::button("run").tap(repeat_of(every))).err(),
                refused(InvalidCode::EveryTooShort { ms: every }),
                "{every}"
            );
        }
        assert!(built(ComponentBuilder::button("run").tap(repeat_of(10))).is_ok());
        // Any other button has nothing for the pointer going down.
        for action in [
            keys_m(),
            hold_of(&[17]),
            loop_of(vec![key_step(17, 0)], 100),
        ] {
            let template = built(ComponentBuilder::button("run").tap(action)).unwrap();
            let button = template.find_component(&ComponentId::new("run")).unwrap();
            assert_eq!(button.action_for(Gesture::Down), None);
        }
    }

    #[test]
    fn the_lock_rule_follows_the_gesture() {
        let button = |written: Option<bool>| {
            let mut button = ComponentBuilder::button("b")
                .tap(keys_m())
                .long_press(Action::App(AppAction::Navigate(NavIntent::NextPage)))
                .build();
            button.disabled_when_locked = written;
            button
        };
        // Unwritten, each gesture takes the default of its own action.
        assert_eq!(button(None).lock_rule_for(Gesture::Tap), LockRule::Allows);
        assert_eq!(
            button(None).lock_rule_for(Gesture::LongPress),
            LockRule::Blocks
        );
        assert_eq!(button(None).lock_rule(), LockRule::Allows);
        // Written, it holds for every gesture of the button.
        for gesture in [Gesture::Tap, Gesture::LongPress] {
            assert_eq!(
                button(Some(true)).lock_rule_for(gesture),
                LockRule::Blocks,
                "{gesture}"
            );
            assert_eq!(
                button(Some(false)).lock_rule_for(gesture),
                LockRule::Allows,
                "{gesture}"
            );
        }
    }

    #[test]
    fn long_press_steps_stay_within_three_seconds() {
        use crate::step::{Sequence, Step};
        use std::time::Duration;
        let key = |code: u16, hold: u64| Step::Keys {
            keys: KeyMacro::new(vec![KeyChord::single(ScanCode(code))]).unwrap(),
            hold: Duration::from_millis(hold),
        };
        let template = |steps: Vec<Step>| {
            TemplateFixture::new()
                .page(vec![ComponentBuilder::button("slow")
                    .tap(keys_m())
                    .long_press(Action::Sequence(Sequence::new(steps).unwrap()))
                    .build()])
                .try_build()
        };
        // Q held 3000 ms, a gap of 30 ms, then M: 3030 ms.
        assert_eq!(
            template(vec![key(16, 3000), key(50, 0)]).unwrap_err(),
            TemplateInvalid {
                at: Location::Component(ComponentId::new("slow")),
                code: InvalidCode::SequenceTooSlow {
                    ms: 3030,
                    max: 3000
                },
            }
        );
        assert!(template(vec![key(16, 2970), key(50, 0)]).is_ok());
    }

    #[test]
    fn references_count_the_long_press() {
        for gesture in [Gesture::LongPress, Gesture::DoubleTap] {
            // A folder only this gesture opens is reached, and the same
            // gesture that leaves it is its way back.
            let built = TemplateFixture::new()
                .page(vec![with_gesture(
                    ComponentBuilder::button("a").tap(keys_m()),
                    gesture,
                    Action::App(AppAction::Navigate(NavIntent::OpenFolder(raid()))),
                )
                .build()])
                .folder(
                    "raid",
                    AfterPress::Close,
                    vec![vec![with_gesture(
                        ComponentBuilder::button("leave").tap(keys_m()),
                        gesture,
                        Action::App(AppAction::Navigate(NavIntent::Back)),
                    )
                    .build()]],
                )
                .try_build();
            assert!(built.is_ok(), "{gesture}: {:?}", built.err());

            // A gesture to a page the template does not have.
            let jump = crate::catalog::ActionCatalog::default()
                .resolve("app.go_to_page:nope")
                .unwrap();
            let built = TemplateFixture::new()
                .page(vec![with_gesture(
                    ComponentBuilder::button("a").tap(keys_m()),
                    gesture,
                    jump,
                )
                .build()])
                .try_build();
            assert_eq!(
                built.unwrap_err(),
                InvalidCode::InvalidPageReference(PageId::declared("nope").unwrap()).into(),
                "{gesture}"
            );
        }
    }

    #[test]
    fn a_button_blocks_other_presses_unless_it_says_not() {
        let blocks = |written: Option<bool>| {
            let mut button = ComponentBuilder::button("b").build();
            button.block_other_presses = written;
            button.blocks_other_presses()
        };
        assert!(blocks(None));
        assert!(blocks(Some(true)));
        assert!(!blocks(Some(false)));
    }

    #[test]
    fn a_button_says_its_lock_rule() {
        let key = Action::Keys(KeyMacro::new(vec![KeyChord::single(ScanCode(50))]).unwrap());
        let quit = Action::App(AppAction::Quit);
        let rule = |action: &Action, written: Option<bool>| {
            let mut button = ComponentBuilder::button("b").tap(action.clone()).build();
            button.disabled_when_locked = written;
            button.lock_rule()
        };
        for (action, default) in [(&key, LockRule::Allows), (&quit, LockRule::Blocks)] {
            assert_eq!(rule(action, Some(true)), LockRule::Blocks, "{action:?}");
            assert_eq!(rule(action, Some(false)), LockRule::Allows, "{action:?}");
            assert_eq!(rule(action, None), default, "{action:?}");
        }
        // The lock toggle always lets itself be released.
        let toggle = Action::App(AppAction::ToggleLock);
        for written in [Some(true), Some(false), None] {
            assert_eq!(rule(&toggle, written), LockRule::Allows, "{written:?}");
        }
    }

    #[test]
    fn a_template_says_the_swipe_s_lock_rule() {
        let rule = |written: Option<bool>| {
            TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
                .pages(one_page("btn"))
                .swipe_disabled_when_locked(written)
                .build()
                .unwrap()
                .swipe_lock_rule()
        };
        assert_eq!(rule(Some(false)), LockRule::Allows);
        assert_eq!(rule(Some(true)), LockRule::Blocks);
        // A template that does not say keeps the swipe locked, as before.
        assert_eq!(rule(None), LockRule::Blocks);
    }

    #[test]
    fn the_lock_toggle_cannot_be_disabled_when_locked() {
        let template = |disabled: bool| {
            TemplateFixture::new()
                .page(vec![ComponentBuilder::button("a").build()])
                .sidebar(vec![ComponentBuilder::button("lock")
                    .tap(Action::App(AppAction::ToggleLock))
                    .disabled_when_locked(disabled)
                    .build()])
                .try_build()
        };
        let err = template(true).unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::Component(ComponentId::new("lock")),
                code: InvalidCode::LockCannotBeDisabled,
            }
        );
        assert_eq!(
            err.to_string(),
            "`lock` toggles the lock, so it cannot be disabled when locked"
        );
        assert!(template(false).is_ok(), "{:?}", template(false).err());
    }

    #[test]
    fn build_keeps_each_declared_page_id() {
        let template = TemplateFixture::new()
            .page_with_id("a", vec![ComponentBuilder::button("x").build()])
            .page_with_id("b", vec![ComponentBuilder::button("y").build()])
            .page_with_id("c", vec![ComponentBuilder::button("z").build()])
            .build();

        let ids: Vec<&str> = template.pages().iter().map(|p| p.id().as_str()).collect();
        assert_eq!(ids, vec!["a", "b", "c"]);
    }

    #[test]
    fn two_pages_cannot_share_an_id() {
        let built = TemplateFixture::new()
            .page_with_id("main", vec![ComponentBuilder::button("a").build()])
            .page_with_id("main", vec![ComponentBuilder::button("b").build()])
            .try_build();

        let err = built.unwrap_err();
        assert_eq!(
            err,
            InvalidCode::DuplicatePageId(PageId::declared("main").unwrap()).into()
        );
        assert_eq!(err.to_string(), "duplicate page identifier: `main`");
    }

    #[test]
    fn a_go_to_page_to_a_missing_id_is_an_invalid_reference() {
        let catalog = crate::catalog::ActionCatalog::default();
        let jump = catalog.resolve("app.go_to_page:boss").unwrap();
        let built = TemplateFixture::new()
            .page_with_id(
                "main",
                vec![ComponentBuilder::button("jump").tap(jump).build()],
            )
            .try_build();

        let err = built.unwrap_err();
        assert_eq!(
            err,
            InvalidCode::InvalidPageReference(PageId::declared("boss").unwrap()).into()
        );
        assert_eq!(err.to_string(), "invalid page reference: boss");
    }

    #[test]
    fn two_folders_cannot_share_an_id() {
        let built = TemplateFixture::new()
            .page(vec![open("open_raid", "raid", 0, 0)])
            .folder("raid", AfterPress::Close, vec![vec![back("back_a")]])
            .folder("raid", AfterPress::Close, vec![vec![back("back_b")]])
            .try_build();

        let err = built.unwrap_err();
        assert_eq!(err, InvalidCode::DuplicateFolderId(raid()).into());
        assert_eq!(err.to_string(), "duplicate folder identifier: `raid`");
    }

    #[test]
    fn two_pages_of_a_folder_cannot_share_an_id() {
        let page = |button: &str| Page::new(page_id(0), vec![back(button)]).unwrap();
        let raid = Folder::new(
            raid(),
            AfterPress::Close,
            vec![page("back0"), page("back1")],
        )
        .unwrap();
        let built = TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
            .pages(vec![Page::new(
                page_id(0),
                vec![open("open", "raid", 0, 0)],
            )
            .unwrap()])
            .folders(vec![raid])
            .build();

        assert_eq!(built, Err(InvalidCode::DuplicatePageId(page_id(0)).into()));
    }

    #[test]
    fn a_folder_nothing_opens_is_unreachable() {
        let built = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").build()])
            .folder("raid", AfterPress::Close, vec![vec![back("back0")]])
            .try_build();

        let err = built.unwrap_err();
        assert_eq!(err, InvalidCode::FolderUnreachable(raid()).into());
        assert_eq!(
            err.to_string(),
            "folder `raid` cannot be reached from the pages or the sidebar"
        );
    }

    #[test]
    fn a_folder_opened_only_from_an_unreachable_folder_is_unreachable() {
        let built = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").build()])
            .folder("b", AfterPress::Close, vec![vec![back("back_b")]])
            .folder(
                "a",
                AfterPress::Close,
                vec![vec![back("back_a"), open("open_b", "b", 0, 1)]],
            )
            .try_build();

        assert_eq!(
            built,
            Err(InvalidCode::FolderUnreachable(FolderId::new("b").unwrap()).into())
        );
    }

    #[test]
    fn a_folder_opened_from_the_sidebar_is_reachable() {
        let built = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").build()])
            .folder("raid", AfterPress::Close, vec![vec![back("back0")]])
            .sidebar(vec![open("open", "raid", 0, 0)])
            .try_build();

        assert!(built.is_ok(), "{:?}", built.err());
    }

    #[test]
    fn a_nested_folder_is_reachable() {
        let built = TemplateFixture::new()
            .page(vec![open("open_raid", "raid", 0, 0)])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![back("back_raid"), open("open_marks", "marks", 0, 1)]],
            )
            .folder("marks", AfterPress::Home, vec![vec![back("back_marks")]])
            .try_build();

        assert!(built.is_ok(), "{:?}", built.err());
    }

    #[test]
    fn a_folder_page_without_a_way_back_is_refused() {
        let built = TemplateFixture::new()
            .page(vec![open("open", "raid", 0, 0)])
            .folder(
                "raid",
                AfterPress::Close,
                vec![
                    vec![back("back0")],
                    vec![ComponentBuilder::button("stuck").build()],
                ],
            )
            .try_build();

        let err = built.unwrap_err();
        assert_eq!(err, InvalidCode::FolderWithoutExit(in_raid(1)).into());
        assert_eq!(
            err.to_string(),
            "page p1 of folder raid has no way back: put `app.back`, `app.home` or \
             `app.go_to_page` on it or in the sidebar"
        );
    }

    #[test]
    fn a_way_back_in_the_sidebar_counts() {
        let built = TemplateFixture::new()
            .page(vec![open("open", "raid", 0, 0)])
            .folder(
                "raid",
                AfterPress::Close,
                vec![
                    vec![ComponentBuilder::button("x").build()],
                    vec![ComponentBuilder::button("y").build()],
                ],
            )
            .sidebar(vec![ComponentBuilder::button("home")
                .tap(Action::App(AppAction::Navigate(NavIntent::Home)))
                .build()])
            .try_build();

        assert!(built.is_ok(), "{:?}", built.err());
    }

    #[test]
    fn go_to_page_counts_as_a_way_back() {
        let built = TemplateFixture::new()
            .page(vec![open("open", "raid", 0, 0)])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![ComponentBuilder::button("jump")
                    .tap(Action::App(AppAction::Navigate(NavIntent::GoToPage(
                        page_id(0),
                    ))))
                    .build()]],
            )
            .try_build();

        assert!(built.is_ok(), "{:?}", built.err());
    }

    /// A button at `row`, `col` whose steps tap M, then do `app`.
    fn step_button(id: &str, row: u16, col: u16, app: AppAction) -> Component {
        use crate::step::{Sequence, Step};
        use std::time::Duration;
        let m = KeyMacro::new(vec![KeyChord::single(ScanCode(50))]).unwrap();
        ComponentBuilder::button(id)
            .at(row, col)
            .tap(Action::Sequence(
                Sequence::new(vec![
                    Step::Keys {
                        keys: m,
                        hold: Duration::ZERO,
                    },
                    Step::App(app),
                ])
                .unwrap(),
            ))
            .build()
    }

    #[test]
    fn a_folder_opened_from_a_step_is_reachable() {
        let built = TemplateFixture::new()
            .page(vec![step_button(
                "open",
                0,
                0,
                AppAction::Navigate(NavIntent::OpenFolder(raid())),
            )])
            .folder("raid", AfterPress::Close, vec![vec![back("back0")]])
            .try_build();

        assert!(built.is_ok(), "{:?}", built.err());
    }

    #[test]
    fn a_step_back_is_a_way_out() {
        for way_out in [
            NavIntent::Back,
            NavIntent::Home,
            NavIntent::GoToPage(page_id(0)),
        ] {
            let built = TemplateFixture::new()
                .page(vec![open("open", "raid", 0, 0)])
                .folder(
                    "raid",
                    AfterPress::Close,
                    vec![vec![step_button(
                        "leave",
                        0,
                        0,
                        AppAction::Navigate(way_out.clone()),
                    )]],
                )
                .try_build();

            assert!(built.is_ok(), "{way_out:?}: {:?}", built.err());
        }
        // A step that stays in the folder is no way out.
        let built = TemplateFixture::new()
            .page(vec![open("open", "raid", 0, 0)])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![step_button(
                    "stay",
                    0,
                    0,
                    AppAction::Navigate(NavIntent::NextPage),
                )]],
            )
            .try_build();
        assert_eq!(
            built,
            Err(InvalidCode::FolderWithoutExit(in_raid(0)).into())
        );
    }

    #[test]
    fn a_template_is_a_deck_index_of_its_folders() {
        let template = with_a_folder();

        assert_eq!(DeckIndex::page_count(&template, &DeckId::Root), 3);
        assert_eq!(template.page_at(&DeckId::Root, 1), Some(&page_id(1)));
        assert_eq!(template.page_at(&DeckId::Root, 3), None);
        let folder = DeckId::Folder(raid());
        assert_eq!(DeckIndex::page_count(&template, &folder), 2);
        assert_eq!(template.page_at(&folder, 1), Some(&page_id(1)));
        assert_eq!(template.page_at(&folder, 2), None);
        let missing = DeckId::Folder(FolderId::new("marks").unwrap());
        assert_eq!(DeckIndex::page_count(&template, &missing), 0);
        assert_eq!(template.home(), &page_id(0));
        assert_eq!(template.folder(&raid()).map(|f| f.pages().len()), Some(2));
        assert_eq!(template.folders().len(), 1);
    }

    fn raid() -> FolderId {
        FolderId::new("raid").unwrap()
    }

    /// The view of page `p<n>` of the folder `raid`.
    fn in_raid(n: usize) -> ViewKey {
        ViewKey::new(DeckId::Folder(raid()), page_id(n))
    }

    /// A button at `row`, `col` that opens the folder `folder`.
    fn open(id: &str, folder: &str, row: u16, col: u16) -> Component {
        ComponentBuilder::button(id)
            .at(row, col)
            .tap(Action::App(AppAction::Navigate(NavIntent::OpenFolder(
                FolderId::new(folder).unwrap(),
            ))))
            .build()
    }

    /// A button at (0, 0) that goes back: a folder page's way out.
    fn back(id: &str) -> Component {
        ComponentBuilder::button(id)
            .tap(Action::App(AppAction::Navigate(NavIntent::Back)))
            .build()
    }

    /// [`three_pages_and_a_lock`] with an `open` button on `p0` and the
    /// folder `raid` it opens: two pages, each with a way back.
    fn with_a_folder() -> Template {
        TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("a").build(),
                open("open", "raid", 0, 1),
            ])
            .page(vec![ComponentBuilder::button("b").build()])
            .page(vec![ComponentBuilder::button("c").build()])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![back("back0")], vec![back("back1")]],
            )
            .sidebar(vec![ComponentBuilder::button("lock")
                .tap(Action::App(AppAction::ToggleLock))
                .build()])
            .build()
    }

    /// Pages `a`, `b` and `c`, one button each at (0, 0), and a `lock` in
    /// the sidebar.
    fn three_pages_and_a_lock() -> Template {
        TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").build()])
            .page(vec![ComponentBuilder::button("b").build()])
            .page(vec![ComponentBuilder::button("c").build()])
            .sidebar(vec![ComponentBuilder::button("lock")
                .tap(Action::App(AppAction::ToggleLock))
                .build()])
            .build()
    }

    /// Whether a launcher is shown: only `x`.
    fn only_x(name: &crate::action::LauncherName) -> bool {
        name.as_str() == "x"
    }

    #[test]
    fn shown_drops_the_buttons_of_hidden_launchers() {
        use crate::testing::launch;
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("a").at(0, 0).tap(keys_m()).build(),
                ComponentBuilder::button("launch_x")
                    .at(0, 2)
                    .tap(launch("x"))
                    .build(),
                ComponentBuilder::button("launch_y")
                    .at(1, 2)
                    .tap(launch("y"))
                    .build(),
            ])
            .sidebar(vec![
                ComponentBuilder::button("lock")
                    .tap(Action::App(AppAction::ToggleLock))
                    .build(),
                ComponentBuilder::button("side_y")
                    .at(1, 0)
                    .tap(launch("y"))
                    .build(),
            ])
            .build();
        assert_eq!(
            template.pages()[0].grid_size(),
            GridSize { rows: 2, cols: 3 }
        );

        let shown = template.shown(only_x);

        let page = &shown.pages()[0];
        let ids: Vec<&str> = page.components().iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "launch_x"]);
        assert_eq!(page.components()[0], template.pages()[0].components()[0]);
        assert_eq!(page.components()[1], template.pages()[0].components()[1]);
        // The hole stays: the page keeps the grid of the template.
        assert_eq!(page.grid_size(), GridSize { rows: 2, cols: 3 });
        let sidebar: Vec<&str> = shown
            .sidebar()
            .components
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(sidebar, vec!["lock"]);
        // Everything else is the template's.
        assert_eq!(shown.page_count(), 1);
        assert_eq!(shown.home(), template.home());
        assert_eq!(shown.theme(), template.theme());
        // With every launcher shown, nothing goes.
        assert_eq!(template.shown(|_| true), template);
    }

    #[test]
    fn shown_drops_only_a_hidden_gesture() {
        use crate::testing::launch;
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("hidden_long")
                    .at(0, 0)
                    .tap(keys_m())
                    .long_press(launch("y"))
                    .build(),
                ComponentBuilder::button("hidden_double")
                    .at(0, 1)
                    .tap(keys_m())
                    .long_press(launch("x"))
                    .double_tap(launch("y"))
                    .build(),
            ])
            .build();

        let shown = template.shown(only_x);

        let components = shown.pages()[0].components();
        assert_eq!(components.len(), 2);
        let mut without_long = template.pages()[0].components()[0].clone();
        without_long.long_press = None;
        assert_eq!(components[0], without_long);
        let mut without_double = template.pages()[0].components()[1].clone();
        without_double.double_tap = None;
        assert_eq!(components[1], without_double);
        assert_eq!(components[1].long_press, Some(launch("x")));
    }

    /// A button at `row`, `col` whose tap opens the hidden launcher `y`.
    fn hidden_at(id: &str, row: u16, col: u16) -> Component {
        ComponentBuilder::button(id)
            .at(row, col)
            .tap(crate::testing::launch("y"))
            .build()
    }

    /// The action `app.go_to_page:p<n>`.
    fn go_to_page(n: usize) -> Action {
        Action::App(AppAction::Navigate(NavIntent::GoToPage(page_id(n))))
    }

    /// The action `app.open_folder:raid`.
    fn open_raid() -> Action {
        Action::App(AppAction::Navigate(NavIntent::OpenFolder(raid())))
    }

    /// The ids of the root's pages of `template`, in order.
    fn root_ids(template: &Template) -> Vec<&str> {
        template.pages().iter().map(|p| p.id().as_str()).collect()
    }

    /// The ids of the buttons of `page`, in order.
    fn button_ids(page: &Page) -> Vec<&str> {
        page.components().iter().map(|c| c.id.as_str()).collect()
    }

    /// The `home` button of a sidebar: every folder page's way back.
    fn home_button() -> Component {
        ComponentBuilder::button("home")
            .tap(Action::App(AppAction::Navigate(NavIntent::Home)))
            .build()
    }

    #[test]
    fn a_page_with_nothing_shown_goes() {
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").tap(keys_m()).build()])
            .page(vec![hidden_at("y0", 0, 0), hidden_at("y1", 0, 1)])
            .page(vec![ComponentBuilder::button("c").tap(keys_m()).build()])
            .build();

        let shown = template.shown(only_x);

        assert_eq!(root_ids(&shown), vec!["p0", "p2"]);
        assert_eq!(shown.pages()[0], template.pages()[0]);
        assert_eq!(shown.pages()[1], template.pages()[2]);
        // The navigation follows: two pages, and no view of the one gone.
        assert_eq!(DeckIndex::page_count(&shown, &DeckId::Root), 2);
        assert_eq!(shown.page_at(&DeckId::Root, 1), Some(&page_id(2)));
        assert_eq!(shown.visible(&ViewKey::root(page_id(1))), None);
        assert_eq!(shown.views().count(), 2);
        assert_eq!(shown.find_component(&ComponentId::new("y0")), None);
    }

    #[test]
    fn navigation_buttons_keep_a_page() {
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").tap(keys_m()).build()])
            .page(vec![
                ComponentBuilder::button("next").at(0, 0).build(),
                hidden_at("y", 0, 1),
            ])
            .build();

        let shown = template.shown(only_x);

        assert_eq!(root_ids(&shown), vec!["p0", "p1"]);
        assert_eq!(button_ids(&shown.pages()[1]), vec!["next"]);
    }

    #[test]
    fn an_empty_folder_and_its_openers_go() {
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("a").tap(keys_m()).build(),
                open("open", "raid", 0, 1),
            ])
            .page(vec![ComponentBuilder::button("b")
                .tap(keys_m())
                .long_press(open_raid())
                .build()])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![hidden_at("y0", 0, 0)], vec![hidden_at("y1", 0, 0)]],
            )
            .sidebar(vec![
                home_button(),
                ComponentBuilder::button("side_open")
                    .at(1, 0)
                    .tap(open_raid())
                    .build(),
            ])
            .build();

        let shown = template.shown(only_x);

        assert!(shown.folders().is_empty());
        assert_eq!(shown.folder(&raid()), None);
        assert_eq!(DeckIndex::page_count(&shown, &DeckId::Folder(raid())), 0);
        assert_eq!(shown.visible(&in_raid(0)), None);
        assert_eq!(button_ids(&shown.pages()[0]), vec!["a"]);
        // Only the gesture that opens it goes from `b`.
        assert_eq!(shown.pages()[1].components()[0].long_press, None);
        assert_eq!(shown.pages()[1].components()[0].action, Some(keys_m()));
        let sidebar: Vec<&str> = shown
            .sidebar()
            .components
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(sidebar, vec!["home"]);
    }

    #[test]
    fn a_folder_page_left_without_a_way_back_takes_its_folder() {
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("a").tap(keys_m()).build(),
                open("open", "raid", 0, 1),
            ])
            .page(vec![hidden_at("y", 0, 0)])
            .folder(
                "raid",
                AfterPress::Close,
                vec![
                    vec![back("back0")],
                    vec![
                        ComponentBuilder::button("to_p1").tap(go_to_page(1)).build(),
                        ComponentBuilder::button("k").at(0, 1).tap(keys_m()).build(),
                    ],
                ],
            )
            .sidebar(vec![ComponentBuilder::button("lock")
                .tap(Action::App(AppAction::ToggleLock))
                .build()])
            .build();

        let shown = template.shown(only_x);

        assert_eq!(root_ids(&shown), vec!["p0"]);
        assert!(shown.folders().is_empty());
        assert_eq!(shown.visible(&in_raid(0)), None);
        assert_eq!(button_ids(&shown.pages()[0]), vec!["a"]);
    }

    #[test]
    fn go_to_page_to_a_gone_page_goes() {
        use crate::step::{Sequence, Step};
        let steps = Sequence::new(vec![
            Step::Keys {
                keys: KeyMacro::new(vec![KeyChord::single(ScanCode(50))]).unwrap(),
                hold: std::time::Duration::ZERO,
            },
            Step::App(AppAction::Navigate(NavIntent::GoToPage(page_id(1)))),
        ])
        .unwrap();
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("a").tap(keys_m()).build(),
                ComponentBuilder::button("to_p1")
                    .at(0, 1)
                    .tap(go_to_page(1))
                    .build(),
                ComponentBuilder::button("c")
                    .at(0, 2)
                    .tap(keys_m())
                    .double_tap(go_to_page(1))
                    .build(),
                ComponentBuilder::button("steps")
                    .at(0, 3)
                    .tap(Action::Sequence(steps))
                    .build(),
                ComponentBuilder::button("to_p2")
                    .at(0, 4)
                    .tap(go_to_page(2))
                    .build(),
            ])
            .page(vec![hidden_at("y", 0, 0)])
            .page(vec![ComponentBuilder::button("d").tap(keys_m()).build()])
            .build();

        let shown = template.shown(only_x);

        assert_eq!(root_ids(&shown), vec!["p0", "p2"]);
        let page = &shown.pages()[0];
        assert_eq!(button_ids(page), vec!["a", "c", "to_p2"]);
        assert_eq!(page.components()[1].double_tap, None);
        assert_eq!(page.components()[1].action, Some(keys_m()));
        // The holes stay.
        assert_eq!(page.grid_size(), GridSize { rows: 1, cols: 5 });
    }

    #[test]
    fn a_declared_grid_is_the_least_a_page_spans() {
        let page = |row: u16, col: u16| {
            Page::new(
                page_id(0),
                vec![ComponentBuilder::button("a").at(row, col).build()],
            )
            .unwrap()
        };
        let two_by_five = Some(GridSize { rows: 2, cols: 5 });

        assert_eq!(
            page(0, 0).with_min_grid(two_by_five).grid_size(),
            GridSize { rows: 2, cols: 5 }
        );
        // A button beyond the declared grid makes the page larger.
        assert_eq!(
            page(2, 6).with_min_grid(two_by_five).grid_size(),
            GridSize { rows: 3, cols: 7 }
        );
        // No grid: the farthest button, as before.
        assert_eq!(
            page(0, 0).with_min_grid(None).grid_size(),
            GridSize { rows: 1, cols: 1 }
        );
    }

    #[test]
    fn a_page_that_loses_buttons_keeps_its_declared_grid() {
        let mut template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("a").tap(keys_m()).build(),
                hidden_at("y", 0, 1),
            ])
            .build();
        template.pages[0] = template.pages[0]
            .clone()
            .with_min_grid(Some(GridSize { rows: 2, cols: 5 }));

        let shown = template.shown(only_x);

        let page = &shown.pages()[0];
        assert_eq!(button_ids(page), vec!["a"]);
        assert_eq!(page.grid_size(), GridSize { rows: 2, cols: 5 });
    }

    #[test]
    fn it_repeats_until_nothing_changes() {
        // Hiding `y` empties the folder; the folder going takes its opener,
        // the only button of `p1`; `p1` going takes the button of `p2` that
        // goes to it, the only one there.
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").tap(keys_m()).build()])
            .page(vec![open("open", "raid", 0, 0)])
            .page(vec![ComponentBuilder::button("to_p1")
                .tap(go_to_page(1))
                .build()])
            .folder("raid", AfterPress::Close, vec![vec![hidden_at("y", 0, 0)]])
            .sidebar(vec![home_button()])
            .build();

        let shown = template.shown(only_x);

        assert_eq!(root_ids(&shown), vec!["p0"]);
        assert!(shown.folders().is_empty());
        assert_eq!(shown.views().count(), 1);
        // Pruning what is shown changes nothing more.
        assert_eq!(shown.shown(only_x), shown);
    }

    #[test]
    fn the_root_keeps_one_page() {
        let template = TemplateFixture::new()
            .page(vec![hidden_at("y0", 0, 0), hidden_at("y1", 1, 2)])
            .page(vec![hidden_at("y2", 0, 0)])
            .build();

        let shown = template.shown(only_x);

        assert_eq!(root_ids(&shown), vec!["p0"]);
        let page = &shown.pages()[0];
        assert!(page.components().is_empty());
        assert_eq!(page.grid_size(), GridSize { rows: 2, cols: 3 });
        assert_eq!(shown.home(), &page_id(0));
        assert!(shown.visible(&ViewKey::root(page_id(0))).is_some());
        assert_eq!(DeckIndex::page_count(&shown, &DeckId::Root), 1);
    }

    #[test]
    fn home_is_the_first_page_left() {
        let template = TemplateFixture::new()
            .page(vec![hidden_at("y", 0, 0)])
            .page(vec![ComponentBuilder::button("b").tap(keys_m()).build()])
            .page(vec![ComponentBuilder::button("c").tap(keys_m()).build()])
            .build();

        let shown = template.shown(only_x);

        assert_eq!(shown.home(), &page_id(1));
        assert_eq!(shown.page_at(&DeckId::Root, 0), Some(&page_id(1)));
        assert_eq!(shown.visible(&ViewKey::root(page_id(0))), None);
    }

    #[test]
    fn every_view_is_visible_by_its_key() {
        let template = with_a_folder();

        let views: Vec<Visible<'_>> = template.views().collect();
        let keys: Vec<ViewKey> = views.iter().map(|v| v.key().clone()).collect();
        assert_eq!(
            keys,
            vec![
                ViewKey::root(page_id(0)),
                ViewKey::root(page_id(1)),
                ViewKey::root(page_id(2)),
                in_raid(0),
                in_raid(1),
            ]
        );
        for view in &views {
            assert_eq!(template.visible(view.key()), Some(view.clone()));
        }
        let first = template.visible(&in_raid(0)).expect("raid/p0 is a view");
        assert!(first.find(&ComponentId::new("back0")).is_some());
        assert_eq!(first.find(&ComponentId::new("back1")), None);
        assert_eq!(first.find(&ComponentId::new("a")), None);
        assert!(first.find(&ComponentId::new("lock")).is_some());
        assert_eq!(template.visible(&ViewKey::root(page_id(3))), None);
        assert_eq!(template.visible(&in_raid(2)), None);
        let marks = FolderId::new("marks").unwrap();
        assert_eq!(
            template.visible(&ViewKey::new(DeckId::Folder(marks), page_id(0))),
            None
        );
    }

    #[test]
    fn a_view_shows_its_page_and_the_sidebar() {
        let template = three_pages_and_a_lock();
        let id = ComponentId::new;

        let second = template
            .visible(&ViewKey::root(page_id(1)))
            .expect("page p1 is a view");
        assert!(second.find(&id("b")).is_some());
        assert_eq!(second.find(&id("a")), None);
        assert_eq!(second.find(&id("c")), None);
        assert!(second.find(&id("lock")).is_some());
        for position in 0..3 {
            let view = template
                .visible(&ViewKey::root(page_id(position)))
                .expect("every page is a view");
            assert!(view.find(&id("lock")).is_some(), "lock on p{position}");
        }
    }

    #[test]
    fn build_takes_every_part_by_name() {
        let catalog = ThemeCatalog::new(vec![TokenSpec {
            path: TokenPath::new("color.button.background.rest").unwrap(),
            default: TokenValue::Color(
                Srgb8 {
                    r: 38,
                    g: 42,
                    b: 59,
                }
                .into(),
            ),
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        }])
        .unwrap();
        let theme = catalog.defaults();
        let effects = Effects {
            page_transition: PageTransition::Fade,
            press: PressEffect::Sink,
            long_press: LongPressEffect::Pulse,
            hold: HoldEffect::None,
            loop_effect: LoopEffect::Glow,
        };

        let full = TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
            .pages(one_page("btn"))
            .theme(theme.clone())
            .effects(effects)
            .gestures(GestureTimes::new(800, 200).unwrap())
            .images(vec![image("a.png")])
            .background(Some(ImageRef(0)))
            .build()
            .unwrap();
        assert_eq!(full.theme(), &theme);
        assert_eq!(full.effects(), effects);
        assert_eq!(full.gestures(), GestureTimes::new(800, 200).unwrap());
        let paths: Vec<String> = full.images().iter().map(|i| i.origin.to_string()).collect();
        assert_eq!(paths, vec!["a.png"]);
        assert_eq!(
            full.page_background(&ViewKey::root(page_id(0))),
            Some(ImageRef(0))
        );
        assert_eq!(full.schema_version(), SchemaVersion::V1_0);

        let bare = TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
            .pages(one_page("btn"))
            .build()
            .unwrap();
        assert_eq!(bare.theme().iter().count(), 0);
        assert_eq!(bare.effects(), Effects::default());
        assert_eq!(bare.gestures(), GestureTimes::default());
        assert!(bare.images().is_empty());
        assert_eq!(bare.page_background(&ViewKey::root(page_id(0))), None);
        assert_eq!(bare.sidebar().default_side, SidebarSide::Right);
        assert!(bare.sidebar().components.is_empty());
    }

    #[test]
    fn build_rejects_an_icon_with_no_image() {
        let built = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("btn").build()])
            .sidebar(vec![ComponentBuilder::button("lock")
                .icon(ImageRef(0))
                .build()])
            .builder()
            .images(Vec::new())
            .build();

        assert_eq!(built, Err(InvalidCode::UnknownImage(0).into()));
    }

    #[test]
    fn build_rejects_a_background_with_no_image() {
        let button = || vec![ComponentBuilder::button("btn").build()];

        let default = TemplateFixture::new()
            .page(button())
            .builder()
            .background(Some(ImageRef(0)))
            .images(Vec::new())
            .build();
        assert_eq!(default, Err(InvalidCode::UnknownImage(0).into()));
        let own = TemplateFixture::new()
            .page_with_background(button(), ImageRef(1))
            .builder()
            .images(Vec::new())
            .build();
        assert_eq!(own, Err(InvalidCode::UnknownImage(1).into()));
    }

    // --- The title ---

    fn no_title(raw: &str) -> TitleProblem {
        match TemplateTitle::new(raw) {
            Ok(title) => panic!("{:?} should be refused", title.as_str()),
            Err(problem) => problem,
        }
    }

    #[test]
    fn a_title_holds_forty_characters_of_any_alphabet() {
        assert_eq!(MAX_TITLE_CHARS, 40);
        // Of one, two, three and four bytes.
        for (letter, bytes) in [("a", 40), ("Я", 80), ("霧", 120), ("🐺", 160)] {
            let longest = letter.repeat(40);
            assert_eq!(longest.len(), bytes);
            let title = TemplateTitle::new(&longest).map(|title| title.as_str().to_string());
            assert_eq!(title, Ok(longest), "40 of {letter}");
            assert_eq!(no_title(&letter.repeat(41)), TitleProblem::TooLong);
        }
        let one = TemplateTitle::new("霧").unwrap();
        assert_eq!(one.as_str(), "霧");

        for raw in ["", " ", "   "] {
            assert_eq!(no_title(raw), TitleProblem::Empty, "{raw:?}");
        }
        for raw in ["Mist\nRaid", "Mist\rRaid", "Mist\r\nRaid"] {
            assert_eq!(no_title(raw), TitleProblem::LineBreak, "{raw:?}");
        }
        for (problem, says) in [
            (TitleProblem::LineBreak, "it holds a line break"),
            (TitleProblem::Empty, "it is empty"),
            (TitleProblem::TooLong, "it is longer than 40 characters"),
        ] {
            assert_eq!(problem.to_string(), says);
        }
    }

    #[test]
    fn the_number_counts_in_the_forty() {
        let numbered = |raw: &str, n| {
            let title = TemplateTitle::numbered(raw, n)?;
            assert!(TemplateTitle::new(title.as_str()).is_ok(), "{title:?}");
            Some(title.as_str().to_string())
        };
        for letter in ["a", "霧", "🐺"] {
            let of = |count: usize, n: &str| Some(letter.repeat(count) + n);
            // One that fits stays whole, up to the last letter that does.
            assert_eq!(numbered(&letter.repeat(38), Some(2)), of(38, " 2"));
            assert_eq!(numbered(&letter.repeat(39), Some(2)), of(38, " 2"));
            assert_eq!(numbered(&letter.repeat(40), Some(2)), of(38, " 2"));
            assert_eq!(numbered(&letter.repeat(37), Some(10)), of(37, " 10"));
            assert_eq!(numbered(&letter.repeat(38), Some(10)), of(37, " 10"));
            assert_eq!(numbered(&letter.repeat(90), Some(123)), of(36, " 123"));
            // Without a number they are all for the title.
            assert_eq!(numbered(&letter.repeat(40), None), of(40, ""));
            assert_eq!(numbered(&letter.repeat(41), None), of(40, ""));
        }
        assert_eq!(numbered("  Mist ", None).as_deref(), Some("Mist"));
        assert_eq!(numbered("  Mist ", Some(2)).as_deref(), Some("Mist 2"));
        // Cut at a space, it does not end in it, nor has two before the number.
        let spaced = "a".repeat(37) + " bcd";
        assert_eq!(numbered(&spaced, Some(2)), Some("a".repeat(37) + " 2"));
        let spaced = "a".repeat(39) + " bcd";
        assert_eq!(numbered(&spaced, None), Some("a".repeat(39)));

        for raw in ["Mist\nRaid", "Mist\r\nRaid\n", "\nMist\rRaid"] {
            let title = numbered(raw, None).unwrap();
            let words: Vec<&str> = title.split_whitespace().collect();
            assert_eq!(words, ["Mist", "Raid"], "{raw:?}: {title:?}");
        }
        for raw in ["", "  ", "\n", " \r\n "] {
            assert_eq!(numbered(raw, None), None, "{raw:?}");
            assert_eq!(numbered(raw, Some(2)), None, "{raw:?}");
        }
    }
}
