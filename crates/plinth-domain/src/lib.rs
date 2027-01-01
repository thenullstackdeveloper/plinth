//! `plinth-domain` — the product's language, pure and game-agnostic.
//!
//! This crate depends on no infrastructure crate and no logic specific to any
//! particular game. It is the architecture's golden rule: if any of that appears
//! here, it **won't compile**, and the CI fitness test catches it.

pub mod action;
pub mod catalog;
pub mod contrast;
pub mod error;
pub mod gesture;
pub mod image;
pub mod key;
pub mod language;
pub mod nav;
pub mod runtime;
pub mod show;
pub mod step;
pub mod template;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod theme;
pub mod view;
pub mod widget;

pub use action::{Action, ActionId, AppAction, GameAction, LauncherName, Ref};
pub use catalog::ActionCatalog;
pub use contrast::{
    button_failures, chip_failures, contrast, contrast_failures, luminance, nearest_told,
    needs_the_ground, theme_failures, ContrastFailure, Ground, Requirement, CONTRAST_PAIRS,
};
pub use error::{
    app_name, other_condition, ByLanguage, DomainError, FitArea, InvalidCode, Location, NamedPart,
    Refusal, TemplateInvalid,
};
pub use gesture::{Gesture, GestureTimes};
pub use image::{
    IconNameError, IconSet, ImageAsset, ImageFacts, ImageKind, ImageLimits, ImageMeasure,
    ImageOrigin, ImagePath, ImagePolicy, ImageProblem, ImageRef, ImageUse, NamedIcon, PathProblem,
    UnsupportedImage,
};
pub use key::{
    limits, ComponentPosition, KeyBinding, KeyChord, KeyMacro, ScanCode, SchemaVersion,
    SidebarSide, Stroke, VisualProps,
};
pub use language::{choose, decimal_mark, FaceEntry, LanguageEntry, LanguageTag};
pub use nav::{DeckIndex, NavIntent, NavState, NavTransition};
pub use runtime::{Activity, LockRule, RuntimeState};
pub use show::{ClockFormat, LocalTime, MemoryUnit, MemoryUse, Reading, Show, Source};
pub use step::{Sequence, Step};
pub use template::{
    key_capacity_with, sidebar_capacity_with, AfterPress, BarShape, Component, ComponentId,
    Container, Effects, Folder, HoldEffect, LongPressEffect, Page, PageTransition, PanelToggle,
    PressEffect, Room, Sidebar, Template, TemplateBuilder, TemplateMetadata, TemplateTitle,
    TitleProblem, Visible, MAX_TITLE_CHARS,
};
pub use theme::{
    must_be_opaque, AliasProblem, GridSize, Hundredths, OpaqueReason, PanelSize, Rgba8, Srgb8,
    Theme, ThemeCatalog, ThemeDelta, ThemeOverrides, TokenKind, TokenPath, TokenRule, TokenSpec,
    TokenValue, LAYOUT_TOKENS, ROLE_TOKENS, STYLE_TOKENS,
};
pub use view::{
    DeckId, DisplayName, FolderId, IdProblem, InvalidViewId, NameError, NameProblem, PageId,
    ViewKey, MAX_DISPLAY_NAME_CHARS,
};
pub use widget::{
    Level, ParamValue, PartValue, Readings, Values, WidgetAnswer, WidgetAsk, WidgetLooks,
    WidgetName, WidgetUse, WidgetValue, Word,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{ComponentBuilder, TemplateFixture};
    use std::time::Duration;

    /// The id `p<n>`, which `TemplateFixture::page` gives the page at `n`.
    fn page_id(n: usize) -> PageId {
        PageId::declared(&format!("p{n}")).unwrap()
    }

    fn catalog() -> ActionCatalog {
        ActionCatalog::from_actions([ActionId::new("v_target_lock"), ActionId::new("v_eject")])
    }

    #[test]
    fn resolve_known_game_action() {
        let action = catalog().resolve("v_target_lock").unwrap();
        assert_eq!(
            action,
            Action::Game(GameAction(ActionId::new("v_target_lock")))
        );
    }

    #[test]
    fn resolve_app_action() {
        assert_eq!(
            catalog().resolve("app.toggle_lock").unwrap(),
            Action::App(AppAction::ToggleLock)
        );
        assert_eq!(
            catalog().resolve("app.go_to_page:p3").unwrap(),
            Action::App(AppAction::Navigate(NavIntent::GoToPage(page_id(3))))
        );
    }

    #[test]
    fn go_to_page_names_a_declared_page() {
        assert_eq!(
            catalog().resolve("app.go_to_page:main"),
            Ok(Action::App(AppAction::Navigate(NavIntent::GoToPage(
                PageId::declared("main").unwrap()
            ))))
        );
        for raw in ["app.go_to_page:3", "app.go_to_page:Main", "app.go_to_page:"] {
            assert_eq!(
                catalog().resolve(raw),
                Err(InvalidCode::UnknownAction(raw.to_string()).into()),
                "`{raw}`"
            );
        }
    }

    #[test]
    fn folder_actions_resolve() {
        let navigate = |intent| Ok(Action::App(AppAction::Navigate(intent)));
        assert_eq!(catalog().resolve("app.back"), navigate(NavIntent::Back));
        assert_eq!(catalog().resolve("app.home"), navigate(NavIntent::Home));
        assert_eq!(
            catalog().resolve("app.open_folder:raid"),
            navigate(NavIntent::OpenFolder(FolderId::new("raid").unwrap()))
        );
        for raw in ["app.open_folder:Raid", "app.open_folder:"] {
            assert_eq!(
                catalog().resolve(raw),
                Err(InvalidCode::UnknownAction(raw.to_string()).into()),
                "`{raw}`"
            );
        }
    }

    fn launch(name: &str) -> AppAction {
        AppAction::Launch(LauncherName::new(name).unwrap())
    }

    #[test]
    fn launch_names_a_launcher() {
        assert_eq!(
            catalog().resolve("app.launch:discord"),
            Ok(Action::App(launch("discord")))
        );
        let longest = "a".repeat(LauncherName::MAX_LEN);
        for name in ["0", "steam_2", "battle-net", longest.as_str()] {
            assert_eq!(
                catalog().resolve(&format!("app.launch:{name}")),
                Ok(Action::App(launch(name))),
                "`{name}`"
            );
        }
        assert_eq!(launch("discord").reserved_name(), "app.launch");
    }

    #[test]
    fn a_launch_name_is_checked() {
        let too_long = format!("app.launch:{}", "a".repeat(LauncherName::MAX_LEN + 1));
        for raw in [
            "app.launch:",
            "app.launch:Discord",
            r"app.launch:C:\x.exe",
            "app.launch:a b",
            "app.launch:_a",
            "app.launch:-a",
            "app.launch:discord://",
            too_long.as_str(),
        ] {
            assert_eq!(
                catalog().resolve(raw),
                Err(InvalidCode::UnknownAction(raw.to_string()).into()),
                "`{raw}`"
            );
        }
    }

    #[test]
    fn a_launch_is_blocked_by_the_lock() {
        let pages = three_pages();
        let action = launch("notes");
        let rule = LockRule::default_for(&Action::App(action.clone()));
        assert_eq!(rule, LockRule::Blocks);

        let mut locked = RuntimeState::new(SidebarSide::Right, page_id(0));
        locked.toggle_lock();
        let mut state = locked.clone();
        assert_eq!(
            state.apply(&action, &pages, rule),
            Err(Refusal::LockEngaged)
        );
        assert_eq!(state, locked);
        // A template may let it through, and then it opens without moving.
        assert_eq!(
            state.apply(&action, &pages, LockRule::Allows),
            Ok(NavTransition::None)
        );
        assert_eq!(state, locked);
        // Unlocked, it goes through and the view stays.
        let mut open = RuntimeState::new(SidebarSide::Right, page_id(1));
        let before = open.clone();
        assert!(open.can(&action, &pages, rule));
        assert_eq!(open.apply(&action, &pages, rule), Ok(NavTransition::None));
        assert_eq!(open, before);
    }

    #[test]
    fn quit_is_a_reserved_app_action() {
        assert_eq!(
            catalog().resolve("app.quit").unwrap(),
            Action::App(AppAction::Quit)
        );
    }

    #[test]
    fn resolve_unknown_action_dies() {
        let err = catalog().resolve("rm -rf /").unwrap_err();
        assert!(matches!(err.code, InvalidCode::UnknownAction(_)));
    }

    #[test]
    fn an_empty_binding_is_unconstructable() {
        assert_eq!(
            KeyBinding::new(vec![]).unwrap_err(),
            InvalidCode::EmptyKeySequence.into()
        );
    }

    #[test]
    fn a_binding_carries_its_strokes() {
        let strokes = vec![
            Stroke::tap(KeyChord::single(ScanCode::new(30))),
            Stroke::held(
                KeyChord::single(ScanCode::new(42)),
                Duration::from_millis(50),
            ),
        ];
        let binding = KeyBinding::new(strokes.clone()).unwrap();
        assert_eq!(binding.strokes(), strokes.as_slice());
        assert_eq!(binding.gap(), Duration::ZERO);
    }

    fn ctrl_1() -> KeyChord {
        KeyChord::new(vec![ScanCode::new(29)], ScanCode::new(2)).unwrap()
    }

    fn taps(n: usize) -> Vec<Stroke> {
        (0..n)
            .map(|_| Stroke::tap(KeyChord::single(ScanCode::new(30))))
            .collect()
    }

    #[test]
    fn a_tap_and_a_hold_are_strokes() {
        let tap = Stroke::tap(ctrl_1());
        assert_eq!(tap.chord(), &ctrl_1());
        assert_eq!(tap.hold(), Duration::ZERO);

        let held = Stroke::held(ctrl_1(), Duration::from_millis(50));
        assert_eq!(held.chord(), &ctrl_1());
        assert_eq!(held.hold(), Duration::from_millis(50));
    }

    #[test]
    fn a_binding_takes_one_to_sixteen_strokes() {
        assert_eq!(
            KeyBinding::new(taps(0)).unwrap_err(),
            InvalidCode::EmptyKeySequence.into()
        );
        assert_eq!(KeyBinding::new(taps(1)).unwrap().strokes().len(), 1);
        assert_eq!(KeyBinding::new(taps(16)).unwrap().strokes().len(), 16);
        assert_eq!(
            KeyBinding::new(taps(17)).unwrap_err(),
            InvalidCode::MacroTooLong { len: 17, max: 16 }.into()
        );
    }

    #[test]
    fn a_macro_becomes_a_binding_with_30_ms_gaps() {
        let one = KeyChord::single(ScanCode::new(2));
        let keys = KeyMacro::new(vec![one.clone(), ctrl_1()]).unwrap();
        let binding = KeyBinding::from_macro(&keys);
        assert_eq!(
            binding.strokes(),
            &[Stroke::tap(one), Stroke::tap(ctrl_1())]
        );
        assert_eq!(binding.gap(), Duration::from_millis(30));

        let press = KeyBinding::single_press(ScanCode::new(50));
        assert_eq!(
            press.strokes(),
            &[Stroke::tap(KeyChord::single(ScanCode::new(50)))]
        );
        assert_eq!(press.gap(), Duration::ZERO);
    }

    #[test]
    fn the_limits_hold_the_1_0_values() {
        assert_eq!(limits::MAX_STROKES, 16);
        assert_eq!(limits::MACRO_STROKE_GAP, Duration::from_millis(30));
        assert_eq!(KeyMacro::MAX_STEPS, limits::MAX_STROKES);
    }

    #[test]
    fn the_modifier_settle_is_40_ms() {
        assert_eq!(limits::MODIFIER_SETTLE, Duration::from_millis(40));
    }

    fn chords(n: usize) -> Vec<KeyChord> {
        (0..n)
            .map(|_| KeyChord::single(ScanCode::new(30)))
            .collect()
    }

    #[test]
    fn key_macro_rejects_empty() {
        assert_eq!(
            KeyMacro::new(vec![]).unwrap_err(),
            InvalidCode::EmptyKeySequence.into()
        );
    }

    #[test]
    fn key_macro_rejects_seventeen_steps() {
        assert_eq!(
            KeyMacro::new(chords(17)).unwrap_err(),
            InvalidCode::MacroTooLong { len: 17, max: 16 }.into()
        );
    }

    #[test]
    fn key_macro_accepts_sixteen_steps() {
        let keys = KeyMacro::new(chords(16)).unwrap();
        assert_eq!(keys.steps().len(), KeyMacro::MAX_STEPS);
    }

    #[test]
    fn chord_rejects_repeated_modifier() {
        let shift = ScanCode::new(42);
        assert_eq!(
            KeyChord::new(vec![shift, shift], ScanCode::new(2)).unwrap_err(),
            InvalidCode::InvalidChord { code: 42 }.into()
        );
    }

    #[test]
    fn chord_rejects_key_equal_to_modifier() {
        let shift = ScanCode::new(42);
        assert_eq!(
            KeyChord::new(vec![shift], shift).unwrap_err(),
            InvalidCode::InvalidChord { code: 42 }.into()
        );
    }

    #[test]
    fn chord_keeps_modifiers_in_order() {
        let chord =
            KeyChord::new(vec![ScanCode::new(29), ScanCode::new(42)], ScanCode::new(2)).unwrap();
        assert_eq!(chord.modifiers(), &[ScanCode::new(29), ScanCode::new(42)]);
        assert_eq!(chord.key(), ScanCode::new(2));
    }

    /// Three pages, as the decks a runtime moves through.
    fn three_pages() -> Template {
        TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").build()])
            .page(vec![ComponentBuilder::button("b").build()])
            .page(vec![ComponentBuilder::button("c").build()])
            .build()
    }

    fn go(intent: NavIntent) -> AppAction {
        AppAction::Navigate(intent)
    }

    fn root(n: usize) -> ViewKey {
        ViewKey::root(page_id(n))
    }

    /// `action` applied with the rule a button that does not say would have.
    fn apply_default(
        state: &mut RuntimeState,
        action: &AppAction,
        decks: &impl DeckIndex,
    ) -> Result<NavTransition, Refusal> {
        state.apply(action, decks, LockRule::default_for_app(action))
    }

    #[test]
    fn lock_blocks_navigation() {
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.toggle_lock();
        assert!(state.is_locked());
        assert_eq!(
            apply_default(&mut state, &go(NavIntent::NextPage), &three_pages()).unwrap_err(),
            Refusal::LockEngaged
        );
    }

    #[test]
    fn navigation_respects_bounds() {
        let pages = three_pages();
        let mut state = RuntimeState::new(SidebarSide::Left, page_id(0));
        apply_default(&mut state, &go(NavIntent::GoToPage(page_id(2))), &pages).unwrap();
        assert_eq!(state.nav().current(), root(2));
        assert_eq!(
            apply_default(&mut state, &go(NavIntent::GoToPage(page_id(3))), &pages),
            Err(Refusal::NotAvailable)
        );
    }

    #[test]
    fn prev_on_the_first_page_is_an_edge() {
        let mut state = RuntimeState::new(SidebarSide::Left, page_id(0));
        assert_eq!(
            apply_default(&mut state, &go(NavIntent::PrevPage), &three_pages()),
            Err(Refusal::Edge)
        );
        assert_eq!(state.nav().current(), root(0));
    }

    #[test]
    fn next_on_the_last_page_is_an_edge() {
        let pages = three_pages();
        let mut state = RuntimeState::new(SidebarSide::Left, page_id(0));
        apply_default(&mut state, &go(NavIntent::GoToPage(page_id(2))), &pages).unwrap();
        assert_eq!(
            apply_default(&mut state, &go(NavIntent::NextPage), &pages),
            Err(Refusal::Edge)
        );
        assert_eq!(state.nav().current(), root(2));
    }

    #[test]
    fn the_lock_is_checked_before_the_range() {
        let pages = three_pages();
        let mut state = RuntimeState::new(SidebarSide::Left, page_id(0));
        state.toggle_lock();
        assert_eq!(
            apply_default(&mut state, &go(NavIntent::GoToPage(page_id(5))), &pages),
            Err(Refusal::LockEngaged)
        );
        assert_eq!(
            apply_default(&mut state, &go(NavIntent::PrevPage), &pages),
            Err(Refusal::LockEngaged)
        );
    }

    #[test]
    fn the_lock_permits_only_the_lock_and_the_side() {
        let actions = [
            go(NavIntent::NextPage),
            go(NavIntent::PrevPage),
            go(NavIntent::GoToPage(page_id(0))),
            go(NavIntent::OpenFolder(FolderId::new("a").unwrap())),
            go(NavIntent::Back),
            go(NavIntent::Home),
            AppAction::ToggleLock,
            AppAction::SwitchSidebarSide,
            AppAction::ToggleMouseGuard,
            AppAction::Quit,
            launch("notes"),
        ];
        let open = RuntimeState::new(SidebarSide::Right, page_id(0));
        let mut locked = open.clone();
        locked.toggle_lock();

        for action in &actions {
            // A new AppAction does not compile here until it says what the lock does.
            let expected = match action {
                AppAction::Navigate(_) | AppAction::Quit | AppAction::Launch(_) => {
                    Err(Refusal::LockEngaged)
                }
                AppAction::ToggleLock
                | AppAction::SwitchSidebarSide
                | AppAction::ToggleMouseGuard => Ok(()),
            };
            let rule = LockRule::default_for(&Action::App(action.clone()));
            assert_eq!(locked.permits(action, rule), expected, "{action:?} locked");
            assert_eq!(open.permits(action, rule), Ok(()), "{action:?} unlocked");
        }
    }

    #[test]
    fn the_default_lock_rule_is_today_s_lock() {
        let app = |action: AppAction| Action::App(action);
        let blocked = [
            go(NavIntent::NextPage),
            go(NavIntent::PrevPage),
            go(NavIntent::GoToPage(page_id(0))),
            go(NavIntent::OpenFolder(FolderId::new("a").unwrap())),
            go(NavIntent::Back),
            go(NavIntent::Home),
            AppAction::Quit,
        ];
        for action in blocked {
            assert_eq!(
                LockRule::default_for_app(&action),
                LockRule::Blocks,
                "{action:?}"
            );
            assert_eq!(
                LockRule::default_for(&app(action.clone())),
                LockRule::Blocks,
                "{action:?}"
            );
        }
        for action in [
            AppAction::ToggleLock,
            AppAction::SwitchSidebarSide,
            AppAction::ToggleMouseGuard,
        ] {
            assert_eq!(
                LockRule::default_for_app(&action),
                LockRule::Allows,
                "{action:?}"
            );
            assert_eq!(
                LockRule::default_for(&app(action.clone())),
                LockRule::Allows,
                "{action:?}"
            );
        }
        let key = Action::Keys(KeyMacro::new(vec![KeyChord::single(ScanCode(50))]).unwrap());
        let game = Action::Game(GameAction(ActionId::new("v_eject")));
        for action in [key, game] {
            assert_eq!(
                LockRule::default_for(&action),
                LockRule::Allows,
                "{action:?}"
            );
        }
    }

    #[test]
    fn the_lock_follows_the_rule() {
        let pages = three_pages();
        let mut locked = RuntimeState::new(SidebarSide::Left, page_id(0));
        locked.toggle_lock();

        let mut state = locked.clone();
        assert_eq!(
            state.apply(&go(NavIntent::NextPage), &pages, LockRule::Allows),
            Ok(NavTransition::Next)
        );
        assert_eq!(state.nav().current(), root(1));
        assert!(state.is_locked());

        let mut state = locked.clone();
        assert_eq!(
            state.apply(&go(NavIntent::NextPage), &pages, LockRule::Blocks),
            Err(Refusal::LockEngaged)
        );
        assert_eq!(state, locked);

        // The lock always lets itself be released, whatever its rule.
        let mut state = locked.clone();
        assert_eq!(
            state.apply(&AppAction::ToggleLock, &pages, LockRule::Blocks),
            Ok(NavTransition::None)
        );
        assert!(!state.is_locked());

        // Unlocked, the rule changes nothing.
        let mut open = RuntimeState::new(SidebarSide::Left, page_id(0));
        assert_eq!(
            open.apply(&go(NavIntent::NextPage), &pages, LockRule::Blocks),
            Ok(NavTransition::Next)
        );
    }

    #[test]
    fn the_mouse_guard_leaves_the_state_as_it_was() {
        let pages = three_pages();
        let open = RuntimeState::new(SidebarSide::Left, page_id(0));
        let mut locked = open.clone();
        locked.toggle_lock();
        for before in [open, locked.clone()] {
            let mut state = before.clone();
            assert_eq!(
                state.apply(&AppAction::ToggleMouseGuard, &pages, LockRule::Allows),
                Ok(NavTransition::None)
            );
            assert_eq!(state, before);
        }
        // `disabled_when_locked: true` blocks it.
        let mut state = locked.clone();
        assert_eq!(
            state.apply(&AppAction::ToggleMouseGuard, &pages, LockRule::Blocks),
            Err(Refusal::LockEngaged)
        );
        assert_eq!(state, locked);
    }

    #[test]
    fn switch_sidebar_flips_side() {
        let mut state = RuntimeState::new(SidebarSide::Left, page_id(0));
        state.switch_sidebar();
        assert_eq!(state.sidebar_side(), SidebarSide::Right);
    }

    fn component(id: &str, action: Action) -> Component {
        ComponentBuilder::button(id).tap(action).build()
    }

    #[test]
    fn template_rejects_empty() {
        assert_eq!(
            TemplateFixture::new().try_build().unwrap_err(),
            InvalidCode::EmptyTemplate.into()
        );
    }

    #[test]
    fn template_rejects_duplicate_ids() {
        assert!(matches!(
            TemplateFixture::new()
                .page(vec![
                    component("dup", Action::App(AppAction::ToggleLock)),
                    component("dup", Action::App(AppAction::Navigate(NavIntent::NextPage))),
                ])
                .try_build()
                .unwrap_err()
                .code,
            InvalidCode::DuplicateComponentId(_)
        ));
    }

    #[test]
    fn containers_are_the_root_then_each_folder_then_the_sidebar() {
        let template = TemplateFixture::new()
            .page(vec![
                at("a", 0, 0),
                at("b", 0, 1),
                open_folder("open_raid", "raid", 0, 2),
            ])
            .page(vec![at("c", 0, 0)])
            .folder("raid", AfterPress::Close, vec![vec![back("raid_back")]])
            .sidebar(vec![at("lock", 0, 0)])
            .build();

        let kinds: Vec<Option<ViewKey>> = template
            .containers()
            .map(|container| match container {
                Container::Page { key, .. } => Some(key),
                Container::Sidebar(_) => None,
            })
            .collect();
        assert_eq!(
            kinds,
            vec![
                Some(root(0)),
                Some(root(1)),
                Some(in_folder("raid", 0)),
                None
            ]
        );
        let ids: Vec<&str> = template.components().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b", "open_raid", "c", "raid_back", "lock"]);
    }

    /// The view of page `p<n>` of the folder `folder`.
    fn in_folder(folder: &str, n: usize) -> ViewKey {
        ViewKey::new(DeckId::Folder(FolderId::new(folder).unwrap()), page_id(n))
    }

    /// A button at `row`, `col` that opens the folder `folder`.
    fn open_folder(id: &str, folder: &str, row: u16, col: u16) -> Component {
        ComponentBuilder::button(id)
            .at(row, col)
            .tap(Action::App(AppAction::Navigate(NavIntent::OpenFolder(
                FolderId::new(folder).unwrap(),
            ))))
            .build()
    }

    /// A button at (0, 0) that goes back: a folder page's way out.
    fn back(id: &str) -> Component {
        component(id, Action::App(AppAction::Navigate(NavIntent::Back)))
    }

    #[test]
    fn duplicate_ids_across_containers_are_rejected() {
        let across_pages = TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .page(vec![at("twin", 0, 0)])
            .page(vec![at("twin", 0, 0)])
            .try_build();
        assert_eq!(
            across_pages.err(),
            Some(InvalidCode::DuplicateComponentId("twin".into()).into())
        );

        let page_and_sidebar = TemplateFixture::new()
            .page(vec![at("a", 0, 0), at("lock", 0, 1)])
            .sidebar(vec![at("lock", 0, 0)])
            .try_build();
        assert_eq!(
            page_and_sidebar.err(),
            Some(InvalidCode::DuplicateComponentId("lock".into()).into())
        );
    }

    #[test]
    fn an_image_on_a_later_page_must_exist() {
        let template = TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .page(vec![ComponentBuilder::button("b")
                .image(ImageRef(0))
                .build()])
            .try_build();
        assert_eq!(template.err(), Some(InvalidCode::UnknownImage(0).into()));
    }

    #[test]
    fn template_rejects_out_of_range_goto() {
        assert!(matches!(
            TemplateFixture::new()
                .page(vec![component("jump", Action::App(AppAction::Navigate(NavIntent::GoToPage(page_id(5)))))])
                .try_build()
                .unwrap_err()
                .code,
            InvalidCode::InvalidPageReference(ref page) if *page == page_id(5)
        ));
    }

    #[test]
    fn a_folder_reference_needs_its_folder() {
        let raid = FolderId::new("raid").unwrap();
        let opening = || TemplateFixture::new().page(vec![open_folder("open", "raid", 0, 0)]);

        assert_eq!(
            opening().try_build().err(),
            Some(TemplateInvalid {
                at: Location::Template,
                code: InvalidCode::InvalidFolderReference(raid),
            })
        );
        let with_it = opening()
            .folder("raid", AfterPress::Close, vec![vec![back("raid_back")]])
            .try_build();
        assert!(with_it.is_ok(), "{:?}", with_it.err());
    }

    /// A root page that opens `raid`, and `raid` with one page of `inside`
    /// and a way back in the sidebar.
    fn a_folder_of(inside: Vec<Component>) -> TemplateFixture {
        TemplateFixture::new()
            .page(vec![open_folder("open", "raid", 0, 0)])
            .folder("raid", AfterPress::Close, vec![inside])
            .sidebar(vec![component(
                "home",
                Action::App(AppAction::Navigate(NavIntent::Home)),
            )])
    }

    #[test]
    fn a_component_id_is_unique_across_folders() {
        assert_eq!(
            a_folder_of(vec![at("open", 0, 0)]).try_build().err(),
            Some(InvalidCode::DuplicateComponentId("open".into()).into())
        );
        assert!(a_folder_of(vec![at("inside", 0, 0)]).try_build().is_ok());
    }

    #[test]
    fn cells_overlap_inside_a_folder() {
        let err = a_folder_of(vec![at("a", 0, 0), at("b", 0, 0)])
            .try_build()
            .unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::View(in_folder("raid", 0)),
                code: InvalidCode::CellsOverlap {
                    a: "a".into(),
                    b: "b".into(),
                },
            }
        );
        assert_eq!(
            err.to_string(),
            "components `a` and `b` share a cell on page p0 of folder raid"
        );
    }

    #[test]
    fn a_folder_button_is_checked_for_looks() {
        let lock = ComponentBuilder::button("lock")
            .tap(Action::App(AppAction::ToggleLock))
            .disabled_when_locked(true)
            .build();
        assert_eq!(
            a_folder_of(vec![lock]).try_build(),
            Err(TemplateInvalid {
                at: Location::Component(ComponentId::new("lock")),
                code: InvalidCode::LockCannotBeDisabled,
            })
        );
    }

    #[test]
    fn a_folder_page_background_must_be_an_image() {
        let page = Page::new(page_id(0), vec![at("inside", 0, 0)])
            .unwrap()
            .with_background(Some(ImageRef(1)));
        let raid = Folder::new(
            FolderId::new("raid").unwrap(),
            AfterPress::Close,
            vec![page],
        )
        .unwrap();
        let built = |images: Vec<ImageAsset>| {
            a_folder_of(vec![at("unused", 0, 0)])
                .builder()
                .folders(vec![raid.clone()])
                .images(images)
                .build()
        };

        assert_eq!(
            built(vec![image("a.png")]).err(),
            Some(InvalidCode::UnknownImage(1).into())
        );
        assert!(built(vec![image("a.png"), image("b.png")]).is_ok());
    }

    #[test]
    fn a_reference_from_the_sidebar_is_checked() {
        let with_jump_to = |page: PageId| {
            TemplateFixture::new()
                .page(vec![at("a", 0, 0)])
                .sidebar(vec![ComponentBuilder::button("jump")
                    .at(0, 0)
                    .tap(Action::App(AppAction::Navigate(NavIntent::GoToPage(page))))
                    .build()])
                .try_build()
        };
        assert_eq!(
            with_jump_to(page_id(1)).err(),
            Some(InvalidCode::InvalidPageReference(page_id(1)).into())
        );
        assert!(with_jump_to(page_id(0)).is_ok());
    }

    #[test]
    fn a_dangling_page_reference_names_the_page() {
        let jump_to = |page: PageId| {
            TemplateFixture::new()
                .page(vec![component(
                    "jump",
                    Action::App(AppAction::Navigate(NavIntent::GoToPage(page))),
                )])
                .page(vec![at("b", 0, 0)])
                .try_build()
        };

        let err = jump_to(page_id(2)).unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::Template,
                code: InvalidCode::InvalidPageReference(page_id(2)),
            }
        );
        assert_eq!(err.to_string(), "invalid page reference: p2");
        assert!(jump_to(page_id(1)).is_ok());
    }

    #[test]
    fn template_finds_components() {
        let template = TemplateFixture::new()
            .page(vec![component(
                "btn",
                Action::Game(GameAction(ActionId::new("v_eject"))),
            )])
            .sidebar(vec![component("lock", Action::App(AppAction::ToggleLock))])
            .build();
        assert!(template.find_component(&ComponentId::new("btn")).is_some());
        assert!(template.find_component(&ComponentId::new("lock")).is_some());
        assert!(template.find_component(&ComponentId::new("nope")).is_none());
    }

    fn image(path: &str) -> ImageAsset {
        ImageAsset {
            origin: crate::ImageOrigin::File(ImagePath::parse(path).unwrap()),
            kind: ImageKind::Png,
            width: 1,
            height: 1,
            animated: false,
            bytes: vec![1u8, 2, 3].into(),
        }
    }

    #[test]
    fn the_panel_background_counts_as_an_image_of_the_template() {
        let template = TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .builder()
            .panel_background(Some(ImageRef(1)));

        assert_eq!(
            template.clone().images(vec![image("a.png")]).build().err(),
            Some(InvalidCode::UnknownImage(1).into())
        );
        let with = template
            .images(vec![image("a.png"), image("b.png")])
            .build()
            .unwrap();
        assert_eq!(with.panel_background(), Some(ImageRef(1)));
    }

    #[test]
    fn build_rejects_a_reference_to_no_image() {
        let button = ComponentBuilder::button("btn").image(ImageRef(1)).build();
        let template = TemplateFixture::new().page(vec![button]).builder();

        assert_eq!(
            template.clone().images(vec![image("a.png")]).build(),
            Err(InvalidCode::UnknownImage(1).into())
        );
        let with = template
            .images(vec![image("a.png"), image("b.png")])
            .build()
            .unwrap();
        let paths: Vec<String> = with.images().iter().map(|i| i.origin.to_string()).collect();
        assert_eq!(paths, vec!["a.png", "b.png"]);
    }

    fn one_page_template() -> Template {
        TemplateFixture::new()
            .page(vec![component(
                "btn",
                Action::App(AppAction::Navigate(NavIntent::NextPage)),
            )])
            .build()
    }

    #[test]
    fn a_template_built_without_a_theme_has_an_empty_one() {
        assert_eq!(one_page_template().theme().iter().count(), 0);
    }

    #[test]
    fn build_carries_the_theme() {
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
        let theme = catalog.defaults();
        let template = TemplateFixture::new()
            .page(vec![component(
                "btn",
                Action::App(AppAction::Navigate(NavIntent::NextPage)),
            )])
            .builder()
            .theme(theme.clone())
            .build()
            .unwrap();
        assert_eq!(template.theme(), &theme);
        assert_eq!(template.theme().iter().count(), 1);
    }

    // --- Fitting the panel and one cell per button ---

    const PANEL: PanelSize = PanelSize {
        width: 900,
        height: 300,
    };

    fn at(id: &str, row: u16, col: u16) -> Component {
        spanning(id, row, col, 1, 1)
    }

    /// A button from `row`, `col` over `row_span` rows and `col_span` columns.
    fn spanning(id: &str, row: u16, col: u16, row_span: u16, col_span: u16) -> Component {
        ComponentBuilder::button(id)
            .at(row, col)
            .span(row_span, col_span)
            .build()
    }

    /// The layout tokens with the defaults of `design/tokens.json`.
    fn layout_catalog_without(missing: &str) -> ThemeCatalog {
        let defaults = [
            ("size.touch-target.min", 44),
            ("size.button.min", 64),
            ("size.sidebar.width", 128),
            ("size.page.gap", 8),
            ("size.page.padding", 8),
            ("size.sidebar.gap", 8),
            ("size.sidebar.padding", 8),
            ("size.sidebar-indicator.height", 24),
        ];
        ThemeCatalog::new(
            defaults
                .into_iter()
                .filter(|(path, _)| *path != missing)
                .map(|(path, px)| TokenSpec {
                    path: TokenPath::new(path).unwrap(),
                    default: TokenValue::Px(px),
                    themeable: true,
                    fixed: false,
                    rule: TokenRule::Any,
                    alias: None,
                })
                .collect(),
        )
        .unwrap()
    }

    /// The default layout tokens with `overrides`.
    fn layout_theme(overrides: &[(&str, u16)]) -> Theme {
        layout_catalog_without("")
            .resolve(
                overrides
                    .iter()
                    .map(|(path, px)| (path.to_string(), TokenValue::Px(*px)))
                    .collect(),
            )
            .unwrap()
    }

    /// A one-page template with the default layout tokens and `overrides`.
    fn laid_out(
        page: Vec<Component>,
        sidebar: Vec<Component>,
        overrides: &[(&str, u16)],
    ) -> Template {
        TemplateFixture::new()
            .page(page)
            .sidebar(sidebar)
            .builder()
            .theme(layout_theme(overrides))
            .build()
            .unwrap()
    }

    /// A two-page template with the default layout tokens and `overrides`.
    fn two_pages_laid_out(
        first: Vec<Component>,
        second: Vec<Component>,
        sidebar: Vec<Component>,
        overrides: &[(&str, u16)],
    ) -> Template {
        TemplateFixture::new()
            .page(first)
            .page(second)
            .sidebar(sidebar)
            .builder()
            .theme(layout_theme(overrides))
            .build()
            .unwrap()
    }

    fn column(rows: u16) -> Vec<Component> {
        (0..rows).map(|r| at(&format!("r{r}"), r, 0)).collect()
    }

    fn row_of(cols: u16) -> Vec<Component> {
        (0..cols).map(|c| at(&format!("c{c}"), 0, c)).collect()
    }

    fn sidebar_of(n: usize) -> Vec<Component> {
        (0..n).map(|i| at(&format!("s{i}"), 0, 0)).collect()
    }

    #[test]
    fn grid_size_is_max_plus_one() {
        let page = Page::new(
            page_id(0),
            vec![at("a", 0, 0), at("b", 2, 1), at("c", 1, 4)],
        )
        .unwrap();
        assert_eq!(page.grid_size(), GridSize { rows: 3, cols: 5 });
        let single = Page::new(page_id(0), vec![at("a", 0, 0)]).unwrap();
        assert_eq!(single.grid_size(), GridSize { rows: 1, cols: 1 });
    }

    #[test]
    fn fits_at_the_exact_height() {
        let tight = [
            ("size.button.min", 64),
            ("size.page.gap", 12),
            ("size.page.padding", 4),
        ];
        // 4·64 + 3·12 + 2·4 = 300.
        assert_eq!(laid_out(column(4), vec![], &tight).check_fit(PANEL), Ok(()));
        let over = [
            ("size.button.min", 64),
            ("size.page.gap", 12),
            ("size.page.padding", 5),
        ];
        assert_eq!(
            laid_out(column(4), vec![], &over).check_fit(PANEL),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageHeight,
                needed: 302,
                available: 300,
            }
            .into())
        );
    }

    #[test]
    fn rejects_a_grid_too_wide() {
        // 11·64 + 10·8 + 2·8 = 800, and 900 − 128 = 772.
        let err = laid_out(row_of(11), vec![], &[])
            .check_fit(PANEL)
            .unwrap_err();
        assert_eq!(
            err,
            InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageWidth,
                needed: 800,
                available: 772,
            }
            .into()
        );
        assert_eq!(
            err.to_string(),
            "the theme does not fit the panel: page grid width needs 800px but only 772px are available"
        );
        assert_eq!(laid_out(row_of(10), vec![], &[]).check_fit(PANEL), Ok(()));
    }

    #[test]
    fn a_huge_row_is_rejected() {
        // 60001·64 + 60000·8 + 2·8, in u32 and without a panic.
        let err = laid_out(vec![at("far", 60000, 0)], vec![], &[])
            .check_fit(PANEL)
            .unwrap_err();
        assert_eq!(
            err,
            InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageHeight,
                needed: 4_320_080,
                available: 300,
            }
            .into()
        );
    }

    #[test]
    fn rejects_a_sidebar_too_tall() {
        // One page and no folder, so no indicator strip: 2·8 + 6·44 + 5·8 = 320.
        assert_eq!(
            laid_out(row_of(1), sidebar_of(6), &[]).check_fit(PANEL),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::SidebarHeight,
                needed: 320,
                available: 300,
            }
            .into())
        );
    }

    #[test]
    fn the_fit_check_covers_every_view() {
        // Only the second page is too wide: 11·64 + 10·8 + 2·8 = 800 > 772.
        assert_eq!(
            two_pages_laid_out(vec![at("a", 0, 0)], row_of(11), vec![], &[]).check_fit(PANEL),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageWidth,
                needed: 800,
                available: 772,
            }
            .into())
        );
    }

    #[test]
    fn the_fit_check_reports_every_page_before_the_sidebar() {
        // The second page (5·64 + 4·8 + 2·8 = 368) and the sidebar
        // (2·8 + 24 + 6·(44 + 8) = 352) are both too tall: the page is reported.
        let page_too_tall = Err(InvalidCode::ThemeDoesNotFit {
            area: FitArea::PageHeight,
            needed: 368,
            available: 300,
        }
        .into());
        assert_eq!(
            two_pages_laid_out(row_of(1), column(5), sidebar_of(6), &[]).check_fit(PANEL),
            page_too_tall
        );
        // The same page and a sidebar 43px wide for a 44px finger.
        let narrow = [("size.sidebar.width", 59)];
        assert_eq!(
            two_pages_laid_out(row_of(1), column(5), vec![], &narrow).check_fit(PANEL),
            page_too_tall
        );
    }

    #[test]
    fn fits_five_sidebar_buttons() {
        // Two pages, so the indicator strip: 2·8 + 24 + 5·(44 + 8) = 300, the
        // strip, then a gap and a button for each of the five.
        let five = || two_pages_laid_out(row_of(1), vec![at("b", 0, 0)], sidebar_of(5), &[]);
        assert_eq!(five().check_fit(PANEL), Ok(()));
        // The same 300px do not fit a panel one pixel shorter.
        let short = PanelSize {
            width: 900,
            height: 299,
        };
        assert_eq!(
            five().check_fit(short),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::SidebarHeight,
                needed: 300,
                available: 299,
            }
            .into())
        );
    }

    #[test]
    fn the_sidebar_fit_reserves_the_indicator() {
        // Two pages, so the strip is there. On a panel too short for any of
        // them, the error says what the sidebar needs: 2·8 + 5·(44 + 8) = 276
        // with a strip of 0px, and 24px more with the default one.
        let short = PanelSize {
            width: 900,
            height: 100,
        };
        let needed = |indicator: u16, needed: u32| {
            assert_eq!(
                two_pages_laid_out(
                    row_of(1),
                    vec![at("b", 0, 0)],
                    sidebar_of(5),
                    &[("size.sidebar-indicator.height", indicator)]
                )
                .check_fit(short),
                Err(InvalidCode::ThemeDoesNotFit {
                    area: FitArea::SidebarHeight,
                    needed,
                    available: 100,
                }
                .into()),
                "a {indicator}px strip"
            );
        };
        needed(0, 276);
        needed(24, 300);
    }

    #[test]
    fn an_empty_sidebar_fits() {
        // As in `one-button.yaml`: no sidebar buttons and one page, so no
        // strip either, only the padding, 2·8 = 16px.
        assert_eq!(laid_out(row_of(1), vec![], &[]).check_fit(PANEL), Ok(()));
    }

    #[test]
    fn the_indicator_shows_with_more_than_one_page_or_a_folder() {
        let one_page = TemplateFixture::new().page(vec![at("a", 0, 0)]);
        assert!(!one_page.try_build().unwrap().has_indicator());
        let two_pages = TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .page(vec![at("b", 0, 0)]);
        assert!(two_pages.try_build().unwrap().has_indicator());
        let a_folder = a_folder_of(vec![at("inside", 0, 0)]);
        assert!(a_folder.try_build().unwrap().has_indicator());
    }

    #[test]
    fn a_single_page_sidebar_needs_no_strip() {
        let short = PanelSize {
            width: 900,
            height: 100,
        };
        let too_tall = |needed: u32| {
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::SidebarHeight,
                needed,
                available: 100,
            }
            .into())
        };
        // One page and no folder: the five buttons and the four gaps between
        // them, 2·8 + 5·44 + 4·8 = 268.
        assert_eq!(
            laid_out(row_of(1), sidebar_of(5), &[]).check_fit(short),
            too_tall(268)
        );
        // The same with a folder has the strip: 2·8 + 24 + 5·(44 + 8) = 300.
        let with_a_folder = a_folder_of(vec![back("inside")])
            .sidebar(sidebar_of(5))
            .builder()
            .theme(layout_theme(&[]))
            .build()
            .unwrap();
        assert_eq!(with_a_folder.check_fit(short), too_tall(300));
    }

    #[test]
    fn rejects_a_sidebar_too_narrow() {
        // Out of reach of the real catalog (96 − 2·16 ≥ 44), but the rule holds:
        // the column minus its padding must still take a finger.
        let narrow = [("size.sidebar.width", 59)];
        assert_eq!(
            laid_out(row_of(1), vec![], &narrow).check_fit(PANEL),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::SidebarWidth,
                needed: 44,
                available: 43,
            }
            .into())
        );
        let enough = [("size.sidebar.width", 60)];
        assert_eq!(
            laid_out(row_of(1), vec![], &enough).check_fit(PANEL),
            Ok(())
        );
    }

    #[test]
    fn sidebar_capacity_is_what_fits() {
        let one = |buttons| laid_out(row_of(1), sidebar_of(buttons), &[]);
        let two =
            |buttons| two_pages_laid_out(row_of(1), vec![at("b", 0, 0)], sidebar_of(buttons), &[]);
        for height in [100, 300, 480] {
            let panel = PanelSize { width: 900, height };
            // With an indicator strip and without it.
            for template in [&one as &dyn Fn(usize) -> Template, &two] {
                let most = template(1).sidebar_capacity(panel);
                let fits = |buttons: u32| {
                    let error = template(buttons as usize).check_fit(panel).err();
                    !matches!(
                        error.map(|error| error.code),
                        Some(InvalidCode::ThemeDoesNotFit {
                            area: FitArea::SidebarHeight,
                            ..
                        })
                    )
                };
                assert!(fits(most), "{most} in {height}");
                assert!(!fits(most + 1), "{} in {height}", most + 1);
            }
        }
        assert_eq!(two(1).sidebar_capacity(PANEL), 5);
    }

    #[test]
    fn key_capacity_fills_the_page_area() {
        // (900 − 128 − 16 + 8) / (key + 8) columns and (300 − 16 + 8) / (key + 8) rows.
        let template = laid_out(row_of(1), vec![], &[]);
        assert_eq!(
            template.key_capacity(PANEL, 64),
            GridSize { rows: 4, cols: 10 }
        );
        assert_eq!(
            template.key_capacity(PANEL, 80),
            GridSize { rows: 3, cols: 8 }
        );
        assert_eq!(
            template.key_capacity(PANEL, 96),
            GridSize { rows: 2, cols: 7 }
        );
        // At the exact width: 8·80 + 7·8 + 2·8 = 712 = 840 − 128.
        let exact = |width| PanelSize { width, height: 300 };
        assert_eq!(template.key_capacity(exact(840), 80).cols, 8);
        assert_eq!(template.key_capacity(exact(839), 80).cols, 7);
        // What fits is what `check_fit_keys` accepts.
        assert_eq!(
            laid_out(row_of(8), vec![], &[]).check_fit_keys(exact(840), 80),
            Ok(())
        );
        assert!(laid_out(row_of(8), vec![], &[])
            .check_fit_keys(exact(839), 80)
            .is_err());
        // A touch screen of 1920×480: (1920 − 128 − 16 + 8) / (key + 8)
        // columns and (480 − 16 + 8) / (key + 8) rows.
        let wide = PanelSize {
            width: 1920,
            height: 480,
        };
        let theme = layout_theme(&[]);
        for (panel, key, rows, cols) in [
            (PANEL, 64, 4, 10),
            (PANEL, 80, 3, 8),
            (PANEL, 96, 2, 7),
            (wide, 64, 6, 24),
            (wide, 80, 5, 20),
            (wide, 96, 4, 17),
        ] {
            let at = format!("{}×{} with keys of {key}", panel.width, panel.height);
            assert_eq!(
                key_capacity_with(&theme, panel, key),
                GridSize { rows, cols },
                "{at}"
            );
            assert_eq!(
                template.key_capacity(panel, key),
                GridSize { rows, cols },
                "{at}"
            );
            // That grid fits, and one more row or one more column does not.
            let page = |rows: u32, cols: u32| {
                let span = |n: u32| u16::try_from(n).unwrap();
                laid_out(
                    vec![spanning("all", 0, 0, span(rows), span(cols))],
                    vec![],
                    &[],
                )
            };
            assert_eq!(page(rows, cols).check_fit_keys(panel, key), Ok(()), "{at}");
            assert!(
                page(rows + 1, cols).check_fit_keys(panel, key).is_err(),
                "{at}: one more row"
            );
            assert!(
                page(rows, cols + 1).check_fit_keys(panel, key).is_err(),
                "{at}: one more column"
            );
        }
    }

    #[test]
    fn key_capacity_with_the_default_theme_is_the_template_s() {
        let defaults = layout_catalog_without("").defaults();
        let template = laid_out(row_of(1), vec![], &[]);
        let wide = PanelSize {
            width: 1920,
            height: 480,
        };
        for panel in [PANEL, wide] {
            for key in [0, 64, 80, 96] {
                assert_eq!(
                    key_capacity_with(&defaults, panel, key),
                    template.key_capacity(panel, key),
                    "{}×{} with keys of {key}",
                    panel.width,
                    panel.height
                );
            }
        }
    }

    #[test]
    fn the_key_is_never_below_the_theme_minimum() {
        let big = laid_out(row_of(1), vec![], &[("size.button.min", 96)]);
        assert_eq!(big.key_px(80), 96);
        assert_eq!(big.key_capacity(PANEL, 80), GridSize { rows: 2, cols: 7 });
        // Above the theme's minimum, the key size wins.
        assert_eq!(laid_out(row_of(1), vec![], &[]).key_px(80), 80);
    }

    #[test]
    fn a_folder_page_is_checked_for_fit() {
        // Only the folder's page is too wide: 11·64 + 10·8 + 2·8 = 800 > 772.
        let in_folder = |page: Vec<Component>| {
            a_folder_of(page)
                .builder()
                .theme(layout_theme(&[]))
                .build()
                .unwrap()
        };
        assert_eq!(
            in_folder(row_of(11)).check_fit(PANEL),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageWidth,
                needed: 800,
                available: 772,
            }
            .into())
        );
        assert_eq!(in_folder(row_of(10)).check_fit(PANEL), Ok(()));
    }

    #[test]
    fn check_fit_keys_rejects_a_page_wider_than_the_keys_allow() {
        // 9·64 + 8·8 + 2·8 = 656 and 9·80 + 8·8 + 2·8 = 800, against 900 − 128 = 772.
        let nine = laid_out(row_of(9), vec![], &[]);
        assert_eq!(nine.check_fit_keys(PANEL, 64), Ok(()));
        assert_eq!(
            nine.check_fit_keys(PANEL, 80),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageWidth,
                needed: 800,
                available: 772,
            }
            .into())
        );
    }

    // --- The room of a device ---

    /// A panel of `width` by `height`.
    fn sized(width: u16, height: u16) -> PanelSize {
        PanelSize { width, height }
    }

    /// The same, with the sidebar in a row and its buttons as the theme says.
    fn in_a_row(width: u16, height: u16) -> Room {
        Room {
            panel: sized(width, height),
            bar: BarShape::Row,
            bar_button: 0,
        }
    }

    fn does_not_fit(area: FitArea, needed: u32, available: u32) -> Result<(), TemplateInvalid> {
        Err(InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        }
        .into())
    }

    /// A folder of one page, `inside`, opened from the only page there is, with
    /// the default layout tokens.
    fn folder_laid_out(inside: Vec<Component>) -> Template {
        a_folder_of(inside)
            .builder()
            .theme(layout_theme(&[]))
            .build()
            .unwrap()
    }

    /// What the panel of this computer said of each template before a room had
    /// a shape: the size, the key, and why it does not fit, if it does not.
    #[allow(clippy::type_complexity)]
    fn as_it_was() -> Vec<(
        Template,
        Vec<((u16, u16, u16), Result<(), TemplateInvalid>)>,
    )> {
        use FitArea::{PageHeight, PageWidth, SidebarHeight, SidebarWidth};
        vec![
            (
                laid_out(row_of(10), sidebar_of(5), &[]),
                vec![
                    ((900, 300, 0), Ok(())),
                    ((900, 300, 64), Ok(())),
                    ((900, 300, 80), does_not_fit(PageWidth, 888, 772)),
                    ((856, 300, 64), Ok(())),
                    ((855, 300, 64), does_not_fit(PageWidth, 728, 727)),
                    // Taller than wide: the sidebar is still beside the page.
                    ((480, 1920, 64), does_not_fit(PageWidth, 728, 352)),
                    ((900, 268, 64), Ok(())),
                    ((900, 267, 64), does_not_fit(SidebarHeight, 268, 267)),
                    ((900, 79, 64), does_not_fit(PageHeight, 80, 79)),
                ],
            ),
            (
                two_pages_laid_out(row_of(1), column(5), sidebar_of(5), &[]),
                vec![
                    ((900, 368, 64), Ok(())),
                    ((900, 367, 64), does_not_fit(PageHeight, 368, 367)),
                    ((900, 367, 0), does_not_fit(PageHeight, 368, 367)),
                    ((208, 368, 64), Ok(())),
                    ((207, 368, 64), does_not_fit(PageWidth, 80, 79)),
                ],
            ),
            (
                folder_laid_out(vec![spanning("wide", 0, 2, 2, 5), back("back")]),
                vec![
                    ((640, 300, 64), Ok(())),
                    ((639, 300, 64), does_not_fit(PageWidth, 512, 511)),
                    ((640, 151, 64), does_not_fit(PageHeight, 152, 151)),
                ],
            ),
            (
                laid_out(row_of(1), vec![], &[("size.sidebar.width", 59)]),
                vec![((900, 300, 64), does_not_fit(SidebarWidth, 44, 43))],
            ),
        ]
    }

    #[test]
    fn the_panel_of_this_computer_is_checked_as_it_was() {
        for (template, asked) in as_it_was() {
            for ((width, height, key), said) in asked {
                assert_eq!(
                    template.check_fit_keys(sized(width, height), key),
                    said,
                    "{width}×{height} with keys of {key}"
                );
            }
        }
    }

    #[test]
    fn beside_is_todays_check() {
        assert_eq!(
            Room::beside(PANEL),
            Room {
                panel: PANEL,
                bar: BarShape::Column,
                bar_button: 0,
            }
        );
        assert_eq!(Room::from(PANEL), Room::beside(PANEL));
        for (template, asked) in as_it_was() {
            for ((width, height, key), said) in asked {
                let (panel, at) = (sized(width, height), format!("{width}×{height}, {key}"));
                let room = Room::beside(panel);
                assert_eq!(template.check_fit_in(room, key), said, "{at}");
                assert_eq!(
                    template.key_capacity_in(room, key),
                    template.key_capacity(panel, key),
                    "{at}"
                );
                assert_eq!(
                    template.sidebar_capacity_in(room),
                    template.sidebar_capacity(panel),
                    "{at}"
                );
            }
        }
        // As numbers, and not only as each other.
        let template = laid_out(row_of(1), vec![], &[]);
        let room = Room::beside(PANEL);
        let most = GridSize { rows: 4, cols: 10 };
        assert_eq!(template.key_capacity_in(room, 64), most);
        assert_eq!(template.sidebar_capacity_in(room), 5);
    }

    /// Over no buttons the strip has no gap after it: 2·24 + 24, and not 16 more.
    #[test]
    fn a_strip_over_no_buttons_takes_no_gap_beside_the_page() {
        let tokens = [
            ("size.sidebar.padding", 24),
            ("size.sidebar.gap", 16),
            ("size.page.padding", 0),
        ];
        let one = || vec![at("a", 0, 0)];
        let empty = two_pages_laid_out(one(), vec![at("b", 0, 0)], vec![], &tokens);
        assert_eq!(empty.check_fit_keys(sized(900, 72), 0), Ok(()));
        assert_eq!(
            empty.check_fit_keys(sized(900, 71), 0),
            does_not_fit(FitArea::SidebarHeight, 72, 71)
        );
    }

    #[test]
    fn a_row_takes_height_and_not_width() {
        // 5·64 + 4·8 + 2·8 = 368, against the whole width.
        let five = laid_out(row_of(5), sidebar_of(4), &[]);
        assert_eq!(five.check_fit_in(in_a_row(368, 800), 64), Ok(()));
        assert_eq!(
            five.check_fit_in(in_a_row(367, 800), 64),
            does_not_fit(FitArea::PageWidth, 368, 367)
        );
        // 10·64 + 9·8 + 2·8 = 728, against the height without the row, 2·8 + 44 = 60.
        let ten = laid_out(column(10), sidebar_of(4), &[]);
        assert_eq!(ten.check_fit_in(in_a_row(360, 788), 64), Ok(()));
        assert_eq!(
            ten.check_fit_in(in_a_row(360, 787), 64),
            does_not_fit(FitArea::PageHeight, 728, 727)
        );
        // How wide a sidebar beside the page would be does not count.
        for width in [59, 240] {
            let five = laid_out(row_of(5), vec![], &[("size.sidebar.width", width)]);
            assert_eq!(five.check_fit_in(in_a_row(368, 800), 64), Ok(()), "{width}");
        }
    }

    #[test]
    fn a_row_with_the_strip_is_taller() {
        // 4·64 + 3·8 + 2·8 = 296, and the row with the strip, 2·8 + 44 + 24 + 8 = 92.
        let two = two_pages_laid_out(row_of(1), column(4), sidebar_of(4), &[]);
        assert_eq!(two.check_fit_in(in_a_row(360, 388), 64), Ok(()));
        assert_eq!(
            two.check_fit_in(in_a_row(360, 387), 64),
            does_not_fit(FitArea::PageHeight, 296, 295)
        );
        // Without it the same page fits 32px less.
        let one = laid_out(column(4), sidebar_of(4), &[]);
        assert_eq!(one.check_fit_in(in_a_row(360, 356), 64), Ok(()));
        assert!(one.check_fit_in(in_a_row(360, 355), 64).is_err());
        // A folder has the strip too: 2·64 + 8 + 2·8 = 152, and 92.
        let folder = folder_laid_out(vec![at("low", 1, 1), back("back")]);
        assert_eq!(folder.check_fit_in(in_a_row(360, 244), 64), Ok(()));
        assert_eq!(
            folder.check_fit_in(in_a_row(360, 243), 64),
            does_not_fit(FitArea::PageHeight, 152, 151)
        );
    }

    #[test]
    fn six_buttons_fit_a_row_of_360_and_seven_do_not() {
        let bar = |buttons| laid_out(row_of(1), sidebar_of(buttons), &[]);
        // 2·8 + 6·44 + 5·8 = 320, and one more is 372.
        assert_eq!(bar(6).check_fit_in(in_a_row(360, 800), 64), Ok(()));
        assert_eq!(
            bar(7).check_fit_in(in_a_row(360, 800), 64),
            does_not_fit(FitArea::SidebarWidth, 372, 360)
        );
        assert_eq!(bar(6).check_fit_in(in_a_row(320, 800), 64), Ok(()));
        assert_eq!(
            bar(6).check_fit_in(in_a_row(319, 800), 64),
            does_not_fit(FitArea::SidebarWidth, 320, 319)
        );
        // The strip is over the buttons, and takes none of the width.
        let two = two_pages_laid_out(row_of(1), vec![at("b", 0, 0)], sidebar_of(6), &[]);
        assert_eq!(two.check_fit_in(in_a_row(320, 800), 64), Ok(()));
        // A row with nothing in it fits.
        assert_eq!(bar(0).check_fit_in(in_a_row(80, 800), 64), Ok(()));
    }

    /// The buttons of the sidebar are the larger of what the theme and the room ask for.
    #[test]
    fn the_buttons_of_the_sidebar_are_as_large_as_the_room_asks() {
        let bar = |buttons, width| {
            laid_out(
                row_of(1),
                sidebar_of(buttons),
                &[("size.sidebar.width", width)],
            )
        };
        let asking = |room: Room, bar_button| Room { bar_button, ..room };
        for (bar_button, touch) in [(0, 44), (43, 44), (44, 44), (45, 45), (59, 59)] {
            let at = format!("{bar_button}");
            // In a row: 2·8 + 5·touch + 4·8 across, and 2·8 + touch over the page, 80.
            let across = 48 + 5 * touch;
            let row = |width, height| asking(in_a_row(width, height), bar_button);
            let five = bar(5, 128);
            let across_16 = u16::try_from(across).unwrap();
            assert_eq!(five.check_fit_in(row(across_16, 800), 64), Ok(()), "{at}");
            assert_eq!(
                five.check_fit_in(row(across_16 - 1, 800), 64),
                does_not_fit(FitArea::SidebarWidth, across, across - 1),
                "{at}"
            );
            let high = u16::try_from(80 + 16 + touch).unwrap();
            assert_eq!(five.check_fit_in(row(900, high), 64), Ok(()), "{at}");
            assert_eq!(
                five.check_fit_in(row(900, high - 1), 64),
                does_not_fit(FitArea::PageHeight, 80, 79),
                "{at}"
            );
            // In a column: the same down, and touch across, inside the padding.
            let beside = |height| Room {
                panel: sized(900, height),
                bar: BarShape::Column,
                bar_button,
            };
            assert_eq!(five.check_fit_in(beside(across_16), 64), Ok(()), "{at}");
            assert_eq!(
                five.check_fit_in(beside(across_16 - 1), 64),
                does_not_fit(FitArea::SidebarHeight, across, across - 1),
                "{at}"
            );
            let width = u16::try_from(touch + 16).unwrap();
            assert_eq!(bar(1, width).check_fit_in(beside(300), 64), Ok(()), "{at}");
            assert_eq!(
                bar(1, width - 1).check_fit_in(beside(300), 64),
                does_not_fit(FitArea::SidebarWidth, touch, touch - 1),
                "{at}"
            );
        }
    }

    /// The pages of the folders, and a key by all the cells it covers.
    #[test]
    fn a_row_checks_every_page_and_every_cell() {
        // Seven columns, only in the folder and only by a key of five: 512.
        let folder = folder_laid_out(vec![spanning("wide", 0, 2, 2, 5), back("back")]);
        assert_eq!(folder.check_fit_in(in_a_row(512, 800), 64), Ok(()));
        assert_eq!(
            folder.check_fit_in(in_a_row(511, 800), 64),
            does_not_fit(FitArea::PageWidth, 512, 511)
        );
        // Every page first, and then the sidebar.
        let both = two_pages_laid_out(vec![at("b", 0, 0)], row_of(6), sidebar_of(8), &[]);
        assert_eq!(
            both.check_fit_in(in_a_row(360, 800), 64),
            does_not_fit(FitArea::PageWidth, 440, 360)
        );
        // Nothing left for the page is not a panic.
        assert_eq!(
            both.check_fit_in(in_a_row(360, 20), 64),
            does_not_fit(FitArea::PageHeight, 80, 0)
        );
    }

    #[test]
    fn the_capacity_in_a_row_is_what_fits() {
        // (360 − 16 + 8) / 72 columns, and (800 − 60 − 16 + 8) / 72 rows.
        let one = laid_out(row_of(1), vec![], &[]);
        let most = GridSize { rows: 10, cols: 4 };
        assert_eq!(one.key_capacity_in(in_a_row(360, 800), 64), most);
        assert_eq!(one.sidebar_capacity_in(in_a_row(360, 800)), 6);

        let page = |rows: u32, cols: u32| {
            let cells = |n: u32| u16::try_from(n).unwrap();
            vec![spanning("all", 0, 0, cells(rows), cells(cols))]
        };
        // With an indicator strip and without it.
        let single = |page, buttons| laid_out(page, sidebar_of(buttons), &[]);
        let paged =
            |page, buttons| two_pages_laid_out(page, vec![at("b", 0, 0)], sidebar_of(buttons), &[]);
        type Make<'a> = &'a dyn Fn(Vec<Component>, usize) -> Template;
        for bar in [BarShape::Row, BarShape::Column] {
            for (width, height) in [(360, 800), (371, 824), (480, 1066), (549, 1200), (853, 480)] {
                for bar_button in [0, 46, 59] {
                    for make in [&single as Make, &paged] {
                        let panel = sized(width, height);
                        let room = Room {
                            panel,
                            bar,
                            bar_button,
                        };
                        let at = format!("{room:?}");
                        let GridSize { rows, cols } = make(page(1, 1), 1).key_capacity_in(room, 64);
                        let fits = |page| make(page, 1).check_fit_in(room, 64).is_ok();
                        assert!(fits(page(rows, cols)), "{at}");
                        assert!(!fits(page(rows + 1, cols)), "{at}: one more row");
                        assert!(!fits(page(rows, cols + 1)), "{at}: one more column");

                        let most = make(page(1, 1), 1).sidebar_capacity_in(room) as usize;
                        let holds = |n| make(page(1, 1), n).check_fit_in(room, 64).is_ok();
                        assert!(holds(most), "{at}: {most} buttons");
                        assert!(!holds(most + 1), "{at}: {} buttons", most + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn check_fit_requires_the_layout_tokens() {
        for missing in LAYOUT_TOKENS {
            let theme = layout_catalog_without(missing).defaults();
            let template = TemplateFixture::new()
                .page(vec![component(
                    "btn",
                    Action::App(AppAction::Navigate(NavIntent::NextPage)),
                )])
                .builder()
                .theme(theme)
                .build()
                .unwrap();
            assert_eq!(
                template.check_fit(PANEL),
                Err(InvalidCode::UnknownToken(missing.to_string()).into()),
                "`{missing}` must be required"
            );
        }
        assert_eq!(
            one_page_template().check_fit(PANEL),
            Err(InvalidCode::UnknownToken(LAYOUT_TOKENS[0].to_string()).into())
        );
    }

    #[test]
    fn rejects_two_components_in_the_same_cell() {
        let err = TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .page(vec![at("b", 0, 0), at("c", 1, 2), at("d", 1, 2)])
            .try_build()
            .unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::View(ViewKey::root(page_id(1))),
                code: InvalidCode::CellsOverlap {
                    a: "c".into(),
                    b: "d".into(),
                },
            }
        );
        assert_eq!(
            err.to_string(),
            "components `c` and `d` share a cell on page p1"
        );
    }

    #[test]
    fn two_buttons_sharing_a_cell_overlap() {
        let overlap =
            |a: Component, b: Component| TemplateFixture::new().page(vec![a, b]).try_build().err();
        let cells = |a: &str, b: &str| {
            Some(TemplateInvalid {
                at: Location::View(ViewKey::root(page_id(0))),
                code: InvalidCode::CellsOverlap {
                    a: a.into(),
                    b: b.into(),
                },
            })
        };
        // A 2×3 button from (1, 1) covers rows 1–2 and columns 1–3.
        let wide = || spanning("wide", 1, 1, 2, 3);
        for (row, col) in [(1, 1), (2, 3), (1, 3), (2, 1), (2, 2)] {
            assert_eq!(
                overlap(wide(), at("x", row, col)),
                cells("wide", "x"),
                "({row}, {col}) is inside"
            );
            // In the other order the names follow it.
            assert_eq!(
                overlap(at("x", row, col), wide()),
                cells("x", "wide"),
                "({row}, {col}) is inside"
            );
        }
        for (row, col) in [(0, 1), (3, 1), (1, 0), (1, 4), (0, 0), (3, 4)] {
            assert_eq!(
                overlap(wide(), at("x", row, col)),
                None,
                "({row}, {col}) is outside"
            );
        }
        // Two spanning buttons that only touch the same corner cell.
        assert_eq!(
            overlap(wide(), spanning("tall", 0, 3, 2, 1)),
            cells("wide", "tall")
        );
        assert_eq!(overlap(wide(), spanning("tall", 0, 4, 4, 1)), None);
        // A span past the end of `u16` neither wraps nor panics: three rows
        // from the last but one reach the last.
        assert_eq!(
            overlap(spanning("far", u16::MAX - 1, 0, 3, 1), at("x", u16::MAX, 0)),
            cells("far", "x")
        );
        assert_eq!(
            overlap(
                spanning("far", u16::MAX, u16::MAX, u16::MAX, u16::MAX),
                at("x", 0, 0)
            ),
            None
        );
    }

    #[test]
    fn a_span_counts_for_the_grid_size_and_the_fit() {
        let page = Page::new(page_id(0), vec![spanning("a", 0, 0, 2, 3), at("b", 0, 3)]).unwrap();
        assert_eq!(page.grid_size(), GridSize { rows: 2, cols: 4 });
        let tall = Page::new(page_id(0), vec![spanning("a", 1, 0, 4, 1)]).unwrap();
        assert_eq!(tall.grid_size(), GridSize { rows: 5, cols: 1 });

        // Ten columns fit next to the sidebar, eleven do not (as in
        // `rejects_a_grid_too_wide`): a button at column 8 spanning two ends
        // at the tenth, one at column 9 spanning two at the eleventh.
        assert_eq!(
            laid_out(vec![spanning("a", 0, 8, 1, 2)], vec![], &[]).check_fit(PANEL),
            Ok(())
        );
        assert_eq!(
            laid_out(vec![spanning("a", 0, 9, 1, 2)], vec![], &[]).check_fit(PANEL),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageWidth,
                needed: 800,
                available: 772,
            }
            .into())
        );
        // Four rows fit the tight theme of `fits_at_the_exact_height`; a
        // button at row 1 spanning four needs five.
        let tight = [
            ("size.button.min", 64),
            ("size.page.gap", 12),
            ("size.page.padding", 4),
        ];
        assert_eq!(
            laid_out(vec![spanning("a", 0, 0, 4, 1)], vec![], &tight).check_fit(PANEL),
            Ok(())
        );
        assert_eq!(
            laid_out(vec![spanning("a", 1, 0, 4, 1)], vec![], &tight).check_fit(PANEL),
            Err(InvalidCode::ThemeDoesNotFit {
                area: FitArea::PageHeight,
                needed: 376,
                available: 300,
            }
            .into())
        );
    }

    #[test]
    fn a_sidebar_button_spanning_cells_is_rejected() {
        let in_sidebar = |button: Component| {
            TemplateFixture::new()
                .page(vec![at("a", 0, 0)])
                .sidebar(vec![at("first", 0, 0), button])
                .try_build()
                .err()
        };
        for (button, field) in [
            (spanning("lock", 1, 0, 2, 1), "row_span"),
            (spanning("lock", 1, 0, 1, 2), "col_span"),
            (spanning("lock", 1, 0, 2, 2), "row_span"),
        ] {
            let err = in_sidebar(button);
            assert_eq!(
                err,
                Some(TemplateInvalid {
                    at: Location::Component(ComponentId::new("lock")),
                    code: InvalidCode::NotAllowedInSidebar { field },
                })
            );
            assert_eq!(
                err.unwrap().to_string(),
                format!("`lock` is in the sidebar, which does not allow `{field}`")
            );
        }
        assert_eq!(in_sidebar(spanning("lock", 1, 0, 1, 1)), None);
    }

    #[test]
    fn a_button_may_show_an_icon_over_its_image() {
        let both = ComponentBuilder::button("both")
            .icon(ImageRef(0))
            .image(ImageRef(1))
            .build();

        let built = TemplateFixture::new()
            .page(vec![both])
            .builder()
            .images(vec![image("a.png"), image("b.png")])
            .build()
            .unwrap();

        let button = &built.pages()[0].components()[0];
        assert_eq!(
            (button.visual.icon, button.visual.image),
            (Some(ImageRef(0)), Some(ImageRef(1)))
        );
    }

    #[test]
    fn a_face_may_put_an_icon_on_a_button_with_an_image() {
        let iconic = show::Face {
            condition: show::Condition::Above(80),
            label: None,
            sublabel: None,
            icon: Some(ImageRef(0)),
            image: None,
            style: ThemeOverrides::default(),
            tone: None,
            tap: None,
            languages: std::collections::BTreeMap::new(),
        };
        let pictured = ComponentBuilder::button("pictured")
            .no_tap()
            .image(ImageRef(1))
            .show(Show {
                source: Source::SystemCpu,
                every_ms: None,
                faces: vec![iconic],
                decimal_mark: '.',
            })
            .build();

        let built = TemplateFixture::new()
            .page(vec![pictured])
            .builder()
            .images(vec![image("a.png"), image("b.png")])
            .build()
            .unwrap();

        let faced = built.pages()[0].components()[0].with_face(0);
        assert_eq!(
            (faced.visual.icon, faced.visual.image),
            (Some(ImageRef(0)), Some(ImageRef(1)))
        );
    }

    const HALO: &str = "color.button.halo.rest";
    const SHADOW: &str = "color.button.shadow";

    /// A catalog of the colour tokens `paths`, each black by default: a
    /// template may change them unless they are a tone's.
    fn colour_catalog(paths: &[&str]) -> ThemeCatalog {
        ThemeCatalog::new(
            paths
                .iter()
                .map(|path| TokenSpec {
                    path: TokenPath::new(path).unwrap(),
                    default: TokenValue::Color(Srgb8 { r: 0, g: 0, b: 0 }.into()),
                    themeable: !path.starts_with("color.tone."),
                    fixed: false,
                    rule: TokenRule::Any,
                    alias: None,
                })
                .collect(),
        )
        .unwrap()
    }

    fn rgba(r: u8, g: u8, b: u8, a: u8) -> TokenValue {
        TokenValue::Color(Rgba8 { r, g, b, a })
    }

    /// The `style` a button or a face writes as `tokens`, checked like a
    /// button's.
    fn halo_style(tokens: &[(&str, TokenValue)]) -> Result<ThemeOverrides, TemplateInvalid> {
        colour_catalog(&[HALO, SHADOW]).resolve_partial(
            tokens
                .iter()
                .map(|(path, value)| (path.to_string(), value.clone()))
                .collect(),
        )
    }

    #[test]
    fn a_tone_gives_its_halo() {
        let catalog = ThemeCatalog::new(vec![TokenSpec {
            path: TokenPath::new("color.tone.danger.halo").unwrap(),
            default: rgba(0xff, 0x4d, 0x63, 255),
            themeable: false,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        }])
        .unwrap();
        let style = catalog.defaults().tone_style(theme::Tone::Danger);
        assert_eq!(style.get(HALO), Some(&rgba(0xff, 0x4d, 0x63, 255)));
    }

    #[test]
    fn a_style_may_set_the_halo_and_the_shadow() {
        let halo = rgba(0x39, 0xe3, 0xff, 0x80);
        let shadow = rgba(0, 0, 0, 0x73);
        let style = halo_style(&[(HALO, halo.clone()), (SHADOW, shadow.clone())]);
        assert_eq!(
            style.as_ref().map(|s| (s.get(HALO), s.get(SHADOW))),
            Ok((Some(&halo), Some(&shadow)))
        );
        let mut styled = ComponentBuilder::button("styled").build();
        styled.style = style.unwrap();

        let built = TemplateFixture::new().page(vec![styled]).build();

        let button = &built.pages()[0].components()[0];
        assert_eq!(button.style.get(HALO), Some(&halo));
        assert_eq!(button.style.get(SHADOW), Some(&shadow));
    }

    #[test]
    fn a_face_may_set_the_halo() {
        let halo = rgba(0xff, 0x4d, 0x63, 0xcc);
        let style = halo_style(&[(HALO, halo.clone())]);
        assert_eq!(
            style.as_ref().map(|s| s.get(HALO)),
            Ok(Some(&halo)),
            "a face's `style` takes the halo"
        );
        let hot = show::Face {
            condition: show::Condition::Above(80),
            label: None,
            sublabel: None,
            icon: None,
            image: None,
            style: style.unwrap(),
            tone: None,
            tap: None,
            languages: std::collections::BTreeMap::new(),
        };
        let cpu = ComponentBuilder::button("cpu")
            .no_tap()
            .label("CPU")
            .show(Show {
                source: Source::SystemCpu,
                every_ms: None,
                faces: vec![hot],
                decimal_mark: '.',
            })
            .build();

        let built = TemplateFixture::new().page(vec![cpu]).build();

        let faced = built.pages()[0].components()[0].with_face(0);
        assert_eq!(faced.style.get(HALO), Some(&halo));
    }

    const CHIP: &str = "color.button.chip.background.rest";

    #[test]
    fn a_tone_gives_its_chip() {
        let chip = rgba(0x7f, 0xe6, 0xa8, 0x38);
        let catalog = ThemeCatalog::new(vec![TokenSpec {
            path: TokenPath::new("color.tone.success.chip.background").unwrap(),
            default: chip.clone(),
            themeable: false,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        }])
        .unwrap();
        let style = catalog.defaults().tone_style(theme::Tone::Success);
        assert_eq!(style.get(CHIP), Some(&chip));
    }

    #[test]
    fn a_face_may_set_the_chip() {
        let chip = rgba(0x7f, 0xe6, 0xa8, 0x38);
        let style = colour_catalog(&[CHIP]).resolve_partial(vec![(CHIP.to_string(), chip.clone())]);
        assert_eq!(
            style.as_ref().map(|s| s.get(CHIP)),
            Ok(Some(&chip)),
            "a face's `style` takes the chip"
        );
        let hot = show::Face {
            condition: show::Condition::Above(80),
            label: None,
            sublabel: None,
            icon: None,
            image: None,
            style: style.unwrap(),
            tone: None,
            tap: None,
            languages: std::collections::BTreeMap::new(),
        };
        let cpu = ComponentBuilder::button("cpu")
            .no_tap()
            .label("CPU")
            .show(Show {
                source: Source::SystemCpu,
                every_ms: None,
                faces: vec![hot],
                decimal_mark: '.',
            })
            .build();

        let built = TemplateFixture::new().page(vec![cpu]).build();

        let button = &built.pages()[0].components()[0];
        assert_eq!(button.style.get(CHIP), None);
        assert_eq!(button.with_face(0).style.get(CHIP), Some(&chip));
    }

    /// A face of the CPU above 80 that changes only the sublabel.
    fn sublabel_face(sublabel: &str) -> show::Face {
        show::Face {
            condition: show::Condition::Above(80),
            label: None,
            sublabel: Some(sublabel.to_string()),
            icon: None,
            image: None,
            style: ThemeOverrides::default(),
            tone: None,
            tap: None,
            languages: std::collections::BTreeMap::new(),
        }
    }

    fn cpu_show(faces: Vec<show::Face>) -> Show {
        Show {
            source: Source::SystemCpu,
            every_ms: None,
            faces,
            decimal_mark: '.',
        }
    }

    #[test]
    fn a_sublabel_is_refused_in_the_sidebar() {
        let mut lock = ComponentBuilder::button("lock")
            .tap(Action::App(AppAction::ToggleLock))
            .build();
        lock.visual.sublabel = Some("Panel".into());
        let err = TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .sidebar(vec![lock])
            .try_build()
            .unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::Component(ComponentId::new("lock")),
                code: InvalidCode::NotAllowedInSidebar { field: "sublabel" },
            }
        );
        assert_eq!(
            err.to_string(),
            "`lock` is in the sidebar, which does not allow `sublabel`"
        );

        // A face of a sidebar button cannot give it one either.
        let cpu = ComponentBuilder::button("cpu")
            .no_tap()
            .show(cpu_show(vec![sublabel_face("Hot")]))
            .build();
        let err = TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .sidebar(vec![cpu])
            .try_build()
            .unwrap_err();
        assert_eq!(
            err,
            TemplateInvalid {
                at: Location::Component(ComponentId::new("cpu")),
                code: InvalidCode::InState {
                    state: 1,
                    code: Box::new(InvalidCode::NotAllowedInSidebar { field: "sublabel" }),
                },
            }
        );

        // On a page, it is the button's own.
        let mut key = at("a", 0, 0);
        key.visual.sublabel = Some("Ctrl+S".into());
        assert!(TemplateFixture::new().page(vec![key]).try_build().is_ok());
    }

    #[test]
    fn a_sublabel_is_taken_by_quit_on_a_page() {
        let mut quit = ComponentBuilder::button("quit")
            .tap(Action::App(AppAction::Quit))
            .build();
        quit.visual.sublabel = Some("Bye".into());
        let built = TemplateFixture::new().page(vec![quit.clone()]).try_build();
        assert_eq!(
            built.map(|built| built.pages()[0].components().to_vec()),
            Ok(vec![quit])
        );
    }

    #[test]
    fn a_face_may_change_the_sublabel() {
        let mut cpu = ComponentBuilder::button("cpu")
            .no_tap()
            .label("{value}%")
            .show(cpu_show(vec![sublabel_face("Hot {value}%")]))
            .build();
        cpu.visual.sublabel = Some("CPU {value}".into());

        let built = TemplateFixture::new().page(vec![cpu]).build();
        let cpu = &built.pages()[0].components()[0];

        // The face's, as it is written, and the button's own past it.
        assert_eq!(
            cpu.with_face(0).visual.sublabel.as_deref(),
            Some("Hot {value}%")
        );
        assert_eq!(
            cpu.with_face(1).visual.sublabel.as_deref(),
            Some("CPU {value}")
        );
        // As it shows, with the value written in.
        let hot = cpu.faced(Some(&Reading::Percent(90)));
        assert_eq!(hot.visual.sublabel.as_deref(), Some("Hot 90%"));
        assert_eq!(hot.visual.label.as_deref(), Some("90%"));
        let idle = cpu.faced(Some(&Reading::Percent(10)));
        assert_eq!(idle.visual.sublabel.as_deref(), Some("CPU 10"));
        // A face that gives none keeps the button's.
        let mut plain = sublabel_face("");
        plain.sublabel = None;
        let mut kept = ComponentBuilder::button("kept")
            .no_tap()
            .show(cpu_show(vec![plain]))
            .build();
        kept.visual.sublabel = Some("RAM".into());
        assert_eq!(kept.with_face(0).visual.sublabel.as_deref(), Some("RAM"));
    }

    const TEXT: &str = "color.button.text.rest";
    const SECONDARY: &str = "color.button.secondary.text.rest";

    #[test]
    fn the_secondary_text_follows_the_text_of_a_style() {
        let white = rgba(0xff, 0xff, 0xff, 255);
        let style = colour_catalog(&[TEXT, SECONDARY])
            .resolve_partial(vec![(TEXT.to_string(), white.clone())])
            .unwrap();
        assert_eq!(style.get(TEXT), Some(&white));
        assert_eq!(style.get(SECONDARY), Some(&white));
    }

    #[test]
    fn a_tone_gives_its_text_to_the_secondary_text() {
        let text = rgba(0xf7, 0xe3, 0xe5, 255);
        let catalog = ThemeCatalog::new(vec![TokenSpec {
            path: TokenPath::new("color.tone.danger.text").unwrap(),
            default: text.clone(),
            themeable: false,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        }])
        .unwrap();
        let style = catalog.defaults().tone_style(theme::Tone::Danger);
        assert_eq!(style.get(TEXT), Some(&text));
        assert_eq!(style.get(SECONDARY), Some(&text));
    }

    #[test]
    fn sidebar_buttons_may_share_a_cell() {
        // The sidebar is a column ordered by `row`, not a grid.
        assert!(TemplateFixture::new()
            .page(vec![at("a", 0, 0)])
            .sidebar(vec![at("s0", 0, 0), at("s1", 0, 0)])
            .try_build()
            .is_ok());
    }

    #[test]
    fn duplicate_ids_are_checked_before_cells() {
        assert_eq!(
            TemplateFixture::new()
                .page(vec![at("dup", 0, 0), at("dup", 0, 0)])
                .try_build()
                .unwrap_err(),
            InvalidCode::DuplicateComponentId("dup".into()).into()
        );
    }

    #[test]
    fn cells_are_checked_before_page_references() {
        assert!(matches!(
            TemplateFixture::new()
                .page(vec![
                    component(
                        "jump",
                        Action::App(AppAction::Navigate(NavIntent::GoToPage(page_id(5))))
                    ),
                    at("b", 0, 0),
                ])
                .try_build()
                .unwrap_err()
                .code,
            InvalidCode::CellsOverlap { .. }
        ));
    }
}
