//! `RuntimeState`: the **single mutable entity** of the domain. Root of the
//! second aggregate. Where the panel is, the lock, the sidebar side, what
//! the buttons keep running and the last reading of what they show.

use std::collections::BTreeMap;

use crate::action::{Action, AppAction};
use crate::error::Refusal;
use crate::key::{KeyChord, SidebarSide};
use crate::nav::{DeckIndex, NavState, NavTransition};
use crate::show::Reading;
use crate::template::ComponentId;
use crate::view::PageId;
use crate::widget::{WidgetAnswer, WidgetAsk};

/// What a button keeps running after the gesture that started it, until
/// the next gesture of the same button, the lock, a new template or the end
/// of Plinth stops it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
    /// `chord` is down: its modifiers, then its key. `missed` counts the
    /// readings in a row that saw its key up.
    Holding { chord: KeyChord, missed: u8 },
    /// A loop sends its body over and over.
    Looping,
    /// A repeat sends its keys while the finger stays on the button.
    Repeating,
}

/// What the lock does to one gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockRule {
    Blocks,
    Allows,
}

impl LockRule {
    /// The rule of a button that does not say: what the lock did before
    /// templates could choose. Keys, a held key, a loop, a repeat and game
    /// actions go through it; for an
    /// app action, as [`LockRule::default_for_app`]; a sequence is blocked
    /// if one of its steps navigates, and goes through if not.
    pub fn default_for(action: &Action) -> LockRule {
        match action {
            Action::App(app) => LockRule::default_for_app(app),
            Action::Game(_)
            | Action::Keys(_)
            | Action::Hold(_)
            | Action::Loop(_)
            | Action::Repeat(_) => LockRule::Allows,
            Action::Sequence(sequence) => {
                if sequence
                    .apps()
                    .any(|app| matches!(app, AppAction::Navigate(_)))
                {
                    LockRule::Blocks
                } else {
                    LockRule::Allows
                }
            }
        }
    }

    /// The rule of an app action that does not say: navigation, quit and
    /// opening a launcher are blocked, the lock itself, the sidebar side and
    /// the mouse guard are not.
    pub fn default_for_app(action: &AppAction) -> LockRule {
        match action {
            AppAction::Navigate(_) | AppAction::Quit | AppAction::Launch(_) => LockRule::Blocks,
            AppAction::ToggleLock | AppAction::SwitchSidebarSide | AppAction::ToggleMouseGuard => {
                LockRule::Allows
            }
        }
    }
}

/// Mutable state of the running panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeState {
    nav: NavState,
    locked: bool,
    sidebar_side: SidebarSide,
    /// What each button keeps running, by its id.
    active: BTreeMap<ComponentId, Activity>,
    /// The last reading of the source each button shows, by its id.
    readings: BTreeMap<ComponentId, Reading>,
    /// What the brain of the widget of each button was last asked, and what it
    /// answered, by its id.
    widgets: BTreeMap<ComponentId, (WidgetAsk, WidgetAnswer)>,
}

impl RuntimeState {
    /// Unlocked, on `sidebar_side`, at `home` of the root deck, with nothing
    /// running and nothing read.
    pub fn new(sidebar_side: SidebarSide, home: PageId) -> Self {
        Self {
            nav: NavState::new(home),
            locked: false,
            sidebar_side,
            active: BTreeMap::new(),
            readings: BTreeMap::new(),
            widgets: BTreeMap::new(),
        }
    }

    /// The same place, side and states of the buttons that have two, with
    /// nothing running, unlocked and nothing read of the system: how a
    /// template that leaves the panel is remembered.
    pub fn at_rest(&self) -> Self {
        let is_state = |reading: &Reading| matches!(reading, Reading::Toggle(_));
        Self {
            nav: self.nav.clone(),
            locked: false,
            sidebar_side: self.sidebar_side,
            active: BTreeMap::new(),
            readings: self
                .readings
                .iter()
                .filter(|(_, reading)| is_state(reading))
                .map(|(id, reading)| (id.clone(), reading.clone()))
                .collect(),
            widgets: BTreeMap::new(),
        }
    }

    /// The same, with the sidebar on `side`.
    pub fn on_side(mut self, side: SidebarSide) -> Self {
        self.sidebar_side = side;
        self
    }

    /// The last reading of the source `id` shows, if it was read.
    pub fn reading(&self, id: &ComponentId) -> Option<&Reading> {
        self.readings.get(id)
    }

    /// The last reading of every button that was read, by its id.
    pub fn readings(&self) -> &BTreeMap<ComponentId, Reading> {
        &self.readings
    }

    /// Takes `reading` as the last reading of the source `id` shows, in
    /// place of the one before.
    pub fn set_reading(&mut self, id: ComponentId, reading: Reading) {
        self.readings.insert(id, reading);
    }

    /// What the brain of each widget was last asked, and what it answered, by
    /// the id of its button.
    pub fn widgets(&self) -> &BTreeMap<ComponentId, (WidgetAsk, WidgetAnswer)> {
        &self.widgets
    }

    /// Takes `answer` as what the brain of the widget of `id` says to `ask`, in
    /// place of the one before.
    pub fn set_widget(&mut self, id: ComponentId, ask: WidgetAsk, answer: WidgetAnswer) {
        self.widgets.insert(id, (ask, answer));
    }

    /// Forgets what the brain of the widget of `id` said, so its button shows no
    /// value. Returns whether there was something to forget.
    pub fn forget_widget(&mut self, id: &ComponentId) -> bool {
        self.widgets.remove(id).is_some()
    }

    /// Switches the state of the button `id` that shows `self.toggle`:
    /// from `off`, or no state yet, to `on`, and from `on` back to `off`.
    pub fn switch_toggle(&mut self, id: &ComponentId) {
        let on = self.readings.get(id) == Some(&Reading::Toggle(true));
        self.readings.insert(id.clone(), Reading::Toggle(!on));
    }

    /// What the buttons keep running, by their ids.
    pub fn active(&self) -> &BTreeMap<ComponentId, Activity> {
        &self.active
    }

    /// Takes note that `id` keeps `activity` running, in place of what it
    /// ran before.
    pub fn set_active(&mut self, id: ComponentId, activity: Activity) {
        self.active.insert(id, activity);
    }

    /// Forgets what `id` kept running, and gives it back.
    pub fn clear_active(&mut self, id: &ComponentId) -> Option<Activity> {
        self.active.remove(id)
    }

    pub fn nav(&self) -> &NavState {
        &self.nav
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn sidebar_side(&self) -> SidebarSide {
        self.sidebar_side
    }

    /// Whether the lock lets through a gesture with `rule`: always while
    /// unlocked, and only an `Allows` while locked. The one place the lock
    /// decides.
    pub fn lock_allows(&self, rule: LockRule) -> bool {
        !self.locked || rule == LockRule::Allows
    }

    /// The one lock gate: while locked, an action whose `rule` is `Blocks`
    /// is refused, so a tap in the middle of a fight cannot do what the
    /// template locked. The lock itself is always permitted, whatever its
    /// rule, so the panel can always be unlocked.
    pub fn permits(&self, action: &AppAction, rule: LockRule) -> Result<(), Refusal> {
        match action {
            AppAction::ToggleLock => Ok(()),
            AppAction::Navigate(_)
            | AppAction::SwitchSidebarSide
            | AppAction::ToggleMouseGuard
            | AppAction::Quit
            | AppAction::Launch(_) => {
                if self.lock_allows(rule) {
                    Ok(())
                } else {
                    Err(Refusal::LockEngaged)
                }
            }
        }
    }

    /// Whether `apply` would accept `action` with `rule`.
    pub fn can(&self, action: &AppAction, decks: &impl DeckIndex, rule: LockRule) -> bool {
        self.permits(action, rule).is_ok()
            && match action {
                AppAction::Navigate(intent) => self.nav.can(intent, decks),
                AppAction::ToggleLock
                | AppAction::SwitchSidebarSide
                | AppAction::ToggleMouseGuard
                | AppAction::Quit
                | AppAction::Launch(_) => true,
            }
    }

    /// `permits` with `rule` first, then the action. `ToggleLock`,
    /// `SwitchSidebarSide`, `ToggleMouseGuard`, `Quit` and `Launch` give
    /// `NavTransition::None`; the host flips the mouse guard on a permitted
    /// `ToggleMouseGuard`, ends the app on a permitted `Quit` and opens the
    /// launcher of a permitted `Launch`. A refusal changes nothing.
    pub fn apply(
        &mut self,
        action: &AppAction,
        decks: &impl DeckIndex,
        rule: LockRule,
    ) -> Result<NavTransition, Refusal> {
        self.permits(action, rule)?;
        match action {
            AppAction::Navigate(intent) => self.nav.apply(intent, decks),
            AppAction::ToggleLock => {
                self.toggle_lock();
                Ok(NavTransition::None)
            }
            AppAction::SwitchSidebarSide => {
                self.switch_sidebar();
                Ok(NavTransition::None)
            }
            AppAction::ToggleMouseGuard | AppAction::Quit | AppAction::Launch(_) => {
                Ok(NavTransition::None)
            }
        }
    }

    /// Toggles the lock. Never fails: locking/unlocking is always legal.
    pub fn toggle_lock(&mut self) {
        self.locked = !self.locked;
    }

    /// Switches the sidebar side. Always legal.
    pub fn switch_sidebar(&mut self) {
        self.sidebar_side = self.sidebar_side.flip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::ScanCode;
    use crate::nav::NavIntent;
    use crate::view::{DeckId, FolderId};

    #[test]
    fn a_toggle_switches_from_off_to_on_and_back() {
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::declared("p0").unwrap());
        let id = ComponentId::new("full_screen");
        let other = ComponentId::new("other");
        // No state yet is off: it switches on.
        assert_eq!(state.reading(&id), None);
        state.switch_toggle(&id);
        assert_eq!(state.reading(&id), Some(&Reading::Toggle(true)));
        state.switch_toggle(&id);
        assert_eq!(state.reading(&id), Some(&Reading::Toggle(false)));
        state.switch_toggle(&id);
        assert_eq!(state.reading(&id), Some(&Reading::Toggle(true)));
        // Only its own.
        assert_eq!(state.reading(&other), None);
    }

    /// The pages `p0` and `p1`, and the folder `f` with two of its own.
    struct Decks {
        root: [PageId; 2],
        folder: [PageId; 2],
    }

    impl DeckIndex for Decks {
        fn page_count(&self, deck: &DeckId) -> usize {
            match deck {
                DeckId::Root => self.root.len(),
                DeckId::Folder(_) => self.folder.len(),
            }
        }

        fn page_at(&self, deck: &DeckId, position: usize) -> Option<&PageId> {
            match deck {
                DeckId::Root => self.root.get(position),
                DeckId::Folder(_) => self.folder.get(position),
            }
        }
    }

    #[test]
    fn at_rest_keeps_the_place_and_forgets_what_runs() {
        let page = |id: &str| PageId::declared(id).unwrap();
        let decks = Decks {
            root: [page("p0"), page("p1")],
            folder: [page("f0"), page("f1")],
        };
        let mut state = RuntimeState::new(SidebarSide::Left, page("p0"));
        for intent in [
            NavIntent::NextPage,
            NavIntent::OpenFolder(FolderId::new("f").unwrap()),
            NavIntent::NextPage,
        ] {
            let action = AppAction::Navigate(intent);
            state.apply(&action, &decks, LockRule::Blocks).unwrap();
        }
        let id = ComponentId::new;
        for (button, reading) in [
            ("on", Reading::Toggle(true)),
            ("off", Reading::Toggle(false)),
            ("cpu", Reading::Percent(90)),
            ("memory", Reading::Gigabytes { tenths: 123 }),
            ("broken", Reading::Unavailable),
        ] {
            state.set_reading(id(button), reading);
        }
        let chord = KeyChord::single(ScanCode(17));
        state.set_active(id("run"), Activity::Holding { chord, missed: 1 });
        state.set_active(id("farm"), Activity::Looping);
        state.set_active(id("zoom"), Activity::Repeating);
        state.toggle_lock();

        let mut rest = state.at_rest();

        assert!(!rest.is_locked());
        assert_eq!(rest.active(), &BTreeMap::new());
        assert_eq!(
            rest.readings(),
            &BTreeMap::from([
                (id("on"), Reading::Toggle(true)),
                (id("off"), Reading::Toggle(false)),
            ])
        );
        assert_eq!(rest.sidebar_side(), SidebarSide::Left);
        // The page of the folder on screen, and the one under it.
        assert_eq!(rest.nav(), state.nav());
        assert_eq!(rest.nav().current().to_wire(), "f/f1");
        let back = AppAction::Navigate(NavIntent::Back);
        rest.apply(&back, &decks, LockRule::Blocks).unwrap();
        assert_eq!(rest.nav().current().to_wire(), "root/p1");
    }

    #[test]
    fn a_widget_keeps_its_last_answer_until_the_template_leaves() {
        use crate::testing::{choice, values, word};
        use crate::widget::{Level, Readings, WidgetName, WidgetValue};

        let mut state = RuntimeState::new(SidebarSide::Right, PageId::declared("p0").unwrap());
        assert_eq!(state.widgets(), &BTreeMap::new());
        let said = |cpu: u8| {
            let ask = WidgetAsk {
                name: WidgetName::new("performance-meter").unwrap(),
                params: values(&[("measure", choice("cpu"))]),
                settings: values(&[]),
                readings: Readings {
                    cpu: Some(cpu),
                    memory: None,
                },
            };
            let answer = WidgetAnswer {
                value: Some(WidgetValue::Percent(cpu)),
                level: Level::Ok,
                numbers: BTreeMap::from([(word("fill"), i32::from(cpu))]),
            };
            (ask, answer)
        };
        let id = ComponentId::new("cpu");
        for cpu in [46, 74] {
            let (ask, answer) = said(cpu);
            state.set_widget(id.clone(), ask, answer);
        }
        assert_eq!(state.widgets(), &BTreeMap::from([(id, said(74))]));
        // It is read of the system, so it is old when the template comes back.
        assert_eq!(state.at_rest().widgets(), &BTreeMap::new());
    }
}
