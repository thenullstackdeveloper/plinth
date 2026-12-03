//! `plinth-application` — use cases and **port definitions**.
//!
//! Depends only on `plinth-domain`. No infrastructure crate or logic from any
//! specific game enters here: the CI fitness test verifies this by checking
//! those crates aren't imported.

pub mod dto;
pub mod ports;
pub mod theme_css;
pub mod usecases;

#[cfg(feature = "testing")]
pub mod testing;

pub use dto::{ActionKind, ComponentView, PageView, RenderState, ThemeVar};
pub use ports::{
    Clock, ConfigError, ConfigStore, DisplayWatcher, GameKeybindProvider, InputError, InputSender,
    KeyEvent, KeyValue, PlacementError, Prefs, ProviderError, ResolveError, TemplateError,
    TemplateSource, WatchError, WindowPlacement,
};
pub use usecases::{
    execute_action, load_template, navigate, query_render_state, refresh_keybinds,
    switch_sidebar_side, toggle_lock, ActionOutcome, AppError, MACRO_STEP_GAP,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use plinth_domain::testing::{ComponentBuilder, TemplateFixture};
    use plinth_domain::{
        Action, ActionCatalog, ActionId, AppAction, Component, ComponentId, DomainError,
        GameAction, KeyChord, KeyMacro, KeySequence, KeyStep, NavIntent, NavTransition, PageId,
        Refusal, RuntimeState, ScanCode, SidebarSide, Srgb8, Template, ThemeCatalog, TokenPath,
        TokenRule, TokenSpec, TokenValue, ViewKey,
    };
    use std::time::Duration;

    const KEY_T: ScanCode = ScanCode(20); // KEY_T
    const KEY_SHIFT: ScanCode = ScanCode(42); // KEY_LEFTSHIFT

    /// A component in column `col` of row 0: each page button has its own cell.
    fn comp(id: &str, col: u16, action: Action) -> Component {
        ComponentBuilder::button(id)
            .at(0, col)
            .label(id)
            .tap(action)
            .build()
    }

    fn target_lock() -> GameAction {
        GameAction(ActionId::new("v_target_lock"))
    }

    /// A 2-page template: page0 with a game button and a game toggle; page1 with
    /// an app button (next/lock). Sidebar with a lock.
    fn template() -> Template {
        template_fixture().build()
    }

    /// The parts of [`template`], to add more before building.
    fn template_fixture() -> TemplateFixture {
        TemplateFixture::new()
            .page(vec![
                comp("lock_target", 0, Action::Game(target_lock())),
                comp(
                    "shield",
                    1,
                    Action::Game(GameAction(ActionId::new("v_toggle_shield"))),
                ),
            ])
            .page(vec![comp(
                "next",
                0,
                Action::App(AppAction::Navigate(NavIntent::NextPage)),
            )])
            .sidebar(vec![comp("lock", 0, Action::App(AppAction::ToggleLock))])
    }

    fn provider() -> FakeKeybindProvider {
        let catalog = ActionCatalog::from_actions([
            ActionId::new("v_target_lock"),
            ActionId::new("v_toggle_shield"),
            ActionId::new("v_unbound"),
        ]);
        let bindings = vec![
            (
                target_lock(),
                KeySequence::new(vec![
                    KeyStep::hold(KEY_SHIFT, Duration::from_millis(80)),
                    KeyStep::press(KEY_T),
                ])
                .unwrap(),
            ),
            (
                GameAction(ActionId::new("v_toggle_shield")),
                KeySequence::new(vec![KeyStep::toggle(KEY_T)]).unwrap(),
            ),
        ];
        FakeKeybindProvider::new(bindings, catalog)
    }

    #[test]
    fn game_button_emits_exact_sequence_with_timing() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();

        execute_action(
            &ComponentId::new("lock_target"),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
        )
        .unwrap();

        // Hold(shift): down, [sleep], up ; then Press(t): down, up.
        assert_eq!(
            input.recorded(),
            vec![
                KeyEvent::down(KEY_SHIFT),
                KeyEvent::up(KEY_SHIFT),
                KeyEvent::down(KEY_T),
                KeyEvent::up(KEY_T),
            ]
        );
        assert_eq!(clock.recorded_sleeps(), vec![Duration::from_millis(80)]);
    }

    #[test]
    fn toggle_step_flips_runtime_and_emits_press() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();

        let shield = ComponentId::new("shield");
        execute_action(&shield, &template, &mut state, &input, &provider, &clock).unwrap();

        assert!(state.toggle_state(&shield));
        assert_eq!(
            input.recorded(),
            vec![KeyEvent::down(KEY_T), KeyEvent::up(KEY_T)]
        );
    }

    #[test]
    fn action_not_bound_path() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        // The catalog knows v_unbound but there is no binding for it.
        let provider = provider();

        // Build a template with a button pointing at v_unbound.
        let tmpl = TemplateFixture::new()
            .page(vec![comp(
                "eject",
                0,
                Action::Game(GameAction(ActionId::new("v_unbound"))),
            )])
            .build();
        let _ = template; // silence unused in this case

        let err = execute_action(
            &ComponentId::new("eject"),
            &tmpl,
            &mut state,
            &input,
            &provider,
            &clock,
        )
        .unwrap_err();

        assert!(matches!(
            err,
            AppError::Domain(DomainError::ActionNotBound(_))
        ));
        assert!(input.recorded().is_empty());
    }

    #[test]
    fn app_button_never_emits_input() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();

        execute_action(
            &ComponentId::new("next"),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
        )
        .unwrap();

        assert_eq!(state.nav().current(), ViewKey::root(PageId::implicit(1)));
        assert!(
            input.recorded().is_empty(),
            "an app button never injects keys"
        );
    }

    #[test]
    fn navigation_blocked_when_locked() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();

        // Engage the lock via the sidebar button.
        execute_action(
            &ComponentId::new("lock"),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
        )
        .unwrap();
        assert!(state.is_locked());

        let err = execute_action(
            &ComponentId::new("next"),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::LockEngaged)));
    }

    #[test]
    fn a_go_to_page_button_jumps_to_its_page() {
        let template = TemplateFixture::new()
            .page(vec![comp(
                "jump",
                0,
                Action::App(AppAction::Navigate(NavIntent::GoToPage(PageId::implicit(
                    2,
                )))),
            )])
            .page(vec![comp(
                "one",
                0,
                Action::App(AppAction::Navigate(NavIntent::NextPage)),
            )])
            .page(vec![comp(
                "two",
                0,
                Action::App(AppAction::Navigate(NavIntent::PrevPage)),
            )])
            .build();
        let press = |state: &mut RuntimeState, input: &FakeInputSender| {
            execute_action(
                &ComponentId::new("jump"),
                &template,
                state,
                input,
                &provider(),
                &FakeClock::new(),
            )
        };

        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        assert!(matches!(
            press(&mut state, &input),
            Ok(ActionOutcome::Continue)
        ));
        assert_eq!(state.nav().current(), ViewKey::root(PageId::implicit(2)));
        assert!(input.recorded().is_empty());

        let mut locked = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        locked.toggle_lock();
        assert!(matches!(
            press(&mut locked, &input),
            Err(AppError::Refused(Refusal::LockEngaged))
        ));
        assert_eq!(locked.nav().current(), ViewKey::root(PageId::implicit(0)));
    }

    #[test]
    fn next_button_on_the_last_page_is_an_edge() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        navigate(
            &mut state,
            &template,
            &NavIntent::GoToPage(PageId::implicit(1)),
        )
        .unwrap();
        let err = execute_action(
            &ComponentId::new("next"),
            &template,
            &mut state,
            &input,
            &provider(),
            &FakeClock::new(),
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::Edge)));
        assert_eq!(state.nav().current(), ViewKey::root(PageId::implicit(1)));
        assert!(input.recorded().is_empty());
    }

    #[test]
    fn go_to_page_out_of_range() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let err = navigate(
            &mut state,
            &template,
            &NavIntent::GoToPage(PageId::implicit(9)),
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::NotAvailable)));
    }

    #[test]
    fn navigate_reports_the_transition() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
        let mut go = |intent: NavIntent| navigate(&mut state, &template, &intent);

        assert!(matches!(go(NavIntent::NextPage), Ok(NavTransition::Next)));
        let first = || NavIntent::GoToPage(PageId::implicit(0));
        assert!(matches!(go(first()), Ok(NavTransition::Prev)));
        assert!(matches!(go(first()), Ok(NavTransition::None)));
        assert!(matches!(
            go(NavIntent::GoToPage(PageId::implicit(1))),
            Ok(NavTransition::Next)
        ));
        assert!(matches!(
            go(NavIntent::NextPage),
            Err(AppError::Refused(Refusal::Edge))
        ));
    }

    #[test]
    fn unknown_component_errors() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();
        let err = execute_action(
            &ComponentId::new("ghost"),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            AppError::Domain(DomainError::UnknownComponent(_))
        ));
    }

    #[test]
    fn refresh_keybinds_delegates_to_provider() {
        let mut provider = provider();
        refresh_keybinds(&mut provider).unwrap();
        assert_eq!(*provider.refresh_calls.borrow(), 1);
    }

    #[test]
    fn render_state_projection_and_dto_omission() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Left, PageId::implicit(0));
        // Set a toggle to verify it reaches the DTO.
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();
        execute_action(
            &ComponentId::new("shield"),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
        )
        .unwrap();

        let render = query_render_state(&template, &state, 1);
        assert_eq!(render.pages.len(), 2);
        assert_eq!(render.sidebar_side, SidebarSide::Left);
        let shield = render.pages[0]
            .components
            .iter()
            .find(|c| c.id == "shield")
            .unwrap();
        assert!(shield.toggled);
        assert_eq!(shield.action_kind, ActionKind::Game);

        // --- DTO-omission test ---
        // `RenderState` describes what to render, never which key is emitted.
        // This structural check (via the Debug representation) fails if a key
        // code ever leaks into the DTO, forcing a conscious decision.
        let dump = format!("{render:?}");
        assert!(
            !dump.contains("ScanCode") && !dump.contains("KeyEvent") && !dump.contains("KeyStep"),
            "RenderState must not expose resolved key codes: {dump}"
        );
    }

    /// The 2-page template with a quit button in the sidebar.
    fn template_with_quit() -> Template {
        TemplateFixture::new()
            .page(vec![comp("lock_target", 0, Action::Game(target_lock()))])
            .sidebar(vec![
                comp("lock", 0, Action::App(AppAction::ToggleLock)),
                comp("quit", 0, Action::App(AppAction::Quit)),
            ])
            .build()
    }

    #[test]
    fn quit_is_reported_when_unlocked() {
        let template = template_with_quit();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        let input = FakeInputSender::new();
        let outcome = execute_action(
            &ComponentId::new("quit"),
            &template,
            &mut state,
            &input,
            &provider(),
            &FakeClock::new(),
        )
        .unwrap();
        assert_eq!(outcome, ActionOutcome::Quit);
        assert!(input.recorded().is_empty());
    }

    #[test]
    fn quit_is_blocked_when_locked() {
        let template = template_with_quit();
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        state.toggle_lock();
        let err = execute_action(
            &ComponentId::new("quit"),
            &template,
            &mut state,
            &FakeInputSender::new(),
            &provider(),
            &FakeClock::new(),
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::LockEngaged)));
    }

    #[test]
    fn game_action_reports_continue() {
        let outcome = execute_action(
            &ComponentId::new("lock_target"),
            &template_with_quit(),
            &mut RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            &FakeInputSender::new(),
            &provider(),
            &FakeClock::new(),
        )
        .unwrap();
        assert_eq!(outcome, ActionOutcome::Continue);
    }
    // --- Literal keys (`Action::Keys`) ---

    const KEY_1: ScanCode = ScanCode(2);
    const KEY_B: ScanCode = ScanCode(48);
    const KEY_C: ScanCode = ScanCode(46);
    const KEY_CTRL: ScanCode = ScanCode(29);
    const KEY_M: ScanCode = ScanCode(50);

    fn keys(steps: Vec<KeyChord>) -> Action {
        Action::Keys(KeyMacro::new(steps).unwrap())
    }

    /// One page with three literal-key buttons.
    fn keys_template() -> Template {
        TemplateFixture::new()
            .page(vec![
                comp("map", 0, keys(vec![KeyChord::single(KEY_M)])),
                comp(
                    "chord",
                    1,
                    keys(vec![
                        KeyChord::new(vec![KEY_CTRL, KEY_SHIFT], KEY_1).unwrap()
                    ]),
                ),
                comp(
                    "sequence",
                    2,
                    keys(vec![KeyChord::single(KEY_C), KeyChord::single(KEY_B)]),
                ),
            ])
            .sidebar(vec![comp("lock", 0, Action::App(AppAction::ToggleLock))])
            .build()
    }

    fn press_keys(
        id: &str,
        state: &mut RuntimeState,
        input: &FakeInputSender,
        clock: &FakeClock,
    ) -> ActionOutcome {
        execute_action(
            &ComponentId::new(id),
            &keys_template(),
            state,
            input,
            &provider(),
            clock,
        )
        .unwrap()
    }

    #[test]
    fn keys_single_step_emits_down_up() {
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());
        press_keys(
            "map",
            &mut RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            &input,
            &clock,
        );
        assert_eq!(
            input.recorded(),
            vec![KeyEvent::down(KEY_M), KeyEvent::up(KEY_M)]
        );
        assert!(clock.recorded_sleeps().is_empty());
    }

    #[test]
    fn keys_chord_wraps_the_key_in_its_modifiers() {
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());
        press_keys(
            "chord",
            &mut RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            &input,
            &clock,
        );
        assert_eq!(
            input.recorded(),
            vec![
                KeyEvent::down(KEY_CTRL),
                KeyEvent::down(KEY_SHIFT),
                KeyEvent::down(KEY_1),
                KeyEvent::up(KEY_1),
                KeyEvent::up(KEY_SHIFT),
                KeyEvent::up(KEY_CTRL),
            ]
        );
        assert_eq!(input.batches().len(), 1);
    }

    #[test]
    fn keys_sequence_sleeps_between_steps_only() {
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());
        press_keys(
            "sequence",
            &mut RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            &input,
            &clock,
        );
        assert_eq!(
            input.recorded(),
            vec![
                KeyEvent::down(KEY_C),
                KeyEvent::up(KEY_C),
                KeyEvent::down(KEY_B),
                KeyEvent::up(KEY_B),
            ]
        );
        assert_eq!(input.batches().len(), 2);
        assert_eq!(clock.recorded_sleeps(), vec![Duration::from_millis(30)]);
        assert_eq!(MACRO_STEP_GAP, Duration::from_millis(30));
    }

    #[test]
    fn keys_are_not_blocked_by_the_lock() {
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::implicit(0));
        state.toggle_lock();
        press_keys("map", &mut state, &input, &clock);
        assert_eq!(
            input.recorded(),
            vec![KeyEvent::down(KEY_M), KeyEvent::up(KEY_M)]
        );
    }

    #[test]
    fn keys_report_continue() {
        let outcome = press_keys(
            "sequence",
            &mut RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            &FakeInputSender::new(),
            &FakeClock::new(),
        );
        assert_eq!(outcome, ActionOutcome::Continue);
    }

    #[test]
    fn keys_render_as_keys_kind() {
        let render = query_render_state(
            &keys_template(),
            &RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            1,
        );
        let map = render.pages[0]
            .components
            .iter()
            .find(|c| c.id == "map")
            .unwrap();
        assert_eq!(map.action_kind, ActionKind::Keys);
        let dump = format!("{render:?}");
        assert!(!dump.contains("ScanCode") && !dump.contains("KeyChord"));
    }

    #[test]
    fn render_state_carries_the_theme() {
        let catalog = ThemeCatalog::new(vec![TokenSpec {
            path: TokenPath::new("color.button.background").unwrap(),
            default: TokenValue::Color(Srgb8 {
                r: 38,
                g: 42,
                b: 59,
            }),
            themeable: true,
            rule: TokenRule::Any,
        }])
        .unwrap();
        let theme = catalog
            .resolve(vec![(
                "color.button.background".into(),
                TokenValue::Color(Srgb8 {
                    r: 30,
                    g: 30,
                    b: 46,
                }),
            )])
            .unwrap();
        let template = template_fixture().builder().theme(theme).build().unwrap();

        let render = query_render_state(
            &template,
            &RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            1,
        );

        assert_eq!(
            render.theme,
            vec![ThemeVar {
                name: "--plinth-color-button-background".into(),
                value: "#1e1e2e".into(),
            }]
        );
    }

    #[test]
    fn render_state_carries_rows_and_cols() {
        let at = |id: &str, row: u16, col: u16| {
            ComponentBuilder::button(id).at(row, col).label(id).build()
        };
        let template = TemplateFixture::new()
            .page(vec![at("a", 0, 0), at("b", 2, 1), at("c", 1, 3)])
            .build();

        let render = query_render_state(
            &template,
            &RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            1,
        );

        let page = &render.pages[0];
        assert_eq!((page.rows, page.cols), (3, 4));
        let cells: Vec<(u16, u16)> = page.components.iter().map(|c| (c.row, c.col)).collect();
        assert_eq!(cells, vec![(0, 0), (2, 1), (1, 3)]);
    }

    #[test]
    fn sidebar_is_ordered_by_row() {
        let at = |id: &str, row: u16, col: u16| {
            ComponentBuilder::button(id).at(row, col).label(id).build()
        };
        let template = TemplateFixture::new()
            .page(vec![at("next", 0, 0)])
            // Written out of order: the column shows them by `row`, then `col`.
            .sidebar(vec![
                at("quit", 2, 0),
                at("lock", 0, 1),
                at("switch", 1, 0),
                at("first", 0, 0),
            ])
            .build();

        let render = query_render_state(
            &template,
            &RuntimeState::new(SidebarSide::Right, PageId::implicit(0)),
            1,
        );

        let ids: Vec<&str> = render.sidebar.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["first", "lock", "switch", "quit"]);
    }
}
