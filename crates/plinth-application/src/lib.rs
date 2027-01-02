//! `plinth-application` — use cases and **port definitions**.
//!
//! Depends only on `plinth-domain`. No infrastructure crate or logic from any
//! specific game enters here: the CI fitness test verifies this by checking
//! those crates aren't imported.

pub mod app_templates;
pub mod devices;
pub mod dto;
pub mod editing;
pub mod key_hub;
pub mod plan;
pub mod ports;
pub mod template_error;
pub mod theme_css;
pub mod usecases;
pub mod widget_name;
pub mod widgets;

#[cfg(feature = "testing")]
pub mod testing;

#[cfg(all(test, feature = "testing"))]
mod press_golden;

pub use app_templates::{
    AppFollow, AppName, Association, Front, FrontApp, OpenApp, Question, Run, STEADY,
};
pub use devices::{Device, DeviceId, DevicePrefs, Devices, PanelId, UprightBar};
pub use dto::{
    ActionKind, ActiveView, ComponentView, Crumb, CurrentView, GestureView, PageView, RenderState,
    ThemeVar, WidgetUnit, WidgetValueView, WidgetView,
};
pub use editing::{
    changes, parts_of, seem_the_same, tells, BackgroundOf, ByHand, Cell, Change, EditAction,
    EditApart, EditButton, EditError, EditFace, EditFolder, EditGesture, EditLooks, EditPage,
    EditPart, EditStep, EditTemplate, EditTheme, EditWidget, Look, OnPanel, Picture,
    PictureProblem, Place, Seen,
};
pub use key_hub::{HubSender, KeyHub};
pub use plan::{compile, run_plan, Op, Plan, TimedOp};
pub use ports::{
    ApplicationsStore, Background, Bin, BinError, Binned, Clock, ConfigStore, CursorKeeper,
    DeviceStore, DisplayNames, DisplayWatcher, FrontAppReader, GameKeybindProvider, InputError,
    InputSender, InstanceError, InstanceLock, KeyEvent, KeyLabels, KeyValue, LaunchError,
    Launchers, LoopJob, NoBackground, NoCursorKeeper, NoLaunchers, NoReadings, OnePlugin, OpenApps,
    PlacementError, PluginPrefs, PluginStore, Prefs, ProviderError, ReadError, ResolveError,
    ScreenNotice, ScreenWatcher, SingleInstance, StoreError, StoreProblem, SystemReadings,
    TemplateError, TemplateSource, WatchError, WindowPlacement,
};
pub use template_error::{
    IconProblem, ImageProblem, KeyProblem, LineColumn, ReadProblem, ShapeProblem, ShapeType,
    ThemeProblem, VersionProblem,
};
pub use usecases::{
    load_template, navigate, press, query_render_state, query_render_state_with, read_sources,
    reading_now, refresh_keybinds, release_all, switch_sidebar_side, toggle_lock, AppError,
    Outcome, MACRO_STEP_GAP,
};
pub use widgets::{
    ask_widgets, check_colours, check_widgets, drawing_colours, look_colours, look_failures,
    look_key, read_for_widgets, resolve, takes_part, Asked, Behind, ColourNote, LookCard,
    LookColours, LookFailure, NoWidgets, NotingStops, Origin, PartCard, PartKind, Resolved, Said,
    Setting, SettingKind, Shape, Stopped, WidgetCard, WidgetError, WidgetNote, WidgetRead, Widgets,
    ASK_EVERY,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use crate::usecases::{can_unlock, image_id};
    use plinth_domain::show::{Condition, Face};
    use plinth_domain::testing::{launch, ComponentBuilder, TemplateFixture};
    use plinth_domain::{
        Action, ActionCatalog, ActionId, AfterPress, AppAction, Component, ComponentId, DeckId,
        DomainError, Folder, FolderId, GameAction, Gesture, ImageAsset, ImageKind, ImagePath,
        ImageRef, KeyBinding, KeyChord, KeyMacro, NavIntent, NavTransition, Page, PageId, Refusal,
        RuntimeState, ScanCode, SchemaVersion, Sequence, Show, SidebarSide, Source, Srgb8, Step,
        Stroke, Template, TemplateBuilder, ThemeCatalog, ThemeOverrides, TokenPath, TokenRule,
        TokenSpec, TokenValue, ViewKey,
    };
    use std::collections::BTreeMap;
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

    /// A 2-page template: page0 with two game buttons; page1 with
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
                KeyBinding::new(vec![
                    Stroke::held(KeyChord::single(KEY_SHIFT), Duration::from_millis(80)),
                    Stroke::tap(KeyChord::single(KEY_T)),
                ])
                .unwrap(),
            ),
            (
                GameAction(ActionId::new("v_toggle_shield")),
                KeyBinding::new(vec![Stroke::tap(KeyChord::single(KEY_T))]).unwrap(),
            ),
        ];
        FakeKeybindProvider::new(bindings, catalog)
    }

    /// The id `p<n>`, which `TemplateFixture::page` gives the page at `n`.
    fn page_id(n: usize) -> PageId {
        PageId::declared(&format!("p{n}")).unwrap()
    }

    /// The root view of page `n`: `root/p<n>`.
    fn view(n: usize) -> ViewKey {
        ViewKey::root(page_id(n))
    }

    /// A state of [`template`] on its page `n`.
    fn on_page(n: usize) -> RuntimeState {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
        navigate(&mut state, &template, &NavIntent::GoToPage(page_id(n))).unwrap();
        state
    }

    /// Two pages that lead to each other: page 0 with `next`, page 1 with
    /// `back`; the sidebar with `lock`.
    fn two_way() -> Template {
        TemplateFixture::new()
            .page(vec![comp(
                "next",
                0,
                Action::App(AppAction::Navigate(NavIntent::NextPage)),
            )])
            .page(vec![comp(
                "back",
                0,
                Action::App(AppAction::Navigate(NavIntent::PrevPage)),
            )])
            .sidebar(vec![comp("lock", 0, Action::App(AppAction::ToggleLock))])
            .build()
    }

    #[test]
    fn game_button_emits_exact_sequence_with_timing() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();

        press(
            &ComponentId::new("lock_target"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
            &NoBackground,
        )
        .unwrap();

        // Held shift: down, [sleep], up ; then a tap of t: down, up.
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
    fn action_not_bound_path() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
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

        let err = press(
            &ComponentId::new("eject"),
            Gesture::Tap,
            &view(0),
            &tmpl,
            &mut state,
            &input,
            &provider,
            &clock,
            &NoBackground,
        )
        .unwrap_err();

        assert!(matches!(
            err,
            AppError::Domain(DomainError::ActionNotBound(_))
        ));
        assert!(input.recorded().is_empty());
    }

    #[test]
    fn a_locked_unbound_key_is_refused_by_the_lock_first() {
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("eject")
                .at(0, 0)
                .label("eject")
                .tap(Action::Game(GameAction(ActionId::new("v_unbound"))))
                .disabled_when_locked(true)
                .build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.toggle_lock();
        let input = FakeInputSender::new();

        let result = press(
            &ComponentId::new("eject"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        );

        assert!(
            matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
            "{result:?}"
        );
        assert!(input.recorded().is_empty());
    }

    #[test]
    fn app_button_never_emits_input() {
        // `next` is on page 0 of `two_way`, the page on screen.
        let template = two_way();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();

        press(
            &ComponentId::new("next"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
            &NoBackground,
        )
        .unwrap();

        assert_eq!(state.nav().current(), ViewKey::root(page_id(1)));
        assert!(
            input.recorded().is_empty(),
            "an app button never injects keys"
        );
    }

    #[test]
    fn navigation_blocked_when_locked() {
        // `next` is on page 0 of `two_way`, the page on screen.
        let template = two_way();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();

        // Engage the lock via the sidebar button.
        press(
            &ComponentId::new("lock"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
            &NoBackground,
        )
        .unwrap();
        assert!(state.is_locked());
        let before = state.clone();

        let err = press(
            &ComponentId::new("next"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
            &NoBackground,
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::LockEngaged)));
        assert_eq!(state.nav().current(), view(0));
        assert!(input.recorded().is_empty());
        assert_eq!(state, before);
    }

    #[test]
    fn a_go_to_page_button_jumps_to_its_page() {
        let template = TemplateFixture::new()
            .page(vec![comp(
                "jump",
                0,
                Action::App(AppAction::Navigate(NavIntent::GoToPage(page_id(2)))),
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
        let jump = |state: &mut RuntimeState, input: &FakeInputSender| {
            press(
                &ComponentId::new("jump"),
                Gesture::Tap,
                &state.nav().current(),
                &template,
                state,
                input,
                &provider(),
                &FakeClock::new(),
                &NoBackground,
            )
        };

        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FakeInputSender::new();
        assert!(matches!(
            jump(&mut state, &input),
            Ok(Outcome { quit: false, .. })
        ));
        assert_eq!(state.nav().current(), ViewKey::root(page_id(2)));
        assert!(input.recorded().is_empty());

        let mut locked = RuntimeState::new(SidebarSide::Right, page_id(0));
        locked.toggle_lock();
        assert!(matches!(
            jump(&mut locked, &input),
            Err(AppError::Refused(Refusal::LockEngaged))
        ));
        assert_eq!(locked.nav().current(), ViewKey::root(page_id(0)));
    }

    #[test]
    fn next_button_on_the_last_page_is_an_edge() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FakeInputSender::new();
        navigate(&mut state, &template, &NavIntent::GoToPage(page_id(1))).unwrap();
        let err = press(
            &ComponentId::new("next"),
            Gesture::Tap,
            &view(1),
            &template,
            &mut state,
            &input,
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::Edge)));
        assert_eq!(state.nav().current(), ViewKey::root(page_id(1)));
        assert!(input.recorded().is_empty());
    }

    #[test]
    fn go_to_page_out_of_range() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let err = navigate(&mut state, &template, &NavIntent::GoToPage(page_id(9))).unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::NotAvailable)));
    }

    #[test]
    fn navigate_reports_the_transition() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
        let mut go = |intent: NavIntent| navigate(&mut state, &template, &intent);

        assert!(matches!(go(NavIntent::NextPage), Ok(NavTransition::Next)));
        let first = || NavIntent::GoToPage(page_id(0));
        assert!(matches!(go(first()), Ok(NavTransition::Prev)));
        assert!(matches!(go(first()), Ok(NavTransition::None)));
        assert!(matches!(
            go(NavIntent::GoToPage(page_id(1))),
            Ok(NavTransition::Next)
        ));
        assert!(matches!(
            go(NavIntent::NextPage),
            Err(AppError::Refused(Refusal::Edge))
        ));
    }

    #[test]
    fn the_swipe_follows_the_template_s_lock_rule() {
        let two_pages = |written: Option<bool>| {
            template_fixture()
                .builder()
                .swipe_disabled_when_locked(written)
                .build()
                .unwrap()
        };
        for (written, through) in [(None, false), (Some(true), false), (Some(false), true)] {
            let template = two_pages(written);
            let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
            assert!(
                query_render_state(&template, &state, 1, false).can_swipe,
                "{written:?}"
            );

            state.toggle_lock();
            assert_eq!(
                query_render_state(&template, &state, 1, false).can_swipe,
                through,
                "{written:?}"
            );
            let swiped = navigate(&mut state, &template, &NavIntent::NextPage);
            if through {
                assert!(matches!(swiped, Ok(NavTransition::Next)), "{written:?}");
                assert_eq!(state.nav().current(), view(1));
            } else {
                assert!(
                    matches!(swiped, Err(AppError::Refused(Refusal::LockEngaged))),
                    "{written:?}"
                );
                assert_eq!(state.nav().current(), view(0));
            }
            assert!(state.is_locked());
        }
    }

    #[test]
    fn unknown_component_errors() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();
        let err = press(
            &ComponentId::new("ghost"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
            &NoBackground,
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
        let mut state = RuntimeState::new(SidebarSide::Left, page_id(0));
        // A press first: the projection does not depend on pressing.
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let provider = provider();
        press(
            &ComponentId::new("shield"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider,
            &clock,
            &NoBackground,
        )
        .unwrap();

        let render = query_render_state(&template, &state, 1, false);
        assert_eq!(render.view.page_count, 2);
        assert_eq!(render.sidebar_side, SidebarSide::Left);
        let shield = render
            .view
            .page
            .components
            .iter()
            .find(|c| c.id == "shield")
            .unwrap();
        assert_eq!(shield.action_kind, ActionKind::Game);

        // --- DTO-omission test ---
        // `RenderState` describes what to render, never which key is emitted.
        // This structural check (via the Debug representation) fails if a key
        // code ever leaks into the DTO, forcing a conscious decision.
        let dump = format!("{render:?}");
        assert!(
            !dump.contains("ScanCode") && !dump.contains("KeyEvent") && !dump.contains("Stroke"),
            "RenderState must not expose resolved key codes: {dump}"
        );
    }

    #[test]
    fn the_render_state_names_the_view_on_screen() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());

        let render = query_render_state(&template, &state, 1, false);
        assert_eq!(render.view.key, ViewKey::root(page_id(0)));
        assert_eq!(render.view.page_index, 0);
        assert_eq!(render.view.page_count, 2);
        assert_eq!(ids(&render.view.page), ["lock_target", "shield"]);

        navigate(&mut state, &template, &NavIntent::NextPage).unwrap();
        let render = query_render_state(&template, &state, 1, false);
        assert_eq!(render.view.key, ViewKey::root(page_id(1)));
        assert_eq!(render.view.page_index, 1);
        assert_eq!(render.view.page_count, 2);
        assert_eq!(ids(&render.view.page), ["next"]);
    }

    #[test]
    fn a_folder_page_shows_its_own_background() {
        let image = |path: &str| ImageAsset {
            origin: plinth_domain::ImageOrigin::File(ImagePath::parse(path).unwrap()),
            kind: ImageKind::Png,
            width: 1,
            height: 1,
            animated: false,
            bytes: vec![1u8, 2, 3].into(),
        };
        let raid = FolderId::new("raid").unwrap();
        let (a, b) = (ImageRef(0), ImageRef(1));
        let page =
            |n: usize, components: Vec<Component>| Page::new(page_id(n), components).unwrap();
        let open = comp(
            "open",
            0,
            Action::App(AppAction::Navigate(NavIntent::OpenFolder(raid.clone()))),
        );
        let back = comp("back", 0, Action::App(AppAction::Navigate(NavIntent::Back)));
        let template = TemplateBuilder::new(SchemaVersion::V1_0, TemplateFixture::metadata())
            .pages(vec![
                page(
                    0,
                    vec![comp(
                        "next",
                        0,
                        Action::App(AppAction::Navigate(NavIntent::NextPage)),
                    )],
                ),
                page(1, vec![open]).with_background(Some(a)),
            ])
            .folders(vec![Folder::new(
                raid.clone(),
                AfterPress::Close,
                vec![page(0, vec![back]).with_background(Some(b))],
            )
            .unwrap()])
            .images(vec![image("a.png"), image("b.png")])
            .build()
            .unwrap();
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
        navigate(&mut state, &template, &NavIntent::GoToPage(page_id(1))).unwrap();
        let background = |state: &RuntimeState| {
            query_render_state(&template, state, 1, false)
                .view
                .page
                .background_id
        };
        assert_eq!(background(&state), Some(image_id(1, a)));

        navigate(&mut state, &template, &NavIntent::OpenFolder(raid.clone())).unwrap();
        assert_eq!(
            state.nav().current(),
            ViewKey::new(DeckId::Folder(raid), page_id(0))
        );
        assert_eq!(background(&state), Some(image_id(1, b)));
    }

    /// The ids of a page's components, in order.
    fn ids(page: &PageView) -> Vec<&str> {
        page.components.iter().map(|c| c.id.as_str()).collect()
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
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FakeInputSender::new();
        let outcome = press(
            &ComponentId::new("quit"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
        .unwrap();
        assert_eq!(
            outcome,
            Outcome {
                transition: NavTransition::None,
                quit: true,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
        assert!(input.recorded().is_empty());
    }

    fn notes() -> plinth_domain::LauncherName {
        plinth_domain::LauncherName::new("notes").unwrap()
    }

    #[test]
    fn a_launch_press_reports_its_launcher() {
        let template = template_fixture()
            .page(vec![comp("notes", 0, launch("notes"))])
            .build();
        let mut state = on_page(0);
        navigate(&mut state, &template, &NavIntent::GoToPage(page_id(2))).unwrap();
        let before = state.clone();
        let input = FakeInputSender::new();
        let clock = FakeClock::new();
        let outcome = press(
            &ComponentId::new("notes"),
            Gesture::Tap,
            &view(2),
            &template,
            &mut state,
            &input,
            &provider(),
            &clock,
            &NoBackground,
        )
        .unwrap();
        assert_eq!(
            outcome,
            Outcome {
                transition: NavTransition::None,
                quit: false,
                toggle_mouse_guard: false,
                launch: Some(notes()),
            }
        );
        // The engine only reports it: nothing sent, nothing waited, the view as it was.
        assert!(input.recorded().is_empty());
        assert!(clock.recorded_sleeps().is_empty());
        assert_eq!(state, before);

        // Any other press names none.
        let mut state = on_page(0);
        let other = press(
            &ComponentId::new("lock_target"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &FakeInputSender::new(),
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
        .unwrap();
        assert_eq!(other.launch, None);
    }

    #[test]
    fn a_launch_never_closes_its_folder() {
        let template = TemplateFixture::new()
            .page(vec![comp(
                "open",
                0,
                Action::App(AppAction::Navigate(NavIntent::OpenFolder(
                    FolderId::new("apps").unwrap(),
                ))),
            )])
            .folder(
                "apps",
                AfterPress::Close,
                vec![vec![
                    comp("notes", 0, launch("notes")),
                    comp("back", 1, Action::App(AppAction::Navigate(NavIntent::Back))),
                ]],
            )
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        navigate(
            &mut state,
            &template,
            &NavIntent::OpenFolder(FolderId::new("apps").unwrap()),
        )
        .unwrap();
        let in_folder = state.nav().current();
        let outcome = press(
            &ComponentId::new("notes"),
            Gesture::Tap,
            &in_folder,
            &template,
            &mut state,
            &FakeInputSender::new(),
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
        .unwrap();
        assert_eq!(outcome.launch, Some(notes()));
        assert_eq!(outcome.transition, NavTransition::None);
        assert_eq!(state.nav().current(), in_folder);
    }

    #[test]
    fn quit_is_blocked_when_locked() {
        let template = template_with_quit();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.toggle_lock();
        let before = state.clone();
        let err = press(
            &ComponentId::new("quit"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &FakeInputSender::new(),
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Refused(Refusal::LockEngaged)));
        assert_eq!(state, before);
    }

    /// The lock, a mouse button and one the lock blocks
    /// (`disabled_when_locked: true`) in the sidebar.
    fn template_with_mouse() -> Template {
        TemplateFixture::new()
            .page(vec![comp("lock_target", 0, Action::Game(target_lock()))])
            .sidebar(vec![
                comp("lock", 0, Action::App(AppAction::ToggleLock)),
                comp("mouse", 0, Action::App(AppAction::ToggleMouseGuard)),
                ComponentBuilder::button("mouse_locked")
                    .label("mouse_locked")
                    .tap(Action::App(AppAction::ToggleMouseGuard))
                    .disabled_when_locked(true)
                    .build(),
            ])
            .build()
    }

    /// A tap on `id` of [`template_with_mouse`] from `state`.
    fn tap_mouse(id: &str, state: &mut RuntimeState) -> Result<Outcome, AppError> {
        press(
            &ComponentId::new(id),
            Gesture::Tap,
            &view(0),
            &template_with_mouse(),
            state,
            &FakeInputSender::new(),
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
    }

    #[test]
    fn the_mouse_button_is_reported_and_changes_no_view() {
        let flipped = Outcome {
            transition: NavTransition::None,
            quit: false,
            toggle_mouse_guard: true,
            launch: None,
        };
        let open = RuntimeState::new(SidebarSide::Right, page_id(0));
        let mut locked = open.clone();
        locked.toggle_lock();
        // Unlocked, both report it; locked, only the one the lock allows.
        for (before, id) in [
            (&open, "mouse"),
            (&open, "mouse_locked"),
            (&locked, "mouse"),
        ] {
            let mut state = before.clone();
            assert_eq!(tap_mouse(id, &mut state).unwrap(), flipped, "{id}");
            assert_eq!(&state, before, "{id}");
        }
        let mut state = locked.clone();
        let err = tap_mouse("mouse_locked", &mut state).unwrap_err();
        assert!(
            matches!(err, AppError::Refused(Refusal::LockEngaged)),
            "{err:?}"
        );
        assert_eq!(state, locked);
        // Any other press does not report it.
        let mut state = open.clone();
        assert!(
            !tap_mouse("lock_target", &mut state)
                .unwrap()
                .toggle_mouse_guard
        );
    }

    #[test]
    fn quit_allowed_while_locked_quits() {
        let template = TemplateFixture::new()
            .page(vec![comp("lock_target", 0, Action::Game(target_lock()))])
            .sidebar(vec![
                comp("lock", 0, Action::App(AppAction::ToggleLock)),
                ComponentBuilder::button("quit")
                    .label("quit")
                    .tap(Action::App(AppAction::Quit))
                    .disabled_when_locked(false)
                    .build(),
            ])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.toggle_lock();
        let input = FakeInputSender::new();
        let outcome = press(
            &ComponentId::new("quit"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        );
        assert_eq!(
            outcome.unwrap(),
            Outcome {
                transition: NavTransition::None,
                quit: true,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
        assert!(state.is_locked());
        assert!(input.recorded().is_empty());
    }

    // --- Whether the lock can still be taken off ---

    /// The CPU, with `tap` while it is above 80%.
    fn hot(tap: Option<Action>) -> Show {
        Show {
            source: Source::SystemCpu,
            every_ms: None,
            faces: vec![Face {
                condition: Condition::Above(80),
                label: None,
                sublabel: None,
                icon: None,
                image: None,
                style: ThemeOverrides::default(),
                tone: None,
                tap,
                languages: BTreeMap::new(),
            }],
            decimal_mark: '.',
        }
    }

    fn next_page() -> AppAction {
        AppAction::Navigate(NavIntent::NextPage)
    }

    fn nav(intent: NavIntent) -> Action {
        Action::App(AppAction::Navigate(intent))
    }

    fn opens(folder: &str) -> Action {
        nav(NavIntent::OpenFolder(FolderId::new(folder).unwrap()))
    }

    /// The button `id` with `action`, which the lock lets through.
    fn free(id: &str, col: u16, action: Action) -> Component {
        let button = ComponentBuilder::button(id).at(0, col).label(id);
        button.tap(action).disabled_when_locked(false).build()
    }

    fn the_lock(id: &str, col: u16) -> Component {
        comp(id, col, Action::App(AppAction::ToggleLock))
    }

    /// Whether a panel locked on the first page of `template` could be unlocked.
    fn unlocks(template: &Template) -> bool {
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
        state.toggle_lock();
        let before = state.clone();
        let can = can_unlock(&state, template, &provider());
        assert_eq!(state, before);
        can
    }

    /// `button` on the first of two pages, and the lock on the second.
    fn lock_after(button: Component) -> TemplateFixture {
        TemplateFixture::new()
            .page(vec![button])
            .page(vec![the_lock("lock", 0)])
    }

    #[test]
    fn the_lock_is_got_to_by_what_works_with_it_on() {
        let next = || nav(NavIntent::NextPage);
        let keys = || Action::Keys(KeyMacro::new(vec![KeyChord::single(KEY_T)]).unwrap());
        let steps = |first: Step| {
            Action::Sequence(Sequence::new(vec![first, Step::App(next_page())]).unwrap())
        };
        let game = |id: &str| Step::Game(GameAction(ActionId::new(id)));
        let held = |allowed| {
            let button = ComponentBuilder::button("held").label("held").tap(keys());
            let button = button.long_press(next());
            match allowed {
                true => button.disabled_when_locked(false).build(),
                false => button.build(),
            }
        };
        for (what, button, can) in [
            ("a tap the lock lets through", free("next", 0, next()), true),
            ("a tap it blocks", comp("next", 0, next()), false),
            ("a button that goes nowhere", free("t", 0, keys()), false),
            ("a long press", held(true), true),
            ("a long press it blocks", held(false), false),
            ("steps", free("s", 0, steps(game("v_toggle_shield"))), true),
            (
                "steps with no key",
                free("s", 0, steps(game("v_unbound"))),
                false,
            ),
        ] {
            assert_eq!(unlocks(&lock_after(button).build()), can, "{what}");
        }
    }

    #[test]
    fn the_lock_is_got_to_by_swiping_only_if_the_template_lets_it() {
        for (written, can) in [(None, false), (Some(true), false), (Some(false), true)] {
            let template = lock_after(comp("map", 0, nav(NavIntent::NextPage)));
            let template = template.builder().swipe_disabled_when_locked(written);
            assert_eq!(unlocks(&template.build().unwrap()), can, "{written:?}");
        }
    }

    /// What it shows then may be the face with other keys.
    #[test]
    fn a_tap_that_changes_with_what_the_button_shows_does_not_count() {
        let keys = Action::Keys(KeyMacro::new(vec![KeyChord::single(KEY_T)]).unwrap());
        for (tap, can) in [(Some(keys), false), (None, true)] {
            let steps = vec![Step::Wait(Duration::from_millis(1)), Step::App(next_page())];
            let steps = Action::Sequence(Sequence::new(steps).unwrap());
            let mut button = free("next", 0, steps);
            button.show = Some(hot(tap));
            assert_eq!(unlocks(&lock_after(button).build()), can);
        }
    }

    /// Into a folder and out of it to another page, and folders that open one
    /// another without end.
    #[test]
    fn the_lock_is_got_to_through_folders() {
        let template = |last: Component| {
            TemplateFixture::new()
                .page(vec![free("in", 0, opens("a"))])
                .page(vec![last])
                .folder(
                    "a",
                    AfterPress::Stay,
                    vec![vec![
                        free("ab", 0, opens("b")),
                        free("back", 1, nav(NavIntent::Back)),
                    ]],
                )
                .folder(
                    "b",
                    AfterPress::Stay,
                    vec![vec![
                        free("ba", 0, opens("a")),
                        free("out", 1, nav(NavIntent::GoToPage(page_id(1)))),
                    ]],
                )
                .build()
        };
        assert!(unlocks(&template(the_lock("lock", 0))));
        assert!(!unlocks(&template(comp(
            "map",
            0,
            nav(NavIntent::PrevPage)
        ))));
    }

    /// Eight folders that all open one another have over a hundred thousand ways
    /// through them: it gives up, and what is near is still found.
    #[test]
    fn a_maze_of_folders_ends() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let maze = |with_lock: Option<&str>| {
            let mut all = TemplateFixture::new().page(vec![free("in", 0, opens("a"))]);
            for from in names {
                let to = |(col, to): (usize, &&str)| {
                    free(&format!("{from}_{to}"), col as u16, opens(to))
                };
                let mut buttons: Vec<Component> = names.iter().enumerate().map(to).collect();
                buttons.push(comp(&format!("{from}_back"), 8, nav(NavIntent::Back)));
                if with_lock == Some(from) {
                    buttons.push(the_lock("lock", 9));
                }
                all = all.folder(from, AfterPress::Stay, vec![buttons]);
            }
            all.build()
        };
        assert!(unlocks(&maze(Some("h"))));
        assert!(!unlocks(&maze(None)));
    }

    #[test]
    fn a_nav_button_allowed_while_locked_moves() {
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("next")
                .label("next")
                .tap(Action::App(AppAction::Navigate(NavIntent::NextPage)))
                .disabled_when_locked(false)
                .build()])
            .page(vec![comp(
                "back",
                0,
                Action::App(AppAction::Navigate(NavIntent::PrevPage)),
            )])
            .sidebar(vec![comp("lock", 0, Action::App(AppAction::ToggleLock))])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.toggle_lock();
        let input = FakeInputSender::new();
        let outcome = press(
            &ComponentId::new("next"),
            Gesture::Tap,
            &view(0),
            &template,
            &mut state,
            &input,
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        );
        assert_eq!(
            outcome.unwrap(),
            Outcome {
                transition: NavTransition::Next,
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
        assert_eq!(state.nav().current(), view(1));
        assert!(state.is_locked());
        assert!(input.recorded().is_empty());
    }

    #[test]
    fn game_action_reports_continue() {
        let outcome = press(
            &ComponentId::new("lock_target"),
            Gesture::Tap,
            &view(0),
            &template_with_quit(),
            &mut RuntimeState::new(SidebarSide::Right, page_id(0)),
            &FakeInputSender::new(),
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
        .unwrap();
        assert_eq!(
            outcome,
            Outcome {
                transition: NavTransition::None,
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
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
    ) -> Outcome {
        press(
            &ComponentId::new(id),
            Gesture::Tap,
            &state.nav().current(),
            &keys_template(),
            state,
            input,
            &provider(),
            clock,
            &NoBackground,
        )
        .unwrap()
    }

    #[test]
    fn keys_single_step_emits_down_up() {
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());
        press_keys(
            "map",
            &mut RuntimeState::new(SidebarSide::Right, page_id(0)),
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
            &mut RuntimeState::new(SidebarSide::Right, page_id(0)),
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
        assert_eq!(input.batches().len(), 4);
        assert_eq!(
            clock.recorded_sleeps(),
            vec![
                Duration::from_millis(40),
                Duration::from_millis(40),
                Duration::from_millis(40),
            ]
        );
    }

    #[test]
    fn keys_sequence_sleeps_between_steps_only() {
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());
        press_keys(
            "sequence",
            &mut RuntimeState::new(SidebarSide::Right, page_id(0)),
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
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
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
            &mut RuntimeState::new(SidebarSide::Right, page_id(0)),
            &FakeInputSender::new(),
            &FakeClock::new(),
        );
        assert_eq!(
            outcome,
            Outcome {
                transition: NavTransition::None,
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
    }

    #[test]
    fn keys_render_as_keys_kind() {
        let render = query_render_state(
            &keys_template(),
            &RuntimeState::new(SidebarSide::Right, page_id(0)),
            1,
            false,
        );
        let map = render
            .view
            .page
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
        let theme = catalog
            .resolve(vec![(
                "color.button.background.rest".into(),
                TokenValue::Color(
                    Srgb8 {
                        r: 30,
                        g: 30,
                        b: 46,
                    }
                    .into(),
                ),
            )])
            .unwrap();
        let template = template_fixture().builder().theme(theme).build().unwrap();

        let render = query_render_state(
            &template,
            &RuntimeState::new(SidebarSide::Right, page_id(0)),
            1,
            false,
        );

        assert_eq!(
            render.theme,
            vec![ThemeVar {
                name: "--plinth-color-button-background-rest".into(),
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
            &RuntimeState::new(SidebarSide::Right, page_id(0)),
            1,
            false,
        );

        let page = &render.view.page;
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
            &RuntimeState::new(SidebarSide::Right, page_id(0)),
            1,
            false,
        );

        let ids: Vec<&str> = render.sidebar.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["first", "lock", "switch", "quit"]);
    }

    // --- Press: only what is on screen ---

    #[test]
    fn a_component_of_another_page_is_refused_without_keys() {
        let template = template();
        let mut state = on_page(1);
        let before = state.clone();
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());

        let result = press(
            &ComponentId::new("lock_target"),
            Gesture::Tap,
            &view(1),
            &template,
            &mut state,
            &input,
            &provider(),
            &clock,
            &NoBackground,
        );

        assert!(
            matches!(result, Err(AppError::Refused(Refusal::NotVisible))),
            "{result:?}"
        );
        assert!(input.recorded().is_empty());
        assert!(input.batches().is_empty());
        assert!(clock.recorded_sleeps().is_empty());
        assert_eq!(state, before);
    }

    #[test]
    fn a_stale_view_is_refused_without_keys() {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let before = state.clone();
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());

        // `lock_target` is on the view on screen: only the stale key stops it.
        let result = press(
            &ComponentId::new("lock_target"),
            Gesture::Tap,
            &view(1),
            &template,
            &mut state,
            &input,
            &provider(),
            &clock,
            &NoBackground,
        );
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::StaleView))),
            "{result:?}"
        );
        assert_eq!(state, before);

        // The sidebar goes stale too.
        let result = press(
            &ComponentId::new("lock"),
            Gesture::Tap,
            &view(1),
            &template,
            &mut state,
            &input,
            &provider(),
            &clock,
            &NoBackground,
        );
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::StaleView))),
            "{result:?}"
        );
        assert!(!state.is_locked());

        assert!(input.recorded().is_empty());
        assert!(input.batches().is_empty());
        assert!(clock.recorded_sleeps().is_empty());
        assert_eq!(state, before);
    }

    #[test]
    fn a_view_the_template_does_not_have_is_stale() {
        // A state of `template()` on its page 1, pressed against a template
        // of one page.
        let mut state = on_page(1);
        let before = state.clone();
        let (input, clock) = (FakeInputSender::new(), FakeClock::new());

        let result = press(
            &ComponentId::new("map"),
            Gesture::Tap,
            &view(1),
            &keys_template(),
            &mut state,
            &input,
            &provider(),
            &clock,
            &NoBackground,
        );

        assert!(
            matches!(result, Err(AppError::Refused(Refusal::StaleView))),
            "{result:?}"
        );
        assert!(input.recorded().is_empty());
        assert!(clock.recorded_sleeps().is_empty());
        assert_eq!(state, before);
    }

    #[test]
    fn the_sidebar_is_pressable_on_every_view() {
        let template = template();
        let views: Vec<_> = template.views().collect();
        assert_eq!(views.len(), 2);
        for v in views {
            let key = v.key();
            let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
            navigate(
                &mut state,
                &template,
                &NavIntent::GoToPage(key.page().clone()),
            )
            .unwrap();
            let input = FakeInputSender::new();
            let tap = |state: &mut RuntimeState| {
                press(
                    &ComponentId::new("lock"),
                    Gesture::Tap,
                    key,
                    &template,
                    state,
                    &input,
                    &provider(),
                    &FakeClock::new(),
                    &NoBackground,
                )
            };

            let result = tap(&mut state);
            assert!(result.is_ok(), "{key}: {result:?}");
            assert!(state.is_locked(), "{key}: the lock is engaged");

            let result = tap(&mut state);
            assert!(result.is_ok(), "{key}: {result:?}");
            assert!(!state.is_locked(), "{key}: the lock is released");
            assert!(input.recorded().is_empty(), "{key}");
        }
    }

    #[test]
    fn press_checks_in_the_documented_order() {
        let template = template();
        let attempt = |id: &str, seen: usize, state: &mut RuntimeState| {
            let input = FakeInputSender::new();
            let result = press(
                &ComponentId::new(id),
                Gesture::Tap,
                &view(seen),
                &template,
                state,
                &input,
                &provider(),
                &FakeClock::new(),
                &NoBackground,
            );
            assert!(input.recorded().is_empty(), "`{id}` on {seen}: {result:?}");
            result
        };
        let locked = |mut state: RuntimeState| {
            state.toggle_lock();
            state
        };

        // Stale wins over not visible and over the lock.
        let mut state = locked(on_page(0));
        let result = attempt("next", 1, &mut state);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::StaleView))),
            "{result:?}"
        );

        // Not visible wins over the lock.
        let result = attempt("next", 0, &mut state);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::NotVisible))),
            "{result:?}"
        );

        // Stale wins over unknown.
        let result = attempt("ghost", 1, &mut on_page(0));
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::StaleView))),
            "{result:?}"
        );

        // On screen: the lock, then the edge.
        let result = attempt("next", 1, &mut locked(on_page(1)));
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
            "{result:?}"
        );
        let result = attempt("next", 1, &mut on_page(1));
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::Edge))),
            "{result:?}"
        );
    }

    #[test]
    fn press_reports_the_transition() {
        let tap = |id: &str, template: &Template, state: &mut RuntimeState| {
            press(
                &ComponentId::new(id),
                Gesture::Tap,
                &state.nav().current(),
                template,
                state,
                &FakeInputSender::new(),
                &provider(),
                &FakeClock::new(),
                &NoBackground,
            )
            .unwrap()
        };

        let with_quit = template_with_quit();
        let mut state = RuntimeState::new(SidebarSide::Right, with_quit.home().clone());
        assert_eq!(
            tap("quit", &with_quit, &mut state),
            Outcome {
                transition: NavTransition::None,
                quit: true,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
        assert_eq!(
            tap("lock_target", &with_quit, &mut state),
            Outcome {
                transition: NavTransition::None,
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
            }
        );

        // A previous-page button goes back.
        let two_way = two_way();
        let mut state = RuntimeState::new(SidebarSide::Right, two_way.home().clone());
        assert_eq!(
            tap("next", &two_way, &mut state),
            Outcome {
                transition: NavTransition::Next,
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
        assert_eq!(
            tap("back", &two_way, &mut state),
            Outcome {
                transition: NavTransition::Prev,
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
            }
        );
    }

    // --- Availability ---

    #[test]
    fn availability_is_what_a_press_would_not_refuse() {
        let nav = |intent: NavIntent| Action::App(AppAction::Navigate(intent));
        let template = TemplateFixture::new()
            .page(vec![
                comp("next0", 0, nav(NavIntent::NextPage)),
                comp("prev0", 1, nav(NavIntent::PrevPage)),
                comp("go1", 2, nav(NavIntent::GoToPage(page_id(1)))),
                comp("k0", 3, keys(vec![KeyChord::single(KEY_M)])),
                // A key the lock blocks and a navigation it lets through.
                ComponentBuilder::button("k1")
                    .at(0, 4)
                    .label("k1")
                    .tap(keys(vec![KeyChord::single(KEY_M)]))
                    .disabled_when_locked(true)
                    .build(),
                ComponentBuilder::button("n1")
                    .at(0, 5)
                    .label("n1")
                    .tap(nav(NavIntent::NextPage))
                    .disabled_when_locked(false)
                    .build(),
            ])
            .page(vec![
                comp("next1", 0, nav(NavIntent::NextPage)),
                comp("prev1", 1, nav(NavIntent::PrevPage)),
                comp("go0", 2, nav(NavIntent::GoToPage(page_id(0)))),
            ])
            .sidebar(vec![
                comp("lock", 0, Action::App(AppAction::ToggleLock)),
                comp("quit", 0, Action::App(AppAction::Quit)),
                comp("side", 0, Action::App(AppAction::SwitchSidebarSide)),
            ])
            .build();

        let mut seen = Vec::new();
        for n in 0..2 {
            for locked in [false, true] {
                let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
                navigate(&mut state, &template, &NavIntent::GoToPage(page_id(n))).unwrap();
                if locked {
                    state.toggle_lock();
                }
                let render = query_render_state(&template, &state, 1, false);
                for c in render.view.page.components.iter().chain(&render.sidebar) {
                    let result = press(
                        &ComponentId::new(&c.id),
                        Gesture::Tap,
                        &state.nav().current(),
                        &template,
                        &mut state.clone(),
                        &FakeInputSender::new(),
                        &provider(),
                        &FakeClock::new(),
                        &NoBackground,
                    );
                    let refused = matches!(result, Err(AppError::Refused(_)));
                    assert_eq!(
                        c.enabled, !refused,
                        "`{}` on page {n}, locked {locked}: {result:?}",
                        c.id
                    );
                    seen.push(c.enabled);
                }
            }
        }
        assert!(seen.contains(&true) && seen.contains(&false), "{seen:?}");
    }

    // --- After a press in a folder ---

    /// `root/p0` opens `raid` (`close`), whose page opens `marks`, which
    /// closes as `after` says. `marks` has two pages: a key, a next-page
    /// button and a way back on the first, a way back on the second. The
    /// sidebar has the lock and a key of its own.
    fn nested(after: AfterPress) -> Template {
        let nav = |intent: NavIntent| Action::App(AppAction::Navigate(intent));
        let open = |folder: &str| nav(NavIntent::OpenFolder(FolderId::new(folder).unwrap()));
        let map = || keys(vec![KeyChord::single(KEY_M)]);
        TemplateFixture::new()
            .page(vec![comp("open_raid", 0, open("raid"))])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![
                    comp("raid_back", 0, nav(NavIntent::Back)),
                    comp("open_marks", 1, open("marks")),
                ]],
            )
            .folder(
                "marks",
                after,
                vec![
                    vec![
                        comp("marks_back", 0, nav(NavIntent::Back)),
                        comp("marks_key", 1, map()),
                        comp("marks_next", 2, nav(NavIntent::NextPage)),
                    ],
                    vec![comp("marks_home", 0, nav(NavIntent::Home))],
                ],
            )
            .sidebar(vec![
                comp("lock", 0, Action::App(AppAction::ToggleLock)),
                comp("side_key", 0, map()),
            ])
            .build()
    }

    /// The view of page `n` of `folder`: `<folder>/p<n>`.
    fn in_folder(folder: &str, n: usize) -> ViewKey {
        ViewKey::new(DeckId::Folder(FolderId::new(folder).unwrap()), page_id(n))
    }

    /// A state of `template` on `marks/p0`, opened from `raid/p0`.
    fn in_marks(template: &Template) -> RuntimeState {
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
        for folder in ["raid", "marks"] {
            let folder = FolderId::new(folder).unwrap();
            navigate(&mut state, template, &NavIntent::OpenFolder(folder)).unwrap();
        }
        assert_eq!(state.nav().current(), in_folder("marks", 0));
        state
    }

    /// A press on `id` of the view on screen, with `input`.
    fn press_on<I: InputSender>(
        id: &str,
        template: &Template,
        state: &mut RuntimeState,
        input: &I,
    ) -> Result<Outcome, AppError> {
        press(
            &ComponentId::new(id),
            Gesture::Tap,
            &state.nav().current(),
            template,
            state,
            input,
            &provider(),
            &FakeClock::new(),
            &NoBackground,
        )
    }

    fn moved(transition: NavTransition) -> Outcome {
        Outcome {
            transition,
            quit: false,
            toggle_mouse_guard: false,
            launch: None,
        }
    }

    /// What `marks_key` and `side_key` send.
    fn map_keys() -> Vec<KeyEvent> {
        vec![KeyEvent::down(KEY_M), KeyEvent::up(KEY_M)]
    }

    #[test]
    fn a_key_in_a_closing_folder_closes_it() {
        let template = nested(AfterPress::Close);
        let mut state = in_marks(&template);
        let input = FakeInputSender::new();
        let outcome = press_on("marks_key", &template, &mut state, &input).unwrap();
        assert_eq!(input.recorded(), map_keys());
        assert_eq!(state.nav().current(), in_folder("raid", 0));
        assert_eq!(outcome, moved(NavTransition::Pop));
    }

    #[test]
    fn a_key_in_a_home_folder_goes_home() {
        let template = nested(AfterPress::Home);
        let mut state = in_marks(&template);
        let input = FakeInputSender::new();
        let outcome = press_on("marks_key", &template, &mut state, &input).unwrap();
        assert_eq!(input.recorded(), map_keys());
        assert_eq!(state.nav().current(), view(0));
        assert_eq!(outcome, moved(NavTransition::Pop));
    }

    #[test]
    fn a_key_in_a_staying_folder_stays() {
        let template = nested(AfterPress::Stay);
        let mut state = in_marks(&template);
        let input = FakeInputSender::new();
        let outcome = press_on("marks_key", &template, &mut state, &input).unwrap();
        assert_eq!(input.recorded(), map_keys());
        assert_eq!(state.nav().current(), in_folder("marks", 0));
        assert_eq!(outcome, moved(NavTransition::None));
    }

    #[test]
    fn an_app_button_in_a_folder_does_not_close_it() {
        let template = nested(AfterPress::Close);
        let mut state = in_marks(&template);
        let input = FakeInputSender::new();
        let outcome = press_on("marks_next", &template, &mut state, &input).unwrap();
        assert!(input.recorded().is_empty());
        assert_eq!(state.nav().current(), in_folder("marks", 1));
        assert_eq!(outcome, moved(NavTransition::Next));
    }

    #[test]
    fn a_sidebar_key_does_not_close_the_folder() {
        let template = nested(AfterPress::Close);
        let mut state = in_marks(&template);
        let input = FakeInputSender::new();
        let outcome = press_on("side_key", &template, &mut state, &input).unwrap();
        assert_eq!(input.recorded(), map_keys());
        assert_eq!(state.nav().current(), in_folder("marks", 0));
        assert_eq!(outcome, moved(NavTransition::None));
    }

    #[test]
    fn a_locked_key_in_a_folder_is_sent_and_does_not_move() {
        let template = nested(AfterPress::Close);
        let mut state = in_marks(&template);
        state.toggle_lock();
        let input = FakeInputSender::new();
        let outcome = press_on("marks_key", &template, &mut state, &input);
        assert_eq!(input.recorded(), map_keys());
        assert_eq!(state.nav().current(), in_folder("marks", 0));
        assert_eq!(outcome.unwrap(), moved(NavTransition::None));
    }

    #[test]
    fn a_failed_send_does_not_close_the_folder() {
        /// An input layer that refuses every batch.
        struct FailingInputSender;

        impl InputSender for FailingInputSender {
            fn emit(&self, _events: &[KeyEvent]) -> Result<(), InputError> {
                Err(InputError::System("the input layer is gone".into()))
            }
        }

        let template = nested(AfterPress::Close);
        let mut state = in_marks(&template);
        let result = press_on("marks_key", &template, &mut state, &FailingInputSender);
        assert!(
            matches!(&result, Err(AppError::Input(InputError::System(why))) if why == "the input layer is gone"),
            "{result:?}"
        );
        assert_eq!(state.nav().current(), in_folder("marks", 0));
    }
}
