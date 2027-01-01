//! Domain errors. They speak the product's language, never infrastructure's
//! (no input-layer types, no paths of the user's disk). The only paths they
//! name are those a template writes, relative to its own folder.

use std::fmt;

use crate::action::{ActionId, AppAction};
use crate::gesture::Gesture;
use crate::image::{ImageKind, ImageMeasure, ImageUse, PathProblem, UnsupportedImage};
use crate::template::ComponentId;
use crate::template::TitleProblem;
use crate::theme::{AliasProblem, OpaqueReason, TokenKind};
use crate::view::{FolderId, IdProblem, NameProblem, PageId, ViewKey};

/// The run-time errors the user sees: an action with no key bound to it,
/// or a component the template does not have. What is wrong with a template
/// when it is built is a `TemplateInvalid`, and a request the panel refuses
/// is a `Refusal`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DomainError {
    /// The game action exists in the catalog but the user has not bound any key
    /// to it. Distinct from `InvalidCode::UnknownAction`.
    #[error("action `{0}` has no key bound to it")]
    ActionNotBound(ActionId),

    /// A component that does not exist in the template was referenced.
    #[error("unknown component: `{0}`")]
    UnknownComponent(String),

    /// A press whose plan, with the real keys of each step, would take more
    /// than `limits::MAX_PLAN`. Nothing of it is sent.
    #[error("the press takes {ms} ms, more than the {max} ms a press may take")]
    PressTooSlow { ms: u64, max: u64 },
}

/// Where in a template a problem is: the place its 1.0 message names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// The template as a whole, or a part its message does not place.
    Template,
    /// A view: a page of a deck.
    View(ViewKey),
    /// A component, by its id.
    Component(ComponentId),
    /// A page or a folder as its template declares it: what is wrong with it is
    /// not in what it shows.
    Named(Box<NamedPart>),
}

/// A part of a template that can have a name, by the id its template gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedPart {
    /// A page of the root or of `folder`.
    Page {
        id: PageId,
        folder: Option<FolderId>,
    },
    Folder(FolderId),
}

impl fmt::Display for NamedPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Page { id, folder: None } => write!(f, "page `{id}`"),
            Self::Page {
                id,
                folder: Some(folder),
            } => write!(f, "page `{id}` of folder `{folder}`"),
            Self::Folder(id) => write!(f, "folder `{id}`"),
        }
    }
}

/// What of a part of a template has its languages beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByLanguage {
    /// Its label, its sublabel or its name.
    Text,
    /// What one of its gestures fires.
    Keys,
}

impl fmt::Display for ByLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text => "a text",
            Self::Keys => "keys",
        })
    }
}

/// What of a template needs more room than the panel has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitArea {
    /// The rows of a page.
    PageHeight,
    /// The columns of a page, next to the sidebar.
    PageWidth,
    /// The buttons of the sidebar, one under another.
    SidebarHeight,
    /// A button of the sidebar, inside it.
    SidebarWidth,
}

impl fmt::Display for FitArea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PageHeight => "page grid height",
            Self::PageWidth => "page grid width",
            Self::SidebarHeight => "sidebar height",
            Self::SidebarWidth => "sidebar width",
        })
    }
}

/// What is wrong with a template, without where.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidCode {
    /// An action string belongs neither to the game catalog nor to the closed
    /// set of app actions. An `Action` cannot be constructed.
    #[error("unknown action: `{0}` (not in the catalog)")]
    UnknownAction(String),

    /// A template with no pages is not representable.
    #[error("the template has no pages")]
    EmptyTemplate,

    /// Two components share an identifier within the template.
    #[error("duplicate component identifier: `{0}`")]
    DuplicateComponentId(String),

    /// A page id a template may not use: see `PageId::declared`.
    #[error("`{id}` is not a valid page id: {reason}")]
    InvalidPageId { id: String, reason: IdProblem },

    /// Two pages of one deck share an identifier.
    #[error("duplicate page identifier: `{0}`")]
    DuplicatePageId(PageId),

    /// A folder id a template may not use: see `FolderId::new`.
    #[error("`{id}` is not a valid folder id: {reason}")]
    InvalidFolderId { id: String, reason: IdProblem },

    /// Two folders share an identifier.
    #[error("duplicate folder identifier: `{0}`")]
    DuplicateFolderId(FolderId),

    /// A page or folder `name` a template may not use: see
    /// `DisplayName::new`. Which one is in `at`.
    #[error("has an invalid name: {reason}")]
    InvalidName { reason: NameProblem },

    /// A title a template may not use, of its own or in another language: see
    /// `TemplateTitle::new`.
    #[error("the template has an invalid title: {reason}")]
    InvalidTitle { reason: TitleProblem },

    /// An empty key sequence makes no sense.
    #[error("empty key sequence")]
    EmptyKeySequence,

    /// A literal macro longer than a single tap may fire.
    #[error("macro too long: {len} steps, max {max}")]
    MacroTooLong { len: usize, max: usize },

    /// A key code appears twice in one chord (`shift+shift+1`).
    #[error("key {code} appears twice in a chord")]
    InvalidChord { code: u16 },

    /// A `GoToPage` action names a page the template does not have.
    #[error("invalid page reference: {0}")]
    InvalidPageReference(PageId),

    /// A reference to a folder the template does not have.
    #[error("invalid folder reference: {0}")]
    InvalidFolderReference(FolderId),

    /// A folder no `app.open_folder` reaches: from a page of the root, from
    /// the sidebar, or from a folder that is reached itself.
    #[error("folder `{0}` cannot be reached from the pages or the sidebar")]
    FolderUnreachable(FolderId),

    /// A page of a folder with no way out on screen: no `app.back`,
    /// `app.home` or `app.go_to_page` on it or in the sidebar.
    #[error(
        "{0} has no way back: put `app.back`, `app.home` or `app.go_to_page` on it or in the sidebar"
    )]
    FolderWithoutExit(ViewKey),

    /// A token name that is not 2 to 5 dotted `[a-z][a-z0-9-]*` segments.
    #[error("invalid theme token path `{0}`")]
    InvalidTokenPath(String),

    /// The theme catalog defines the same token twice.
    #[error("theme token `{0}` is defined twice")]
    DuplicateToken(String),

    /// A theme names a token the catalog does not have.
    #[error("unknown theme token `{0}`")]
    UnknownToken(String),

    /// A theme gives a token a value of the wrong kind.
    #[error("theme token `{token}` expects {expected}")]
    TokenKindMismatch { token: String, expected: TokenKind },

    /// A theme changes a token the catalog keeps fixed.
    #[error("theme token `{0}` is fixed and cannot be changed by a template")]
    TokenNotThemeable(String),

    /// A template's `theme` changes a token only a theme of the catalog may
    /// change, like the colours of a tone.
    #[error("theme token `{0}` can only be changed by a theme, not by a template")]
    TokenThemeOnly(String),

    /// A colour with an alpha byte below 255 on a token that must be
    /// opaque: text, an icon or a surface with nothing under it.
    #[error("theme token `{token}` {reason}")]
    TokenMustBeOpaque { token: String, reason: OpaqueReason },

    /// A token of the catalog or of a theme that is an alias of `target`,
    /// which is not a token with a value of its kind; `reason` says why.
    #[error("theme token `{token}` cannot be an alias of `{target}`: {reason}")]
    InvalidAlias {
        token: String,
        target: String,
        reason: AliasProblem,
    },

    /// A theme the catalog does not have; `known` lists the ones it has.
    #[error("unknown theme `{name}`; the themes are: {known}")]
    UnknownTheme { name: String, known: String },

    /// A value outside the bounds the catalog allows for its token.
    #[error("theme token `{token}`: {value} is outside the allowed range {min} to {max}")]
    TokenOutOfRange {
        token: String,
        value: String,
        min: String,
        max: String,
    },

    /// A font family list that is empty or holds a name that is not plain
    /// letters, digits, spaces and dashes.
    #[error("theme token `{0}` needs a non-empty list of plain font names")]
    InvalidFontFamily(String),

    /// Two components of the same page cover at least one same cell of its
    /// grid; `a` is the one the page lists first. The page is in `at`.
    #[error("components `{a}` and `{b}` share a cell")]
    CellsOverlap { a: String, b: String },

    /// The grid or the sidebar needs more room than the panel has.
    #[error(
        "the theme does not fit the panel: {area} needs {needed}px but only {available}px are available"
    )]
    ThemeDoesNotFit {
        area: FitArea,
        needed: u32,
        available: u32,
    },

    /// An image path a template may not use: see `ImagePath`.
    #[error("`{path}` is not a valid image path: {reason}")]
    InvalidImagePath { path: String, reason: PathProblem },

    /// An image larger than its use allows, by its header or its size.
    #[error("`{path}` is too large for {use_}: {measured} > {limit}")]
    ImageTooLarge {
        path: String,
        use_: ImageUse,
        measured: ImageMeasure,
        limit: ImageMeasure,
    },

    /// An image file that starts like a format Plinth reads but breaks its
    /// rules, or uses a variant of it Plinth does not take. `reason` says
    /// which.
    #[error("`{path}` is not supported: {reason}")]
    ImageNotSupported {
        path: String,
        reason: UnsupportedImage,
    },

    /// An image file that is not in the format its extension promises, or in
    /// no format Plinth reads.
    #[error("`{path}` is not a {} file", .kind.name())]
    ImageFormatMismatch { path: String, kind: ImageKind },

    /// A template whose distinct image files are more than 64, or more than
    /// 16 MiB between them. `files` and `bytes` are what it reached.
    #[error("the template's images exceed 64 files or 16 MiB")]
    TemplateAssetsTooLarge { files: usize, bytes: u64 },

    /// A component points to an image the template does not have.
    #[error("image {0} is not one of the template's images")]
    UnknownImage(usize),

    /// A button's `style` naming a token other than its eight colours
    /// (`STYLE_TOKENS`).
    #[error(
        "theme token `{token}` cannot be set on one button; its `style` only takes `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, `color.button.background.pressed`, `color.button.icon.rest`, `color.button.halo.rest`, `color.button.shadow` and `color.button.chip.background.rest`"
    )]
    StyleTokenNotAllowed { token: String },

    /// A sidebar button with something only a page button may have. The
    /// button is in `at`.
    #[error("a sidebar button does not allow `{field}`")]
    NotAllowedInSidebar { field: &'static str },

    /// The lock toggle with `disabled_when_locked: true`, which would leave
    /// the panel locked for good. The button is in `at`.
    #[error("the lock toggle cannot be disabled when locked")]
    LockCannotBeDisabled,

    /// A button's `steps` with more than `limits::MAX_SEQUENCE_STEPS` steps.
    /// The button is in `at`.
    #[error("has {len} steps, more than {max}")]
    SequenceTooLong { len: usize, max: usize },

    /// A step's `wait_ms` or `hold_ms` (`field`) of 0 or longer than
    /// `limits::MAX_STEP_MS`. The button is in `at`.
    #[error(
        "has `{field}: {ms}`; it must be from 1 to {}",
        crate::key::limits::MAX_STEP_MS.as_millis()
    )]
    StepOutOfRange { field: &'static str, ms: u64 },

    /// A step's `hold_ms` or a button's `hold` (`field`) on a list of
    /// chords: only a single chord can be held. The button is in `at`.
    #[error("holds a list of keys; `{field}` takes a single key or chord")]
    HoldNeedsOneChord { field: &'static str },

    /// A button with more than one action that keeps running (`hold`,
    /// `loop` or `repeat`), counting its tap and its gestures. The button
    /// is in `at`.
    #[error("can have only one of `hold`, `loop` or `repeat`")]
    TwoRunningActions,

    /// A button with `stop_on_key` and no `hold` on any of its gestures.
    /// The button is in `at`.
    #[error("has `stop_on_key` but does not hold a key")]
    StopOnKeyWithoutHold,

    /// A loop or a repeat whose `every_ms` is `ms`, under
    /// `LoopAction::MIN_EVERY`. The button is in `at`.
    #[error(
        "repeats every {ms} ms; the least is {} ms",
        crate::action::LoopAction::MIN_EVERY.as_millis()
    )]
    EveryTooShort { ms: u64 },

    /// A loop with a panel step (`action`, as a template writes it): a loop
    /// only sends keys. The button is in `at`.
    #[error("cannot have `{action}` in its loop")]
    NotAllowedInLoop { action: &'static str },

    /// A button with a `repeat` and a `long_press` or a `double_tap`: a
    /// repeat sends from the moment the pointer goes down until it lifts,
    /// so no other gesture could be told apart. The button is in `at`.
    #[error("repeats while held, so it cannot have a long_press or a double_tap")]
    RepeatWithGestures,

    /// A button's `steps` whose last step is a wait, which would do
    /// nothing. The button is in `at`.
    #[error("ends its steps with a wait, which does nothing")]
    SequenceEndsWithWait,

    /// A button's `steps` that take `ms`, more than the `max` a press may
    /// take (`limits::MAX_PLAN`). The button is in `at`.
    #[error("takes {ms} ms, more than the {max} ms a press may take")]
    SequenceTooSlow { ms: u64, max: u64 },

    /// A step that is `app.quit`, `app.toggle_lock`,
    /// `app.toggle_mouse_guard` or `app.launch` (`action`): each can only be
    /// the whole action of a gesture. The button is in `at`.
    #[error("cannot have `{action}` in its steps")]
    NotAllowedInSteps { action: &'static str },

    /// A gesture other than the tap whose action is `app.quit`,
    /// `app.toggle_lock` or `app.toggle_mouse_guard` (`action`): each is only
    /// ever a tap. The button is in `at`.
    #[error("cannot have `{}` in its {gesture}", app_name(.action))]
    NotAllowedInGesture { gesture: Gesture, action: AppAction },

    /// The quit button or the lock toggle with a gesture other than the tap
    /// (`gesture`): a long press on Quit would ask to close Plinth. The
    /// button is in `at`.
    #[error("takes only a tap, so it cannot have a {gesture}")]
    OnlyTap { gesture: Gesture },

    /// A `gestures` time (`field`, `long_press_ms` or `double_tap_ms`) of
    /// `ms`, outside `min` to `max` (`gesture::LONG_PRESS_MS` or
    /// `gesture::DOUBLE_TAP_MS`).
    #[error("`gestures` has `{field}: {ms}`; it must be from {min} to {max}")]
    GestureTimeOutOfRange {
        field: &'static str,
        ms: u64,
        min: u64,
        max: u64,
    },

    /// A language a template writes that is not like `es`, `es-ES` or `zh-Hans`
    /// (`language`, as written). The button is in `at`.
    #[error(
        "has the language `{language}`; a language is written like `es`, `es-ES` or `zh-Hans`"
    )]
    BadLanguage { language: String },

    /// A text or the keys of a gesture (`what`) with their languages beside
    /// them and no English among them, not even a variant (`en-GB`): it is
    /// what counts where another language is missing. Its button is in `at`;
    /// a page or a folder is named before it.
    #[error("has {what} by language without English; add `en`")]
    MissingEnglish { what: ByLanguage },

    /// A button, a page or a folder with a `languages` and a text or keys
    /// (`what`) with their languages beside them: each says the languages, and
    /// nobody says which counts.
    #[error("has `languages` and {what} by language; write it one way")]
    TwoWaysToTranslate { what: ByLanguage },

    /// A clock `format` written with something other than `HH`, `mm`,
    /// `ss`, `dd`, `MM`, `yyyy` and the separators `:`, `/`, `-`, `.` or a
    /// space, or empty (`format`, as written). The button is in `at`.
    #[error(
        "has the clock format `{0}`; it is written with HH, mm, ss, dd, MM, yyyy and `:`, `/`, `-`, `.` or a space"
    )]
    BadClockFormat(String),

    /// A `params` entry (`param`) given to a source (`source_name`) that
    /// does not take it, as the template writes them. The button is in
    /// `at`. Not named `source`: the error derive takes a field so named
    /// for the error that caused this one.
    #[error("gives `{param}` to `{source_name}`, which does not take it")]
    ParamNotForSource {
        param: &'static str,
        source_name: &'static str,
    },

    /// A button that shows a source and whose tap is a `hold`, a `loop` or
    /// a `repeat`. The button is in `at`.
    #[error("cannot `show` a source and `hold`, `loop` or `repeat`")]
    ShowWithRunningAction,

    /// A button that shows a source and whose tap is a panel action
    /// (`app.*`, the quit button and the lock toggle among them). The
    /// button is in `at`.
    #[error("cannot `show` a source: its tap is a panel action")]
    ShowOnPanelAction,

    /// A button with no tap and nothing to show. The button is in `at`.
    #[error("neither fires anything nor shows a source")]
    NothingToDoOrShow,

    /// A button with a `widget` and a field that does not go with it (`field`,
    /// as the template writes it). The button is in `at`.
    #[error("has a `widget`, which does not allow `{field}`")]
    WidgetWithField { field: &'static str },

    /// A value of the `params` of a widget (`param`) that is not a whole number,
    /// yes or no, nor an option. The button is in `at`.
    #[error(
        "gives its widget a `{param}` that is not a whole number, `true`, `false` or an option"
    )]
    WidgetParamNotUnderstood { param: String },

    /// A button with no tap and a `long_press` or a `double_tap`. The
    /// button is in `at`.
    #[error("has a `long_press` or a `double_tap` and no tap")]
    GestureWithoutTap,

    /// A button that shows `self.toggle` with no tap to switch it. The
    /// button is in `at`.
    #[error("shows `self.toggle` and has no tap to switch it")]
    ToggleWithoutTap,

    /// A button that shows `self.toggle` with an `every_ms`: it is not
    /// read, it changes on a tap. The button is in `at`.
    #[error("gives `every_ms` to `self.toggle`, which changes on a tap")]
    RefreshNotForSource,

    /// A button with no tap whose entry for `language` gives one: a button
    /// that only shows stays so in every language. The button is in `at`.
    #[error("has no tap and its language `{language}` gives one")]
    LanguageAddsATap { language: String },

    /// A button with `states` for a source that takes none (`source_name`,
    /// as the template writes it): the clock shows text. The button is in
    /// `at`. Not named `source`: the error derive takes a field so named
    /// for the error that caused this one.
    #[error("has `states` for `{source_name}`, which shows text")]
    StatesNotForSource { source_name: &'static str },

    /// A face whose kind of condition (`condition`: `when` or `value`) its
    /// source (`source_name`) does not take, as the template writes them.
    /// The button is in `at`.
    #[error(
        "has a state with `{condition}` for `{source_name}`, which takes `{}`",
        other_condition(condition)
    )]
    ConditionNotForSource {
        condition: &'static str,
        source_name: &'static str,
    },

    /// A face with a tap on a button with no tap of its own: a button that
    /// only shows stays so with every reading. The button is in `at`.
    #[error("has a state with a tap and no tap of its own")]
    StateAddsATap,

    /// A face whose tap is a panel action, or `steps` with one: a face only
    /// sends keys. The button is in `at`.
    #[error("has a state whose tap is a panel action; a state only sends keys")]
    PanelActionInState,

    /// A face with a tap on the button of the lock or of the mouse, whose tap
    /// is always the same. The button is in `at`.
    #[error("has a state with a tap of its own; its tap is always the same")]
    TapInPanelToggle,

    /// What is wrong with the template with each button in its face
    /// `state`, counting from 1: the error `code` of the same checks, in the
    /// same place. Written as that error followed by ` (state 2)`.
    #[error("{code} (state {state})")]
    InState {
        state: usize,
        code: Box<InvalidCode>,
    },

    /// What is wrong with the template as it is in `language`, with each
    /// button that declares it doing and saying what its entry gives: the
    /// error `code` of the same checks, in the same place. Written as that
    /// error followed by ` (language `es`)`.
    #[error("{code} (language `{language}`)")]
    InLanguage {
        language: String,
        code: Box<InvalidCode>,
    },

    /// A `schema_version` that is not `1` or `1.0`: another major version,
    /// any other minor, or `1.0` written another way.
    #[error("format {0} is not supported")]
    UnsupportedFormat(String),
}

/// A template that cannot be built: what is wrong and where. Its text is
/// the 1.0 message, word for word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateInvalid {
    pub at: Location,
    pub code: InvalidCode,
}

impl From<InvalidCode> for TemplateInvalid {
    fn from(code: InvalidCode) -> Self {
        Self {
            at: Location::Template,
            code,
        }
    }
}

impl std::fmt::Display for TemplateInvalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.code, &self.at) {
            (InvalidCode::InLanguage { language, code }, at) => {
                let inner = TemplateInvalid {
                    at: at.clone(),
                    code: (**code).clone(),
                };
                write!(f, "{inner} (language `{language}`)")
            }
            (InvalidCode::InState { state, code }, at) => {
                let inner = TemplateInvalid {
                    at: at.clone(),
                    code: (**code).clone(),
                };
                write!(f, "{inner} (state {state})")
            }
            (InvalidCode::CellsOverlap { a, b }, Location::View(view)) => {
                write!(f, "components `{a}` and `{b}` share a cell on {view}")
            }
            (InvalidCode::NotAllowedInSidebar { field }, Location::Component(id)) => write!(
                f,
                "`{}` is in the sidebar, which does not allow `{field}`",
                id.as_str()
            ),
            (InvalidCode::LockCannotBeDisabled, Location::Component(id)) => write!(
                f,
                "`{}` toggles the lock, so it cannot be disabled when locked",
                id.as_str()
            ),
            (
                code @ (InvalidCode::SequenceTooLong { .. }
                | InvalidCode::StepOutOfRange { .. }
                | InvalidCode::HoldNeedsOneChord { .. }
                | InvalidCode::TwoRunningActions
                | InvalidCode::StopOnKeyWithoutHold
                | InvalidCode::EveryTooShort { .. }
                | InvalidCode::NotAllowedInLoop { .. }
                | InvalidCode::RepeatWithGestures
                | InvalidCode::SequenceEndsWithWait
                | InvalidCode::SequenceTooSlow { .. }
                | InvalidCode::NotAllowedInSteps { .. }
                | InvalidCode::NotAllowedInGesture { .. }
                | InvalidCode::OnlyTap { .. }
                | InvalidCode::BadLanguage { .. }
                | InvalidCode::MissingEnglish { .. }
                | InvalidCode::TwoWaysToTranslate { .. }
                | InvalidCode::BadClockFormat(_)
                | InvalidCode::ParamNotForSource { .. }
                | InvalidCode::ShowWithRunningAction
                | InvalidCode::ShowOnPanelAction
                | InvalidCode::NothingToDoOrShow
                | InvalidCode::WidgetWithField { .. }
                | InvalidCode::WidgetParamNotUnderstood { .. }
                | InvalidCode::GestureWithoutTap
                | InvalidCode::ToggleWithoutTap
                | InvalidCode::RefreshNotForSource
                | InvalidCode::LanguageAddsATap { .. }
                | InvalidCode::StatesNotForSource { .. }
                | InvalidCode::ConditionNotForSource { .. }
                | InvalidCode::StateAddsATap
                | InvalidCode::PanelActionInState
                | InvalidCode::TapInPanelToggle),
                Location::Component(id),
            ) => write!(f, "`{}` {code}", id.as_str()),
            (code, Location::Named(part)) => write!(f, "{part} {code}"),
            (code, _) => std::fmt::Display::fmt(code, f),
        }
    }
}

impl std::error::Error for TemplateInvalid {}

/// The kind of condition a face takes when it cannot take `condition`:
/// `when` instead of `value`, and `value` instead of `when`.
pub fn other_condition(condition: &str) -> &'static str {
    if condition == "value" {
        "when"
    } else {
        "value"
    }
}

/// How a template writes the three app actions a gesture cannot fire.
pub fn app_name(action: &AppAction) -> &'static str {
    match action {
        AppAction::Quit => "app.quit",
        AppAction::ToggleLock => "app.toggle_lock",
        AppAction::ToggleMouseGuard => "app.toggle_mouse_guard",
        AppAction::Navigate(_) | AppAction::SwitchSidebarSide | AppAction::Launch(_) => {
            "a panel action"
        }
    }
}

/// A request the panel refuses at run time. Not an error for the user:
/// the host answers with the view unchanged. It reaches the host as
/// `PanelError::Blocked` through one mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The lock is engaged, and the lock blocks this gesture.
    #[error("lock engaged")]
    LockEngaged,
    /// A step before the first page or past the last one.
    #[error("no page beyond this one")]
    Edge,
    /// The pressed component is not in the view on screen. `press`
    /// refuses with it before anything is sent.
    #[error("the component is not on screen")]
    NotVisible,
    /// The press was made on a view that is no longer on screen. `press`
    /// refuses with it before anything is sent.
    #[error("the view on screen has changed")]
    StaleView,
    /// The page an action names is not in the template.
    #[error("the page is not available")]
    NotAvailable,
    /// A gesture the pressed button does not have, such as a long press on
    /// a button with only a tap. `press` refuses with it before anything is
    /// sent.
    #[error("the button has no such gesture")]
    NoGesture,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_completes_an_overlap() {
        let err = TemplateInvalid {
            at: Location::View(ViewKey::root(PageId::declared("p1").unwrap())),
            code: InvalidCode::CellsOverlap {
                a: "c".into(),
                b: "d".into(),
            },
        };
        assert_eq!(
            err.to_string(),
            "components `c` and `d` share a cell on page p1"
        );
    }

    #[test]
    fn a_component_names_the_button() {
        let sidebar = TemplateInvalid {
            at: Location::Component(ComponentId::new("lock")),
            code: InvalidCode::NotAllowedInSidebar { field: "sublabel" },
        };
        assert_eq!(
            sidebar.to_string(),
            "`lock` is in the sidebar, which does not allow `sublabel`"
        );
    }

    #[test]
    fn a_step_error_names_the_button() {
        let on = |code: InvalidCode| {
            TemplateInvalid {
                at: Location::Component(ComponentId::new("combo")),
                code,
            }
            .to_string()
        };
        for (code, text) in [
            (
                InvalidCode::SequenceTooLong { len: 17, max: 16 },
                "`combo` has 17 steps, more than 16",
            ),
            (
                InvalidCode::StepOutOfRange {
                    field: "wait_ms",
                    ms: 3001,
                },
                "`combo` has `wait_ms: 3001`; it must be from 1 to 3000",
            ),
            (
                InvalidCode::HoldNeedsOneChord { field: "hold_ms" },
                "`combo` holds a list of keys; `hold_ms` takes a single key or chord",
            ),
            (
                InvalidCode::HoldNeedsOneChord { field: "hold" },
                "`combo` holds a list of keys; `hold` takes a single key or chord",
            ),
            (
                InvalidCode::TwoRunningActions,
                "`combo` can have only one of `hold`, `loop` or `repeat`",
            ),
            (
                InvalidCode::StopOnKeyWithoutHold,
                "`combo` has `stop_on_key` but does not hold a key",
            ),
            (
                InvalidCode::EveryTooShort { ms: 5 },
                "`combo` repeats every 5 ms; the least is 10 ms",
            ),
            (
                InvalidCode::NotAllowedInLoop {
                    action: "app.next_page",
                },
                "`combo` cannot have `app.next_page` in its loop",
            ),
            (
                InvalidCode::RepeatWithGestures,
                "`combo` repeats while held, so it cannot have a long_press or a double_tap",
            ),
            (
                InvalidCode::SequenceEndsWithWait,
                "`combo` ends its steps with a wait, which does nothing",
            ),
            (
                InvalidCode::SequenceTooSlow {
                    ms: 3030,
                    max: 3000,
                },
                "`combo` takes 3030 ms, more than the 3000 ms a press may take",
            ),
            (
                InvalidCode::NotAllowedInSteps { action: "app.quit" },
                "`combo` cannot have `app.quit` in its steps",
            ),
            (
                InvalidCode::NotAllowedInGesture {
                    gesture: Gesture::LongPress,
                    action: AppAction::Quit,
                },
                "`combo` cannot have `app.quit` in its long_press",
            ),
            (
                InvalidCode::NotAllowedInGesture {
                    gesture: Gesture::LongPress,
                    action: AppAction::ToggleLock,
                },
                "`combo` cannot have `app.toggle_lock` in its long_press",
            ),
            (
                InvalidCode::NotAllowedInGesture {
                    gesture: Gesture::DoubleTap,
                    action: AppAction::ToggleMouseGuard,
                },
                "`combo` cannot have `app.toggle_mouse_guard` in its double_tap",
            ),
            (
                InvalidCode::OnlyTap {
                    gesture: Gesture::LongPress,
                },
                "`combo` takes only a tap, so it cannot have a long_press",
            ),
        ] {
            assert_eq!(on(code), text);
        }
        assert_eq!(
            DomainError::PressTooSlow {
                ms: 3030,
                max: 3000
            }
            .to_string(),
            "the press takes 3030 ms, more than the 3000 ms a press may take"
        );
    }

    #[test]
    fn a_show_error_names_the_button() {
        let on = |code: InvalidCode| {
            TemplateInvalid {
                at: Location::Component(ComponentId::new("x")),
                code,
            }
            .to_string()
        };
        for (code, text) in [
            (
                InvalidCode::ShowWithRunningAction,
                "`x` cannot `show` a source and `hold`, `loop` or `repeat`",
            ),
            (
                InvalidCode::ShowOnPanelAction,
                "`x` cannot `show` a source: its tap is a panel action",
            ),
            (
                InvalidCode::NothingToDoOrShow,
                "`x` neither fires anything nor shows a source",
            ),
            (
                InvalidCode::WidgetWithField { field: "show" },
                "`x` has a `widget`, which does not allow `show`",
            ),
            (
                InvalidCode::WidgetParamNotUnderstood {
                    param: "measure".into(),
                },
                "`x` gives its widget a `measure` that is not a whole number, `true`, `false` or an option",
            ),
            (
                InvalidCode::GestureWithoutTap,
                "`x` has a `long_press` or a `double_tap` and no tap",
            ),
            (
                InvalidCode::ToggleWithoutTap,
                "`x` shows `self.toggle` and has no tap to switch it",
            ),
            (
                InvalidCode::RefreshNotForSource,
                "`x` gives `every_ms` to `self.toggle`, which changes on a tap",
            ),
            (
                InvalidCode::LanguageAddsATap {
                    language: "es".into(),
                },
                "`x` has no tap and its language `es` gives one",
            ),
            (
                InvalidCode::BadClockFormat("hh:mm".into()),
                "`x` has the clock format `hh:mm`; it is written with HH, mm, ss, dd, MM, yyyy and `:`, `/`, `-`, `.` or a space",
            ),
            (
                InvalidCode::ParamNotForSource {
                    param: "unit",
                    source_name: "clock",
                },
                "`x` gives `unit` to `clock`, which does not take it",
            ),
            (
                InvalidCode::StatesNotForSource {
                    source_name: "clock",
                },
                "`x` has `states` for `clock`, which shows text",
            ),
            (
                InvalidCode::ConditionNotForSource {
                    condition: "when",
                    source_name: "self.toggle",
                },
                "`x` has a state with `when` for `self.toggle`, which takes `value`",
            ),
            (
                InvalidCode::ConditionNotForSource {
                    condition: "value",
                    source_name: "system.cpu",
                },
                "`x` has a state with `value` for `system.cpu`, which takes `when`",
            ),
            (
                InvalidCode::StateAddsATap,
                "`x` has a state with a tap and no tap of its own",
            ),
            (
                InvalidCode::PanelActionInState,
                "`x` has a state whose tap is a panel action; a state only sends keys",
            ),
            (
                InvalidCode::InState {
                    state: 1,
                    code: Box::new(InvalidCode::TapInPanelToggle),
                },
                "`x` has a state with a tap of its own; its tap is always the same (state 1)",
            ),
            (
                InvalidCode::InState {
                    state: 2,
                    code: Box::new(InvalidCode::SequenceTooSlow {
                        ms: 3030,
                        max: 3000,
                    }),
                },
                "`x` takes 3030 ms, more than the 3000 ms a press may take (state 2)",
            ),
        ] {
            assert_eq!(on(code), text);
        }
    }

    #[test]
    fn a_code_alone_is_on_the_template() {
        let err = TemplateInvalid::from(InvalidCode::MacroTooLong { len: 17, max: 16 });
        assert_eq!(err.at, Location::Template);
        assert_eq!(err.to_string(), "macro too long: 17 steps, max 16");
    }

    #[test]
    fn a_reference_is_written_as_the_template_writes_it() {
        for (code, text) in [
            (
                InvalidCode::InvalidPageReference(PageId::declared("p5").unwrap()),
                "invalid page reference: p5",
            ),
            (
                InvalidCode::InvalidPageReference(PageId::declared("boss").unwrap()),
                "invalid page reference: boss",
            ),
            (
                InvalidCode::InvalidFolderReference(FolderId::new("raid").unwrap()),
                "invalid folder reference: raid",
            ),
        ] {
            assert_eq!(TemplateInvalid::from(code).to_string(), text);
        }
    }
}
