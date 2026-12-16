//! Navigation: where the panel is and how it moves.
//!
//! A [`NavState`] is the page of the root deck and the folders open over
//! it. A move is a [`NavIntent`]; [`NavState::apply`] either makes it and
//! says what it did ([`NavTransition`], for the host to animate) or refuses
//! it and changes nothing. The decks it moves through are a [`DeckIndex`].

use std::cmp::Ordering;

use crate::error::Refusal;
use crate::view::{DeckId, FolderId, PageId, ViewKey};

/// Where a navigation wants to go. A template names it through an app
/// action; the host through a swipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavIntent {
    NextPage,
    PrevPage,
    /// A page of the root deck. Leaves every open folder.
    GoToPage(PageId),
    OpenFolder(FolderId),
    Back,
    Home,
}

/// What a navigation did, for the host to animate. `None`: nothing moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTransition {
    None,
    Next,
    Prev,
    Push,
    Pop,
    Replace,
}

/// The decks a navigation moves through. A deck is never empty, so a
/// count of 0 means there is no such deck.
pub trait DeckIndex {
    fn page_count(&self, deck: &DeckId) -> usize;
    /// The page at `position` of `deck`, from 0.
    fn page_at(&self, deck: &DeckId, position: usize) -> Option<&PageId>;
}

/// Where the panel is: the page of the root deck and the folders open over
/// it, outermost first. Invariant: no folder twice in the stack, so its
/// depth is at most the number of folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavState {
    root: PageId,
    stack: Vec<Frame>,
}

/// An open folder and the page it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Frame {
    folder: FolderId,
    page: PageId,
}

/// The position of `page` in `deck`, if the deck has it.
fn position_of(decks: &impl DeckIndex, deck: &DeckId, page: &PageId) -> Option<usize> {
    (0..decks.page_count(deck)).position(|at| decks.page_at(deck, at) == Some(page))
}

impl NavState {
    /// The root deck at `home`, no folder open.
    pub fn new(home: PageId) -> Self {
        Self {
            root: home,
            stack: Vec::new(),
        }
    }

    /// The view on screen: the top folder's page, or the root page.
    pub fn current(&self) -> ViewKey {
        let (deck, page) = self.top();
        ViewKey::new(deck, page.clone())
    }

    /// The position of the current page in its deck; `None` only if
    /// `decks` is not the index this state moved through.
    pub fn position(&self, decks: &impl DeckIndex) -> Option<usize> {
        let (deck, page) = self.top();
        position_of(decks, &deck, page)
    }

    /// The open folders, outermost first.
    pub fn folders(&self) -> impl Iterator<Item = &FolderId> + '_ {
        self.stack.iter().map(|frame| &frame.folder)
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn can(&self, intent: &NavIntent, decks: &impl DeckIndex) -> bool {
        self.step(intent, decks).is_ok()
    }

    /// Moves, or refuses and changes nothing.
    pub fn apply(
        &mut self,
        intent: &NavIntent,
        decks: &impl DeckIndex,
    ) -> Result<NavTransition, Refusal> {
        let (transition, next) = self.step(intent, decks)?;
        *self = next;
        Ok(transition)
    }

    /// The deck on screen and its page.
    fn top(&self) -> (DeckId, &PageId) {
        match self.stack.last() {
            Some(frame) => (DeckId::Folder(frame.folder.clone()), &frame.page),
            None => (DeckId::Root, &self.root),
        }
    }

    /// The state after `intent`, and what it did, without touching `self`:
    /// the only place a move is decided, so `can` and `apply` agree and a
    /// refusal changes nothing.
    fn step(
        &self,
        intent: &NavIntent,
        decks: &impl DeckIndex,
    ) -> Result<(NavTransition, NavState), Refusal> {
        let (deck, page) = self.top();
        let here = || position_of(decks, &deck, page).ok_or(Refusal::NotAvailable);
        match intent {
            NavIntent::NextPage => {
                let next = decks.page_at(&deck, here()? + 1).ok_or(Refusal::Edge)?;
                Ok((NavTransition::Next, self.showing(next.clone())))
            }
            NavIntent::PrevPage => match here()?.checked_sub(1) {
                Some(before) => {
                    let prev = decks.page_at(&deck, before).ok_or(Refusal::NotAvailable)?;
                    Ok((NavTransition::Prev, self.showing(prev.clone())))
                }
                // Back on the first page of a folder closes it.
                None => self.close_top(),
            },
            NavIntent::GoToPage(target) => {
                let to = position_of(decks, &DeckId::Root, target).ok_or(Refusal::NotAvailable)?;
                let transition = if self.stack.is_empty() {
                    match to.cmp(&here()?) {
                        Ordering::Greater => NavTransition::Next,
                        Ordering::Less => NavTransition::Prev,
                        Ordering::Equal => NavTransition::None,
                    }
                } else {
                    NavTransition::Replace
                };
                Ok((transition, NavState::new(target.clone())))
            }
            NavIntent::OpenFolder(folder) => {
                let opened = DeckId::Folder(folder.clone());
                if decks.page_count(&opened) == 0 {
                    return Err(Refusal::NotAvailable);
                }
                match self.stack.iter().position(|frame| &frame.folder == folder) {
                    Some(at) if at + 1 == self.stack.len() => {
                        Ok((NavTransition::None, self.clone()))
                    }
                    Some(at) => {
                        // Back down to it, on the page it kept.
                        let mut next = self.clone();
                        next.stack.truncate(at + 1);
                        Ok((NavTransition::Pop, next))
                    }
                    None => {
                        let first = decks.page_at(&opened, 0).ok_or(Refusal::NotAvailable)?;
                        let mut next = self.clone();
                        next.stack.push(Frame {
                            folder: folder.clone(),
                            page: first.clone(),
                        });
                        Ok((NavTransition::Push, next))
                    }
                }
            }
            NavIntent::Back => self.close_top(),
            NavIntent::Home => {
                if self.stack.is_empty() {
                    return Err(Refusal::Edge);
                }
                Ok((NavTransition::Pop, NavState::new(self.root.clone())))
            }
        }
    }

    /// This state with `page` on screen, in the same deck.
    fn showing(&self, page: PageId) -> NavState {
        let mut next = self.clone();
        match next.stack.last_mut() {
            Some(frame) => frame.page = page,
            None => next.root = page,
        }
        next
    }

    /// This state with the top folder closed; `Edge` at the root.
    fn close_top(&self) -> Result<(NavTransition, NavState), Refusal> {
        if self.stack.is_empty() {
            return Err(Refusal::Edge);
        }
        let mut next = self.clone();
        next.stack.pop();
        Ok((NavTransition::Pop, next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::AppAction;
    use crate::key::SidebarSide;
    use crate::runtime::{LockRule, RuntimeState};

    /// The runtime before navigation had intents, as the oracle of the
    /// root-only behaviour. Copied literally from `navigate` and `go_to` of
    /// `crates/plinth-domain/src/runtime.rs` at commit a8a6f5b (lines
    /// 55-84); only the names change: the state is `Legacy`, its direction
    /// `LegacyDirection` and its two methods `legacy_navigate` and
    /// `legacy_go_to`.
    struct Legacy {
        current_page: usize,
        locked: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum LegacyDirection {
        Next,
        Prev,
    }

    impl Legacy {
        /// Navigates one page. **Invariant:** rejected while the lock is engaged
        /// (checked first), and never leaves the range `[0, page_count)`: a step
        /// before the first page or past the last one is an `Edge`.
        pub fn legacy_navigate(
            &mut self,
            dir: LegacyDirection,
            page_count: usize,
        ) -> Result<(), Refusal> {
            if self.locked {
                return Err(Refusal::LockEngaged);
            }
            match dir {
                LegacyDirection::Prev if self.current_page == 0 => Err(Refusal::Edge),
                LegacyDirection::Next if self.current_page + 1 >= page_count => Err(Refusal::Edge),
                LegacyDirection::Prev => {
                    self.current_page -= 1;
                    Ok(())
                }
                LegacyDirection::Next => {
                    self.current_page += 1;
                    Ok(())
                }
            }
        }

        /// Jumps to a specific page. The lock is checked first; a page the
        /// template does not have is `NotAvailable`.
        pub fn legacy_go_to(&mut self, idx: usize, page_count: usize) -> Result<(), Refusal> {
            if self.locked {
                return Err(Refusal::LockEngaged);
            }
            if idx >= page_count {
                return Err(Refusal::NotAvailable);
            }
            self.current_page = idx;
            Ok(())
        }
    }

    /// Decks for tests: the root and some folders, each a list of pages.
    struct FakeDecks {
        root: Vec<PageId>,
        folders: Vec<(FolderId, Vec<PageId>)>,
    }

    impl FakeDecks {
        /// Root `[p0, p1, p2]`, folder `a` `[p0, p1]`, folder `b` `[solo]`.
        fn two_folders() -> Self {
            Self {
                root: (0..3).map(page).collect(),
                folders: vec![
                    (folder("a"), (0..2).map(page).collect()),
                    (folder("b"), vec![PageId::declared("solo").unwrap()]),
                ],
            }
        }

        /// Only a root of `n` pages, `p0` to `p<n-1>`.
        fn root_only(n: usize) -> Self {
            Self {
                root: (0..n).map(page).collect(),
                folders: Vec::new(),
            }
        }

        fn deck(&self, deck: &DeckId) -> &[PageId] {
            match deck {
                DeckId::Root => &self.root,
                DeckId::Folder(id) => self
                    .folders
                    .iter()
                    .find(|(folder, _)| folder == id)
                    .map(|(_, pages)| pages.as_slice())
                    .unwrap_or(&[]),
            }
        }
    }

    impl DeckIndex for FakeDecks {
        fn page_count(&self, deck: &DeckId) -> usize {
            self.deck(deck).len()
        }

        fn page_at(&self, deck: &DeckId, position: usize) -> Option<&PageId> {
            self.deck(deck).get(position)
        }
    }

    fn folder(name: &str) -> FolderId {
        FolderId::new(name).unwrap()
    }

    fn page(n: usize) -> PageId {
        PageId::declared(&format!("p{n}")).unwrap()
    }

    fn open(name: &str) -> NavIntent {
        NavIntent::OpenFolder(folder(name))
    }

    /// A row of the table: the path from `p0` of the root, the intent, what
    /// it gives, the view after it (transport form) and the depth after it.
    type Row = (
        Vec<NavIntent>,
        NavIntent,
        Result<NavTransition, Refusal>,
        &'static str,
        usize,
    );

    #[test]
    fn every_intent_moves_as_the_table_says() {
        use NavIntent::{Back, GoToPage, Home, NextPage, PrevPage};
        use NavTransition as T;
        let decks = FakeDecks::two_folders();
        #[rustfmt::skip]
        let rows: Vec<Row> = vec![
            (vec![], NextPage, Ok(T::Next), "root/p1", 0),
            (vec![NextPage, NextPage], NextPage, Err(Refusal::Edge), "root/p2", 0),
            (vec![], PrevPage, Err(Refusal::Edge), "root/p0", 0),
            (vec![NextPage], PrevPage, Ok(T::Prev), "root/p0", 0),
            (vec![NextPage], open("a"), Ok(T::Push), "a/p0", 1),
            (vec![NextPage, open("a")], Back, Ok(T::Pop), "root/p1", 0),
            (vec![open("a")], PrevPage, Ok(T::Pop), "root/p0", 0),
            (vec![open("a"), NextPage], PrevPage, Ok(T::Prev), "a/p0", 1),
            (vec![open("a"), NextPage], NextPage, Err(Refusal::Edge), "a/p1", 1),
            (vec![open("a"), NextPage, open("b")], Back, Ok(T::Pop), "a/p1", 1),
            (vec![open("a"), open("b")], open("a"), Ok(T::Pop), "a/p0", 1),
            (vec![open("a"), open("b")], open("b"), Ok(T::None), "b/solo", 2),
            (vec![open("a"), open("b")], Home, Ok(T::Pop), "root/p0", 0),
            (vec![open("b")], NextPage, Err(Refusal::Edge), "b/solo", 1),
            (vec![open("b")], PrevPage, Ok(T::Pop), "root/p0", 0),
            (vec![], Home, Err(Refusal::Edge), "root/p0", 0),
            (vec![], Back, Err(Refusal::Edge), "root/p0", 0),
            (vec![], open("z"), Err(Refusal::NotAvailable), "root/p0", 0),
            (vec![], GoToPage(page(0)), Ok(T::None), "root/p0", 0),
            (vec![], GoToPage(page(2)), Ok(T::Next), "root/p2", 0),
            (vec![NextPage, NextPage], GoToPage(page(0)), Ok(T::Prev), "root/p0", 0),
            (vec![], GoToPage(page(9)), Err(Refusal::NotAvailable), "root/p0", 0),
            (vec![open("a")], GoToPage(page(2)), Ok(T::Replace), "root/p2", 0),
            (vec![open("a")], GoToPage(page(0)), Ok(T::Replace), "root/p0", 0),
        ];

        for (path, intent, expected, view, depth) in rows {
            let mut state = NavState::new(page(0));
            for step in &path {
                state
                    .apply(step, &decks)
                    .unwrap_or_else(|e| panic!("{path:?}: {step:?} refused: {e}"));
            }
            let row = format!("{path:?} then {intent:?}");
            assert_eq!(state.apply(&intent, &decks), expected, "{row}");
            assert_eq!(state.current().to_wire(), view, "{row}");
            assert_eq!(state.depth(), depth, "{row}");
        }
    }

    /// The longest sequence the enumeration tries.
    const DEPTH: u32 = 6;

    /// Every sequence of `alphabet` of length 0 to `DEPTH`, as many as the
    /// formula says.
    fn sequences_in(alphabet: &[AppAction]) -> usize {
        (0..=DEPTH).map(|k| alphabet.len().pow(k)).sum()
    }

    /// Checks every state reachable in `DEPTH - depth` more actions from
    /// `state`, and returns how many states it visited.
    fn walk(state: &RuntimeState, depth: u32, alphabet: &[AppAction], decks: &FakeDecks) -> usize {
        let nav = state.nav();
        let folders: Vec<&FolderId> = nav.folders().collect();
        for (i, f) in folders.iter().enumerate() {
            assert!(!folders[i + 1..].contains(f), "{f} twice in {nav:?}");
        }
        assert!(nav.depth() <= 2, "too deep: {nav:?}");
        assert!(nav.position(decks).is_some(), "not a page: {nav:?}");
        if depth == DEPTH {
            return 1;
        }

        let mut visited = 1;
        for action in alphabet {
            let mut next = state.clone();
            let result = next.apply(action, decks, LockRule::default_for_app(action));
            assert_eq!(
                state.can(action, decks, LockRule::default_for_app(action)),
                result.is_ok(),
                "{action:?} on {state:?}"
            );
            if let AppAction::Navigate(intent) = action {
                let mut moved = nav.clone();
                assert_eq!(nav.can(intent, decks), moved.apply(intent, decks).is_ok());
            }
            if state.is_locked() && matches!(action, AppAction::Navigate(_) | AppAction::Quit) {
                assert_eq!(result, Err(Refusal::LockEngaged), "{action:?} locked");
            }
            let (before, after) = (nav, next.nav());
            match result {
                Err(_) => assert_eq!(&next, state, "{action:?} refused but changed"),
                Ok(NavTransition::Push) => assert_eq!(after.depth(), before.depth() + 1),
                Ok(NavTransition::Pop) => assert!(after.depth() < before.depth()),
                Ok(NavTransition::Next | NavTransition::Prev) => {
                    assert_eq!(after.current().deck(), before.current().deck())
                }
                Ok(NavTransition::Replace) => assert_eq!(after.depth(), 0),
                Ok(NavTransition::None) => assert_eq!(after, before, "{action:?}"),
            }
            visited += walk(&next, depth + 1, alphabet, decks);
        }
        visited
    }

    #[test]
    fn every_sequence_of_six_keeps_the_four_invariants() {
        let decks = FakeDecks::two_folders();
        let alphabet: Vec<AppAction> = [
            NavIntent::NextPage,
            NavIntent::PrevPage,
            NavIntent::GoToPage(page(0)),
            NavIntent::GoToPage(page(2)),
            NavIntent::GoToPage(page(9)),
            open("a"),
            open("b"),
            open("z"),
            NavIntent::Back,
            NavIntent::Home,
        ]
        .into_iter()
        .map(AppAction::Navigate)
        .chain([AppAction::ToggleLock, AppAction::Quit])
        .collect();
        let start = RuntimeState::new(SidebarSide::Right, page(0));

        let visited = walk(&start, 0, &alphabet, &decks);

        assert_eq!(visited, sequences_in(&alphabet));
        assert_eq!(alphabet.len(), 12);
    }

    /// Like `walk`, on a root of `n` pages, side by side with the legacy
    /// runtime.
    fn walk_like_today(
        state: &RuntimeState,
        legacy: &Legacy,
        depth: u32,
        alphabet: &[AppAction],
        decks: &FakeDecks,
    ) -> usize {
        assert_eq!(state.nav().position(decks), Some(legacy.current_page));
        assert_eq!(state.is_locked(), legacy.locked);
        assert_eq!(state.nav().depth(), 0);
        if depth == DEPTH {
            return 1;
        }

        let n = decks.root.len();
        let mut visited = 1;
        for action in alphabet {
            let mut next = state.clone();
            let mut old = Legacy {
                current_page: legacy.current_page,
                locked: legacy.locked,
            };
            let result = next.apply(action, decks, LockRule::default_for_app(action));
            let expected = match action {
                AppAction::Navigate(NavIntent::NextPage) => {
                    old.legacy_navigate(LegacyDirection::Next, n)
                }
                AppAction::Navigate(NavIntent::PrevPage) => {
                    old.legacy_navigate(LegacyDirection::Prev, n)
                }
                AppAction::Navigate(NavIntent::GoToPage(target)) => {
                    let idx = target.as_str()[1..].parse().unwrap();
                    old.legacy_go_to(idx, n)
                }
                AppAction::ToggleLock => {
                    old.locked = !old.locked;
                    Ok(())
                }
                AppAction::Navigate(
                    NavIntent::OpenFolder(_) | NavIntent::Back | NavIntent::Home,
                )
                | AppAction::SwitchSidebarSide
                | AppAction::ToggleMouseGuard
                | AppAction::Quit
                | AppAction::Launch(_) => unreachable!("not in the alphabet: {action:?}"),
            };
            assert_eq!(result.map(|_| ()), expected, "{action:?} on {state:?}");
            if let Ok(transition) = result {
                let want = match old.current_page.cmp(&legacy.current_page) {
                    std::cmp::Ordering::Greater => NavTransition::Next,
                    std::cmp::Ordering::Less => NavTransition::Prev,
                    std::cmp::Ordering::Equal => NavTransition::None,
                };
                assert_eq!(transition, want, "{action:?} on {state:?}");
            }
            visited += walk_like_today(&next, &old, depth + 1, alphabet, decks);
        }
        visited
    }

    #[test]
    fn with_only_the_root_it_moves_like_today() {
        for (n, at_least) in [(1, 19_531), (2, 55_987), (3, 137_257)] {
            let decks = FakeDecks::root_only(n);
            let alphabet: Vec<AppAction> = [
                AppAction::Navigate(NavIntent::NextPage),
                AppAction::Navigate(NavIntent::PrevPage),
                AppAction::ToggleLock,
            ]
            .into_iter()
            .chain((0..=n).map(|k| AppAction::Navigate(NavIntent::GoToPage(page(k)))))
            .collect();
            let state = RuntimeState::new(SidebarSide::Right, page(0));
            let legacy = Legacy {
                current_page: 0,
                locked: false,
            };

            let visited = walk_like_today(&state, &legacy, 0, &alphabet, &decks);

            assert_eq!(visited, sequences_in(&alphabet), "{n} pages");
            assert!(visited >= at_least, "{n} pages: {visited}");
        }
    }

    #[test]
    fn a_new_state_shows_the_home_page() {
        let state = RuntimeState::new(SidebarSide::Left, page(0));
        assert_eq!(state.nav().current(), ViewKey::root(page(0)));
        assert_eq!(state.nav().depth(), 0);
        assert!(!state.is_locked());
        assert_eq!(state.sidebar_side(), SidebarSide::Left);
    }
}
