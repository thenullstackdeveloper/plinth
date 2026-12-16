//! The `Action` type and its categories, separated by design.
//!
//! Non-negotiable security rule (see `docs/architecture.md`, security boundary):
//! **there is no `Raw(String)` variant**. "Run an arbitrary command" is
//! *unrepresentable* in the type system. A malicious template cannot describe
//! anything outside this closed catalog. A template may name a launcher
//! ([`AppAction::Launch`]), never a path or a command: what a name opens is
//! defined by the user or shipped by Plinth, outside every template.

use std::fmt;
use std::time::Duration;

use crate::key::KeyMacro;
use crate::nav::NavIntent;
use crate::step::Sequence;
use crate::view::{FolderId, PageId};

/// Opaque semantic identifier of a game action (e.g. `"v_target_lock"`).
/// **The domain does not interpret it**: it is game-agnostic. The legality of an
/// `ActionId` is decided by [`crate::catalog::ActionCatalog`], whose
/// game-specific contents are injected from infra.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ActionId(String);

impl ActionId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ActionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The name a template gives a launcher (`app.launch:discord`): 1 to 32
/// characters, lower-case letters, digits, `_` and `-`, starting with a
/// letter or a digit. Only a name: what it opens is the launcher's, defined
/// outside the template.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LauncherName(String);

impl LauncherName {
    /// The most characters a name has.
    pub const MAX_LEN: usize = 32;

    /// `name` as a launcher name, or `None` if it is not one.
    pub fn new(name: &str) -> Option<Self> {
        let mut chars = name.chars();
        let first = chars.next()?;
        let valid_first = first.is_ascii_lowercase() || first.is_ascii_digit();
        let valid_rest =
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
        (valid_first && valid_rest && name.len() <= Self::MAX_LEN).then(|| Self(name.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LauncherName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The app's own actions. A **closed** enum: they live inside the engine and are
/// safe by definition — they never touch the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppAction {
    /// A move through the pages and folders; refused while locked.
    Navigate(NavIntent),
    ToggleLock,
    SwitchSidebarSide,
    /// Keep the mouse off the panel, or let it in again. The engine only
    /// reports it; the host flips and saves the setting.
    ToggleMouseGuard,
    /// Close the panel. The engine only reports it; the host closes the app.
    Quit,
    /// Open the launcher of that name. The engine only reports it; the
    /// host opens it, once the panel is let go.
    Launch(LauncherName),
}

impl AppAction {
    /// Reserved identifiers a template uses to reference an app action. The
    /// catalog recognizes them before game actions. `GoToPage`,
    /// `OpenFolder` and `Launch` are not listed here because they carry a
    /// parameter (parsed by the catalog).
    pub fn from_reserved(raw: &str) -> Option<Self> {
        match raw {
            "app.next_page" => Some(AppAction::Navigate(NavIntent::NextPage)),
            "app.prev_page" => Some(AppAction::Navigate(NavIntent::PrevPage)),
            "app.back" => Some(AppAction::Navigate(NavIntent::Back)),
            "app.home" => Some(AppAction::Navigate(NavIntent::Home)),
            "app.toggle_lock" => Some(AppAction::ToggleLock),
            "app.switch_sidebar" => Some(AppAction::SwitchSidebarSide),
            "app.toggle_mouse_guard" => Some(AppAction::ToggleMouseGuard),
            "app.quit" => Some(AppAction::Quit),
            _ => None,
        }
    }

    /// How a template writes it, without the page, the folder or the
    /// launcher it names: `app.next_page`, `app.go_to_page`,
    /// `app.open_folder`, `app.launch`, ….
    pub fn reserved_name(&self) -> &'static str {
        match self {
            AppAction::Navigate(NavIntent::NextPage) => "app.next_page",
            AppAction::Navigate(NavIntent::PrevPage) => "app.prev_page",
            AppAction::Navigate(NavIntent::GoToPage(_)) => "app.go_to_page",
            AppAction::Navigate(NavIntent::OpenFolder(_)) => "app.open_folder",
            AppAction::Navigate(NavIntent::Back) => "app.back",
            AppAction::Navigate(NavIntent::Home) => "app.home",
            AppAction::ToggleLock => "app.toggle_lock",
            AppAction::SwitchSidebarSide => "app.switch_sidebar",
            AppAction::ToggleMouseGuard => "app.toggle_mouse_guard",
            AppAction::Quit => "app.quit",
            AppAction::Launch(_) => "app.launch",
        }
    }
}

/// Game action: a semantic identifier that will be resolved to keys via the
/// `GameKeybindProvider`. The payload is opaque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameAction(pub ActionId);

impl fmt::Display for GameAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// What a gesture starts and its button runs over and over, away from the
/// press, until the next gesture of the same button (`loop:`): its `body`
/// is sent, and the next round starts `every` after the start of the one
/// before, or as soon as it ends if it took longer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopAction {
    /// What one round sends: keys, game actions and waits.
    /// `TemplateBuilder::build` refuses a panel step and a body that takes
    /// longer than `limits::MAX_PLAN`.
    pub body: Sequence,
    /// From the start of one round to the start of the next.
    /// `TemplateBuilder::build` refuses one under [`LoopAction::MIN_EVERY`].
    pub every: Duration,
}

impl LoopAction {
    /// The least time from the start of one round to the start of the next.
    pub const MIN_EVERY: Duration = Duration::from_millis(10);
}

/// Keys a button sends while the finger or the mouse stays on it
/// (`repeat:`): its `keys` go out as the pointer goes down
/// ([`crate::gesture::Gesture::Down`]) and again `every` after the start of
/// the time before, until the pointer lifts, leaves the button or is
/// cancelled. A plain tap, such as Enter or Space, sends them once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatAction {
    /// What each time sends, as a button's `keys`.
    pub keys: KeyMacro,
    /// From the start of one time to the start of the next.
    /// `TemplateBuilder::build` refuses one under [`LoopAction::MIN_EVERY`].
    pub every: Duration,
}

/// What a button does: an app action, a game action, literal keys, a
/// sequence of steps, a key held down, a loop, or keys repeated while held. Each step does exactly one thing: an app step never
/// injects keys and a key step never mutates state (enforced by `press` in
/// the application layer); a sequence may combine both kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    App(AppAction),
    /// A semantic game action, resolved to keys by the game's provider.
    Game(GameAction),
    /// Literal keys written in the template (`shift+1`, `[c, b]`): sent as
    /// they are, without a catalog or a provider, through
    /// `KeyBinding::from_macro`. Still nothing but key codes.
    Keys(KeyMacro),
    /// A button's `steps`: keys, game actions, panel actions and waits in
    /// order, as one press.
    Sequence(Sequence),
    /// A key a gesture presses and leaves down (`hold: "w"`) until the next
    /// gesture of the same button lets it go. `TemplateBuilder::build`
    /// refuses a list: only a single key or chord is held.
    Hold(KeyMacro),
    /// A loop a gesture starts and the next gesture of the same button
    /// stops (`loop:`), run away from the press.
    Loop(LoopAction),
    /// Keys sent while the pointer stays on the button (`repeat:`), run
    /// away from the press. `TemplateBuilder::build` keeps it to a button
    /// with only a tap.
    Repeat(RepeatAction),
}

/// Something an action points to elsewhere in the template. Every kind of
/// reference is a variant, so the builder's check cannot miss one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ref<'a> {
    Page(&'a PageId),
    Folder(&'a FolderId),
}

impl Action {
    /// What the action points to, in the order it names them: for a
    /// sequence, what each of its steps points to. Empty for an action that
    /// points to nothing.
    pub fn references(&self) -> impl Iterator<Item = Ref<'_>> + '_ {
        let (own, steps) = match self {
            Action::App(app) => (app_reference(app), None),
            Action::Sequence(sequence) => (None, Some(sequence.apps())),
            Action::Loop(looped) => (None, Some(looped.body.apps())),
            Action::Game(_) | Action::Keys(_) | Action::Hold(_) | Action::Repeat(_) => (None, None),
        };
        own.into_iter()
            .chain(steps.into_iter().flatten().filter_map(app_reference))
    }
}

/// What an app action points to, if anything.
fn app_reference(app: &AppAction) -> Option<Ref<'_>> {
    match app {
        AppAction::Navigate(intent) => match intent {
            NavIntent::GoToPage(page) => Some(Ref::Page(page)),
            NavIntent::OpenFolder(folder) => Some(Ref::Folder(folder)),
            NavIntent::NextPage | NavIntent::PrevPage | NavIntent::Back | NavIntent::Home => None,
        },
        AppAction::ToggleLock
        | AppAction::SwitchSidebarSide
        | AppAction::ToggleMouseGuard
        | AppAction::Quit
        | AppAction::Launch(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::{KeyChord, ScanCode};
    use crate::step::{Sequence, Step};

    #[test]
    fn references_name_what_each_action_points_to() {
        let raid = FolderId::new("raid").unwrap();
        let page = PageId::declared("p2").unwrap();
        let navigate = |intent: NavIntent| Action::App(AppAction::Navigate(intent));
        let rows: Vec<(Action, Vec<Ref<'_>>)> = vec![
            (navigate(NavIntent::NextPage), vec![]),
            (navigate(NavIntent::PrevPage), vec![]),
            (
                navigate(NavIntent::GoToPage(PageId::declared("p2").unwrap())),
                vec![Ref::Page(&page)],
            ),
            (
                navigate(NavIntent::OpenFolder(raid.clone())),
                vec![Ref::Folder(&raid)],
            ),
            (navigate(NavIntent::Back), vec![]),
            (navigate(NavIntent::Home), vec![]),
            (Action::App(AppAction::ToggleLock), vec![]),
            (Action::App(AppAction::SwitchSidebarSide), vec![]),
            (Action::App(AppAction::ToggleMouseGuard), vec![]),
            (Action::App(AppAction::Quit), vec![]),
            (Action::Game(GameAction(ActionId::new("v_eject"))), vec![]),
            (
                Action::Keys(KeyMacro::new(vec![KeyChord::single(ScanCode(2))]).unwrap()),
                vec![],
            ),
            (
                Action::Hold(KeyMacro::new(vec![KeyChord::single(ScanCode(17))]).unwrap()),
                vec![],
            ),
            (
                Action::Loop(LoopAction {
                    body: Sequence::new(vec![Step::Keys {
                        keys: KeyMacro::new(vec![KeyChord::single(ScanCode(17))]).unwrap(),
                        hold: Duration::ZERO,
                    }])
                    .unwrap(),
                    every: Duration::from_millis(100),
                }),
                vec![],
            ),
            (
                Action::Repeat(RepeatAction {
                    keys: KeyMacro::new(vec![KeyChord::single(ScanCode(17))]).unwrap(),
                    every: Duration::from_millis(100),
                }),
                vec![],
            ),
        ];
        for (action, expected) in &rows {
            assert_eq!(
                action.references().collect::<Vec<_>>(),
                *expected,
                "{action:?}"
            );
        }
    }

    #[test]
    fn every_reserved_name_reads_back() {
        for name in [
            "app.next_page",
            "app.prev_page",
            "app.back",
            "app.home",
            "app.toggle_lock",
            "app.switch_sidebar",
            "app.toggle_mouse_guard",
            "app.quit",
        ] {
            let app = AppAction::from_reserved(name).unwrap();
            assert_eq!(app.reserved_name(), name);
        }
        let page = PageId::declared("p2").unwrap();
        let folder = FolderId::new("raid").unwrap();
        assert_eq!(
            AppAction::Navigate(NavIntent::GoToPage(page)).reserved_name(),
            "app.go_to_page"
        );
        assert_eq!(
            AppAction::Navigate(NavIntent::OpenFolder(folder)).reserved_name(),
            "app.open_folder"
        );
    }

    #[test]
    fn references_name_every_step() {
        let spells = PageId::declared("spells").unwrap();
        let tools = FolderId::new("tools").unwrap();
        let navigate = |intent: NavIntent| Step::App(AppAction::Navigate(intent));
        let sequence = Action::Sequence(
            Sequence::new(vec![
                navigate(NavIntent::GoToPage(spells.clone())),
                Step::Game(GameAction(ActionId::new("v_map"))),
                navigate(NavIntent::NextPage),
                navigate(NavIntent::OpenFolder(tools.clone())),
            ])
            .unwrap(),
        );
        assert_eq!(
            sequence.references().collect::<Vec<_>>(),
            vec![Ref::Page(&spells), Ref::Folder(&tools)]
        );
    }
}
