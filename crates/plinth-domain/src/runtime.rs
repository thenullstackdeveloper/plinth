//! `RuntimeState`: the **single mutable entity** of the domain. Root of the
//! second aggregate. Where the panel is, the lock, the sidebar side, toggles.

use std::collections::HashMap;

use crate::action::AppAction;
use crate::error::Refusal;
use crate::key::SidebarSide;
use crate::nav::{DeckIndex, NavState, NavTransition};
use crate::template::ComponentId;
use crate::view::PageId;

/// Mutable state of the running panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeState {
    nav: NavState,
    locked: bool,
    sidebar_side: SidebarSide,
    toggles: HashMap<ComponentId, bool>,
}

impl RuntimeState {
    /// Unlocked, on `sidebar_side`, at `home` of the root deck.
    pub fn new(sidebar_side: SidebarSide, home: PageId) -> Self {
        Self {
            nav: NavState::new(home),
            locked: false,
            sidebar_side,
            toggles: HashMap::new(),
        }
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

    pub fn toggle_state(&self, id: &ComponentId) -> bool {
        self.toggles.get(id).copied().unwrap_or(false)
    }

    /// The one lock gate: while locked, no navigation and no quit, so a tap
    /// in the middle of a fight cannot move or close the panel. The lock
    /// itself and the sidebar side are always permitted.
    pub fn permits(&self, action: &AppAction) -> Result<(), Refusal> {
        match action {
            AppAction::Navigate(_) | AppAction::Quit => {
                if self.locked {
                    Err(Refusal::LockEngaged)
                } else {
                    Ok(())
                }
            }
            AppAction::ToggleLock | AppAction::SwitchSidebarSide => Ok(()),
        }
    }

    /// Whether `apply` would accept `action`.
    pub fn can(&self, action: &AppAction, decks: &impl DeckIndex) -> bool {
        self.permits(action).is_ok()
            && match action {
                AppAction::Navigate(intent) => self.nav.can(intent, decks),
                AppAction::ToggleLock | AppAction::SwitchSidebarSide | AppAction::Quit => true,
            }
    }

    /// `permits` first, then the action. `ToggleLock`, `SwitchSidebarSide`
    /// and `Quit` give `NavTransition::None`; the host ends the app on a
    /// permitted `Quit`. A refusal changes nothing.
    pub fn apply(
        &mut self,
        action: &AppAction,
        decks: &impl DeckIndex,
    ) -> Result<NavTransition, Refusal> {
        self.permits(action)?;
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
            AppAction::Quit => Ok(NavTransition::None),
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

    /// Flips a toggle's state and returns the **new** state.
    pub fn flip_toggle(&mut self, id: &ComponentId) -> bool {
        let entry = self.toggles.entry(id.clone()).or_insert(false);
        *entry = !*entry;
        *entry
    }
}
