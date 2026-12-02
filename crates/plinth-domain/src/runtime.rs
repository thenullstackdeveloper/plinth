//! `RuntimeState`: the **single mutable entity** of the domain. Root of the
//! second aggregate. Current page, lock, toggles.

use std::collections::HashMap;

use crate::error::Refusal;
use crate::key::SidebarSide;
use crate::template::ComponentId;

/// Navigation direction between pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDirection {
    Next,
    Prev,
}

/// Mutable state of the running panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeState {
    current_page: usize,
    locked: bool,
    sidebar_side: SidebarSide,
    toggles: HashMap<ComponentId, bool>,
}

impl RuntimeState {
    pub fn new(sidebar_side: SidebarSide) -> Self {
        Self {
            current_page: 0,
            locked: false,
            sidebar_side,
            toggles: HashMap::new(),
        }
    }

    pub fn current_page(&self) -> usize {
        self.current_page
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

    /// Navigates one page. **Invariant:** rejected while the lock is engaged
    /// (checked first), and never leaves the range `[0, page_count)`: a step
    /// before the first page or past the last one is an `Edge`.
    pub fn navigate(&mut self, dir: NavDirection, page_count: usize) -> Result<(), Refusal> {
        if self.locked {
            return Err(Refusal::LockEngaged);
        }
        match dir {
            NavDirection::Prev if self.current_page == 0 => Err(Refusal::Edge),
            NavDirection::Next if self.current_page + 1 >= page_count => Err(Refusal::Edge),
            NavDirection::Prev => {
                self.current_page -= 1;
                Ok(())
            }
            NavDirection::Next => {
                self.current_page += 1;
                Ok(())
            }
        }
    }

    /// Jumps to a specific page. The lock is checked first; a page the
    /// template does not have is `NotAvailable`.
    pub fn go_to(&mut self, idx: usize, page_count: usize) -> Result<(), Refusal> {
        if self.locked {
            return Err(Refusal::LockEngaged);
        }
        if idx >= page_count {
            return Err(Refusal::NotAvailable);
        }
        self.current_page = idx;
        Ok(())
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
