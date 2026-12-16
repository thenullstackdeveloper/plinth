//! What a press sends, as one log of batches and waits in the order they
//! happen. Characterization tests: they pin what every kind of press sends
//! today, so a change to the dispatch that changes a key, a batch or a wait
//! shows up here.

use std::time::Duration;

use plinth_domain::testing::{ComponentBuilder, TemplateFixture};
use plinth_domain::{
    Action, ActionCatalog, ActionId, AppAction, ComponentId, DomainError, GameAction, Gesture,
    KeyBinding, KeyChord, KeyMacro, NavIntent, PageId, Refusal, RuntimeState, ScanCode, Sequence,
    SidebarSide, Step, Stroke, Template, ViewKey,
};

use crate::ports::{KeyEvent, NoBackground};
use crate::testing::{Entry, FakeKeybindProvider, Timeline};
use crate::usecases::{press, AppError, Outcome};

// The codes of `key_names.rs`.
const SHIFT: u16 = 42;
const CTRL: u16 = 29;
const ONE: u16 = 2;
const T: u16 = 20;
const M: u16 = 50;
const Q: u16 = 16;

fn down(code: u16) -> KeyEvent {
    KeyEvent::down(ScanCode(code))
}

fn up(code: u16) -> KeyEvent {
    KeyEvent::up(ScanCode(code))
}

fn emit(events: &[KeyEvent]) -> Entry {
    Entry::Emit(events.to_vec())
}

fn sleep_ms(ms: u64) -> Entry {
    Entry::Sleep(Duration::from_millis(ms))
}

fn game(id: &str) -> Action {
    Action::Game(GameAction(ActionId::new(id)))
}

fn keys(steps: Vec<KeyChord>) -> Action {
    Action::Keys(KeyMacro::new(steps).unwrap())
}

/// A key step: `code` held for `hold_ms` (0 is a tap).
fn key_step(code: u16, hold_ms: u64) -> Step {
    Step::Keys {
        keys: KeyMacro::new(vec![KeyChord::single(ScanCode(code))]).unwrap(),
        hold: Duration::from_millis(hold_ms),
    }
}

fn app(action: AppAction) -> Action {
    Action::App(action)
}

fn button(id: &str, row: u16, col: u16, action: Action) -> plinth_domain::Component {
    ComponentBuilder::button(id)
        .at(row, col)
        .label(id)
        .tap(action)
        .build()
}

/// The sixteen chords of the longest macro: one key each, codes 2 to 17.
fn sixteen_codes() -> Vec<u16> {
    (2..=17).collect()
}

/// Page 0 with a button of every kind and a key the lock blocks, page 1 with
/// one more, and a sidebar with the lock, the side switch and quit. `steps_hold`
/// holds Q for 800 ms, waits 200 ms and taps M; `steps_mixed` sends
/// `v_hold`, waits 100 ms, taps M and goes to the next page.
fn template() -> Template {
    TemplateFixture::new()
        .page(vec![
            button("map", 0, 0, game("v_map")),
            button("hold", 0, 1, game("v_hold")),
            button("unbound", 0, 2, game("v_unbound")),
            button("one_key", 0, 3, keys(vec![KeyChord::single(ScanCode(ONE))])),
            button(
                "chord",
                1,
                0,
                keys(vec![KeyChord::new(
                    vec![ScanCode(CTRL), ScanCode(SHIFT)],
                    ScanCode(ONE),
                )
                .unwrap()]),
            ),
            button(
                "three",
                1,
                1,
                keys(vec![
                    KeyChord::single(ScanCode(ONE)),
                    KeyChord::new(vec![ScanCode(SHIFT)], ScanCode(T)).unwrap(),
                    KeyChord::single(ScanCode(M)),
                ]),
            ),
            button(
                "sixteen",
                1,
                2,
                keys(
                    sixteen_codes()
                        .into_iter()
                        .map(|code| KeyChord::single(ScanCode(code)))
                        .collect(),
                ),
            ),
            button("next", 1, 3, app(AppAction::Navigate(NavIntent::NextPage))),
            button("held_chord", 2, 0, game("v_held_chord")),
            ComponentBuilder::button("locked_key")
                .at(2, 1)
                .label("locked_key")
                .tap(keys(vec![KeyChord::single(ScanCode(M))]))
                .disabled_when_locked(true)
                .build(),
            button(
                "steps_hold",
                2,
                2,
                Action::Sequence(
                    Sequence::new(vec![
                        key_step(Q, 800),
                        Step::Wait(Duration::from_millis(200)),
                        key_step(M, 0),
                    ])
                    .unwrap(),
                ),
            ),
            button(
                "steps_mixed",
                2,
                3,
                Action::Sequence(
                    Sequence::new(vec![
                        Step::Game(GameAction(ActionId::new("v_hold"))),
                        Step::Wait(Duration::from_millis(100)),
                        key_step(M, 0),
                        Step::App(AppAction::Navigate(NavIntent::NextPage)),
                    ])
                    .unwrap(),
                ),
            ),
        ])
        .page(vec![button(
            "back",
            0,
            0,
            app(AppAction::Navigate(NavIntent::PrevPage)),
        )])
        .sidebar(vec![
            button("lock", 0, 0, app(AppAction::ToggleLock)),
            button("switch", 1, 0, app(AppAction::SwitchSidebarSide)),
            button("quit", 2, 0, app(AppAction::Quit)),
        ])
        .build()
}

/// `v_map` is a press of M; `v_hold` holds shift for 80 ms, then presses
/// T; `v_held_chord` holds ctrl+1 for 50 ms; `v_unbound` is in the catalog
/// with no key.
fn provider() -> FakeKeybindProvider {
    let catalog = ActionCatalog::from_actions([
        ActionId::new("v_map"),
        ActionId::new("v_hold"),
        ActionId::new("v_held_chord"),
        ActionId::new("v_unbound"),
    ]);
    let ctrl_1 = KeyChord::new(vec![ScanCode(CTRL)], ScanCode(ONE)).unwrap();
    FakeKeybindProvider::new(
        vec![
            (
                GameAction(ActionId::new("v_map")),
                KeyBinding::new(vec![Stroke::tap(KeyChord::single(ScanCode(M)))]).unwrap(),
            ),
            (
                GameAction(ActionId::new("v_hold")),
                KeyBinding::new(vec![
                    Stroke::held(KeyChord::single(ScanCode(SHIFT)), Duration::from_millis(80)),
                    Stroke::tap(KeyChord::single(ScanCode(T))),
                ])
                .unwrap(),
            ),
            (
                GameAction(ActionId::new("v_held_chord")),
                KeyBinding::new(vec![Stroke::held(ctrl_1, Duration::from_millis(50))]).unwrap(),
            ),
        ],
        catalog,
    )
}

/// The id `p<n>`, which `TemplateFixture::page` gives the page at `n`.
fn page_id(n: usize) -> PageId {
    PageId::declared(&format!("p{n}")).unwrap()
}

/// The root view of page `page`: `root/p<page>`.
fn view(page: usize) -> ViewKey {
    ViewKey::root(page_id(page))
}

fn on_page_0() -> RuntimeState {
    RuntimeState::new(SidebarSide::Right, page_id(0))
}

/// A press on `id`, seen on page `seen`, from `state`: its result and
/// everything it sent and waited, in order.
fn press_in(
    state: &mut RuntimeState,
    id: &str,
    seen: usize,
) -> (Result<Outcome, AppError>, Vec<Entry>) {
    let timeline = Timeline::new();
    let result = press(
        &ComponentId::new(id),
        Gesture::Tap,
        &view(seen),
        &template(),
        state,
        &timeline.clone(),
        &provider(),
        &timeline.clone(),
        &NoBackground,
    );
    (result, timeline.entries())
}

/// A press on `id` on page 0, the view on screen, that goes through.
fn press_ok(id: &str) -> Vec<Entry> {
    let (result, entries) = press_in(&mut on_page_0(), id, 0);
    assert!(result.is_ok(), "`{id}`: {result:?}");
    entries
}

#[test]
fn a_game_press_is_one_batch() {
    assert_eq!(press_ok("map"), vec![emit(&[down(M), up(M)])]);
}

#[test]
fn a_game_hold_waits_between_down_and_up() {
    assert_eq!(
        press_ok("hold"),
        vec![
            emit(&[down(SHIFT)]),
            sleep_ms(80),
            emit(&[up(SHIFT)]),
            emit(&[down(T), up(T)]),
        ]
    );
}

#[test]
fn a_held_chord_holds_its_modifiers_too() {
    // New: no producer makes a held chord yet.
    assert_eq!(
        press_ok("held_chord"),
        vec![
            emit(&[down(CTRL)]),
            sleep_ms(40),
            emit(&[down(ONE)]),
            sleep_ms(50),
            emit(&[up(ONE)]),
            sleep_ms(40),
            emit(&[up(CTRL)]),
        ]
    );
}

#[test]
fn a_one_key_macro_is_one_batch() {
    assert_eq!(press_ok("one_key"), vec![emit(&[down(ONE), up(ONE)])]);
}

#[test]
fn a_chord_presses_its_modifiers_first_and_releases_them_last() {
    assert_eq!(
        press_ok("chord"),
        vec![
            emit(&[down(CTRL), down(SHIFT)]),
            sleep_ms(40),
            emit(&[down(ONE)]),
            sleep_ms(40),
            emit(&[up(ONE)]),
            sleep_ms(40),
            emit(&[up(SHIFT), up(CTRL)]),
        ]
    );
}

#[test]
fn macro_steps_are_30_ms_apart() {
    assert_eq!(
        press_ok("three"),
        vec![
            emit(&[down(ONE), up(ONE)]),
            sleep_ms(30),
            emit(&[down(SHIFT)]),
            sleep_ms(40),
            emit(&[down(T)]),
            sleep_ms(40),
            emit(&[up(T)]),
            sleep_ms(40),
            emit(&[up(SHIFT)]),
            sleep_ms(30),
            emit(&[down(M), up(M)]),
        ]
    );
}

#[test]
fn a_sixteen_step_macro_has_fifteen_gaps() {
    let mut expected = Vec::new();
    for (i, code) in sixteen_codes().into_iter().enumerate() {
        if i > 0 {
            expected.push(sleep_ms(30));
        }
        expected.push(emit(&[down(code), up(code)]));
    }
    assert_eq!(expected.len(), 31, "16 batches and 15 waits");

    assert_eq!(press_ok("sixteen"), expected);
}

#[test]
fn an_app_press_sends_nothing_and_waits_nothing() {
    for id in ["next", "lock", "switch", "quit"] {
        assert_eq!(press_ok(id), vec![], "`{id}`");
    }
}

#[test]
fn an_unbound_game_action_sends_nothing() {
    let (result, entries) = press_in(&mut on_page_0(), "unbound", 0);

    assert!(
        matches!(
            result,
            Err(AppError::Domain(DomainError::ActionNotBound(_)))
        ),
        "{result:?}"
    );
    assert_eq!(entries, vec![]);
}

#[test]
fn a_refused_press_sends_nothing() {
    // `map` is on page 0, the view on screen, but it is seen on page 1.
    let (result, entries) = press_in(&mut on_page_0(), "map", 1);
    assert!(
        matches!(result, Err(AppError::Refused(Refusal::StaleView))),
        "{result:?}"
    );
    assert_eq!(entries, vec![], "stale view");

    // `back` is on page 1, not on the view on screen.
    let (result, entries) = press_in(&mut on_page_0(), "back", 0);
    assert!(
        matches!(result, Err(AppError::Refused(Refusal::NotVisible))),
        "{result:?}"
    );
    assert_eq!(entries, vec![], "not visible");

    let mut locked = on_page_0();
    locked.toggle_lock();
    let (result, entries) = press_in(&mut locked, "next", 0);
    assert!(
        matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
        "{result:?}"
    );
    assert_eq!(entries, vec![], "lock engaged");
}

#[test]
fn a_key_blocked_by_the_lock_sends_nothing() {
    let mut locked = on_page_0();
    locked.toggle_lock();
    let before = locked.clone();
    let (result, entries) = press_in(&mut locked, "locked_key", 0);
    assert!(
        matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
        "{result:?}"
    );
    assert_eq!(entries, vec![], "a blocked key");
    assert_eq!(locked, before);

    // Unlocked, the same key goes out.
    assert_eq!(press_ok("locked_key"), vec![emit(&[down(M), up(M)])]);
}

#[test]
fn a_sequence_holds_waits_and_taps_in_order() {
    assert_eq!(
        press_ok("steps_hold"),
        vec![
            emit(&[down(Q)]),
            sleep_ms(800),
            emit(&[up(Q)]),
            sleep_ms(200),
            emit(&[down(M), up(M)]),
        ]
    );
}

#[test]
fn a_sequence_sends_its_game_steps_and_moves_with_its_panel_steps() {
    let mut state = on_page_0();
    let (result, entries) = press_in(&mut state, "steps_mixed", 0);
    assert_eq!(
        entries,
        vec![
            emit(&[down(SHIFT)]),
            sleep_ms(80),
            emit(&[up(SHIFT)]),
            emit(&[down(T), up(T)]),
            sleep_ms(100),
            emit(&[down(M), up(M)]),
        ]
    );
    assert_eq!(
        result.unwrap(),
        Outcome {
            transition: plinth_domain::NavTransition::Next,
            quit: false,
            toggle_mouse_guard: false,
            launch: None,
        }
    );
    assert_eq!(state.nav().current(), view(1));
}
