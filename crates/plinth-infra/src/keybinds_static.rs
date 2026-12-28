//! `GameKeybindProvider` backed by a fixed table: each action maps to a known
//! key binding. It lets a game be driven through `press` before its
//! real keybind configuration is read.

use std::collections::HashMap;

use plinth_application::{GameKeybindProvider, ProviderError, ResolveError};
#[cfg(any(test, feature = "testing"))]
use plinth_domain::ScanCode;
use plinth_domain::{ActionCatalog, ActionId, GameAction, KeyBinding};

/// An action table fixed when Plinth is built. The application starts with
/// [`StaticKeybindProvider::none`]: no game has its actions here yet.
pub struct StaticKeybindProvider {
    bindings: HashMap<ActionId, KeyBinding>,
}

impl StaticKeybindProvider {
    pub fn new(bindings: Vec<(ActionId, KeyBinding)>) -> Self {
        Self {
            bindings: bindings.into_iter().collect(),
        }
    }

    /// No action of any game: a template that names one is refused.
    pub fn none() -> Self {
        Self::new(Vec::new())
    }

    /// Two actions of a game that does not exist, to test what Plinth does
    /// with the actions of a real one.
    #[cfg(any(test, feature = "testing"))]
    pub fn demo() -> Self {
        Self::new(
            [
                ("demo.open_map", ScanCode(50)),
                ("demo.open_bags", ScanCode(48)),
            ]
            .into_iter()
            .map(|(id, key)| (ActionId::new(id), KeyBinding::single_press(key)))
            .collect(),
        )
    }
}

impl GameKeybindProvider for StaticKeybindProvider {
    fn resolve(&self, action: &GameAction) -> Result<KeyBinding, ResolveError> {
        self.bindings
            .get(&action.0)
            .cloned()
            .ok_or_else(|| ResolveError::NotBound(action.clone()))
    }

    fn refresh(&mut self) -> Result<(), ProviderError> {
        Ok(())
    }

    fn catalog(&self) -> ActionCatalog {
        ActionCatalog::from_actions(self.bindings.keys().cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(id: &str) -> GameAction {
        GameAction(ActionId::new(id))
    }

    #[test]
    fn each_action_resolves_to_its_own_key() {
        let provider = StaticKeybindProvider::demo();
        for (id, code) in [("demo.open_map", 50), ("demo.open_bags", 48)] {
            assert_eq!(
                provider.resolve(&action(id)).unwrap(),
                KeyBinding::single_press(ScanCode(code)),
                "{id}"
            );
        }
    }

    #[test]
    fn unknown_action_is_not_bound() {
        let provider = StaticKeybindProvider::demo();
        assert!(matches!(
            provider.resolve(&action("demo.nope")),
            Err(ResolveError::NotBound(_))
        ));
    }

    #[test]
    fn catalog_lists_the_table() {
        let catalog = StaticKeybindProvider::demo().catalog();
        assert!(catalog.contains(&ActionId::new("demo.open_map")));
        assert!(!catalog.contains(&ActionId::new("demo.nope")));
    }

    #[test]
    fn the_application_starts_with_no_action_of_any_game() {
        let provider = StaticKeybindProvider::none();
        assert!(provider.bindings.is_empty());
        for id in ["demo.open_map", "wow.world_map"] {
            assert!(!provider.catalog().contains(&ActionId::new(id)), "{id}");
            assert!(provider.resolve(&action(id)).is_err(), "{id}");
        }
    }
}
