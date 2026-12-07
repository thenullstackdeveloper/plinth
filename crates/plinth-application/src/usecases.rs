//! Use cases = inbound ports. Thin functions that orchestrate the domain and the
//! outbound ports. The UI layer (in a later phase) calls these entry points; it
//! never touches the ports or the domain directly.

use std::time::Duration;

use plinth_domain::{
    Action, AfterPress, AppAction, Component, ComponentId, DeckId, DeckIndex, DomainError, Gesture,
    ImageRef, NavIntent, NavTransition, Refusal, RuntimeState, Template, ViewKey, Visible,
};

use crate::dto::{
    ActionKind, ComponentView, Crumb, CurrentView, GestureView, PageView, RenderState,
};
use crate::plan::{compile, run_plan};
use crate::ports::{
    Clock, GameKeybindProvider, InputSender, ProviderError, ResolveError, TemplateError,
    TemplateSource,
};
use crate::theme_css::{override_vars, theme_vars};

/// The unified error of the application layer.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    Resolve(#[from] ResolveError),
    #[error(transparent)]
    Input(#[from] crate::ports::InputError),
    #[error(transparent)]
    Template(#[from] TemplateError),
    #[error(transparent)]
    Provider(#[from] ProviderError),
}

/// The pause between two steps of a literal macro, so the game reads each one.
/// None before the first step or after the last. The domain's
/// [`plinth_domain::limits::MACRO_STROKE_GAP`], under its 1.0 name.
pub const MACRO_STEP_GAP: Duration = plinth_domain::limits::MACRO_STROKE_GAP;

/// LoadTemplate — loads an already-validated template from a `TemplateSource`.
pub fn load_template<S: TemplateSource>(source: &S, reference: &str) -> Result<Template, AppError> {
    Ok(source.load(reference)?)
}

/// RefreshKeybinds — re-reads the game's real keybind configuration.
pub fn refresh_keybinds<P: GameKeybindProvider>(provider: &mut P) -> Result<(), AppError> {
    Ok(provider.refresh()?)
}

/// Navigate — moves as `intent` says, through the lock first, and reports
/// the transition. It is the swipe's way, so the lock treats it as the
/// template's `swipe_lock_rule` says.
pub fn navigate(
    state: &mut RuntimeState,
    template: &Template,
    intent: &NavIntent,
) -> Result<NavTransition, AppError> {
    Ok(state.apply(
        &AppAction::Navigate(intent.clone()),
        template,
        template.swipe_lock_rule(),
    )?)
}

/// ToggleLock — toggles the lock.
pub fn toggle_lock(state: &mut RuntimeState) {
    state.toggle_lock();
}

/// SwitchSidebarSide — switches the sidebar side.
pub fn switch_sidebar_side(state: &mut RuntimeState) {
    state.switch_sidebar();
}

/// What a press did: how the view changed, and whether the host must close
/// the app. The engine never closes anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub transition: NavTransition,
    pub quit: bool,
}

/// Press — the one use case of a press on a component, by any gesture.
///
/// `seen` is the view the press was made on. Before anything is sent it is
/// refused if `seen` is not the view on screen (`StaleView`) or the
/// component is not in it (`NotVisible`); a component the template does not
/// have is `UnknownComponent`, and a `gesture` it does not have is
/// `NoGesture`. Then it is refused if the lock blocks the gesture, as the
/// button's [`Component::lock_rule_for`] says (`LockEngaged`), whatever its
/// action. Then the action of the gesture is compiled to a
/// [`Plan`](crate::plan::Plan), which refuses an unbound game action, an
/// app action an edge stops or a press too long before anything is sent,
/// and the plan is run: each step does exactly one thing, an app step only
/// changes the `RuntimeState` and a key step only sends keys; a button's
/// `steps` may hold both kinds.
///
/// A gesture on a button of the page of a folder that sends keys and
/// changes nothing (a game, key or steps action) then does what the
/// folder's `after_press` says, once its keys went out. One whose `steps`
/// change the view does not.
// What was pressed, how and where, then the state and the three ports, each
// by name: grouping them would only hide which one a caller passes.
#[allow(clippy::too_many_arguments)]
pub fn press<I, P, C>(
    component: &ComponentId,
    gesture: Gesture,
    seen: &ViewKey,
    template: &Template,
    state: &mut RuntimeState,
    input: &I,
    provider: &P,
    clock: &C,
) -> Result<Outcome, AppError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
{
    if *seen != state.nav().current() {
        return Err(Refusal::StaleView.into());
    }
    // A view on screen that is not this template's: nothing pressed matches
    // the screen.
    let visible = template.visible(seen).ok_or(Refusal::StaleView)?;
    let component = match visible.find(component) {
        Some(c) => c,
        None if template.find_component(component).is_some() => {
            return Err(Refusal::NotVisible.into())
        }
        None => return Err(DomainError::UnknownComponent(component.as_str().to_string()).into()),
    };

    let action = component.action_for(gesture).ok_or(Refusal::NoGesture)?;

    // The lock, as the button's rule for this gesture says, before anything
    // is compiled: a key it blocks sends nothing.
    let rule = component.lock_rule_for(gesture);
    if !state.lock_allows(rule) {
        return Err(Refusal::LockEngaged.into());
    }

    // The split by step is the security guarantee: an app step only
    // mutates the `RuntimeState` (never injects keys); a game or key step
    // only emits keys (never touches navigation). `compile` refuses before
    // anything is sent; every app action goes through the one lock gate,
    // quitting too.
    let mut plan = compile(action, rule, provider, state, template)?;
    plan.on_success
        .extend(after_press(&visible, component, action, state, template));
    run_plan(&plan, state, template, input, clock)
}

/// What a press on `component` of `visible` that fired `action` does after
/// its keys went out: close the folder on screen (`Back`) or go back to the
/// root (`Home`), as the folder's `after_press` says; `stay` does nothing.
/// Only a game, key or steps action of a button on the folder's page closes
/// it, not one in the sidebar, not one whose steps hold a panel action (it
/// already chose the view), and not with the lock on: the keys go out and
/// the view stays.
fn after_press(
    visible: &Visible<'_>,
    component: &Component,
    action: &Action,
    state: &RuntimeState,
    template: &Template,
) -> Option<AppAction> {
    let DeckId::Folder(folder) = visible.key().deck() else {
        return None;
    };
    // A sequence with a panel step already chose the view; one without
    // always sends keys, since it cannot end with a wait.
    let sends_keys = match action {
        Action::Game(_) | Action::Keys(_) => true,
        Action::Sequence(sequence) => sequence.apps().next().is_none(),
        Action::App(_) => false,
    };
    let on_page = visible
        .page()
        .components()
        .iter()
        .any(|c| c.id == component.id);
    if !sends_keys || !on_page || state.is_locked() {
        return None;
    }
    let intent = match template.folder(folder)?.after_press() {
        AfterPress::Close => NavIntent::Back,
        AfterPress::Home => NavIntent::Home,
        AfterPress::Stay => return None,
    };
    Some(AppAction::Navigate(intent))
}

/// The id of a template's image for the UI: `t<generation>i<index>`. The
/// host raises `generation` on every template it loads, so an id never
/// points to an image of the template before.
pub fn image_id(generation: u64, image: ImageRef) -> String {
    format!("t{generation}i{}", image.0)
}

/// Whether `gesture` on `component` now would do what it says: never for a
/// gesture it does not have; not while the lock blocks it, as its
/// `lock_rule_for` the gesture says; then an app action through the same
/// gate as `apply`, the edges; a sequence, its panel steps applied in order
/// on a copy of the state, each through that gate; a game or key action is
/// never refused by an edge.
pub(crate) fn is_available(
    component: &Component,
    gesture: Gesture,
    state: &RuntimeState,
    template: &Template,
) -> bool {
    let Some(action) = component.action_for(gesture) else {
        return false;
    };
    let rule = component.lock_rule_for(gesture);
    if !state.lock_allows(rule) {
        return false;
    }
    match action {
        Action::App(a) => state.can(a, template, rule),
        Action::Game(_) | Action::Keys(_) => true,
        Action::Sequence(sequence) => {
            let mut trial = state.clone();
            sequence
                .apps()
                .all(|app| trial.apply(app, template, rule).is_ok())
        }
    }
}

/// QueryRenderState — projects the current state into a DTO for the UI.
/// `generation` is the host's count of loaded templates, for the image ids.
pub fn query_render_state(
    template: &Template,
    state: &RuntimeState,
    generation: u64,
) -> RenderState {
    let to_view = |c: &Component| ComponentView {
        id: c.id.as_str().to_string(),
        row: c.position.row,
        col: c.position.col,
        row_span: c.position.row_span,
        col_span: c.position.col_span,
        label: c.visual.label.clone(),
        icon_id: c.visual.icon.map(|icon| image_id(generation, icon)),
        image_id: c.visual.image.map(|image| image_id(generation, image)),
        hide_label: c.visual.hide_label,
        style: override_vars(&c.style),
        action_kind: match c.action {
            Action::App(_) => ActionKind::App,
            Action::Game(_) => ActionKind::Game,
            Action::Keys(_) => ActionKind::Keys,
            Action::Sequence(_) => ActionKind::Steps,
        },
        long_press: c.long_press.as_ref().map(|_| GestureView {
            enabled: is_available(c, Gesture::LongPress, state, template),
        }),
        double_tap: c.double_tap.as_ref().map(|_| GestureView {
            enabled: is_available(c, Gesture::DoubleTap, state, template),
        }),
        enabled: is_available(c, Gesture::Tap, state, template),
    };

    // A state only holds pages of its template: the host rebuilds it with
    // every template (`panel.rs`, `put_template`).
    let key = state.nav().current();
    let page_index = state.nav().position(template).unwrap_or(0);
    let shown = template
        .visible(&key)
        .or_else(|| template.views().next())
        .expect("`build` refuses a template with no pages");
    let grid = shown.page().grid_size();
    let page = PageView {
        components: shown.page().components().iter().map(to_view).collect(),
        rows: grid.rows,
        cols: grid.cols,
        background_id: template
            .page_background(&key)
            .map(|background| image_id(generation, background)),
    };
    // The sidebar is one column, shown top to bottom by `row` (then `col`),
    // whatever order the template lists its buttons in. The sort is stable.
    let mut sidebar: Vec<ComponentView> = shown.sidebar().components.iter().map(to_view).collect();
    sidebar.sort_by_key(|c| (c.row, c.col));

    // The open folders, outermost first, each by its `name` or its id.
    let trail = state
        .nav()
        .folders()
        .map(|id| Crumb {
            id: id.clone(),
            name: template
                .folder(id)
                .and_then(|folder| folder.name())
                .map_or_else(|| id.as_str().to_string(), |name| name.as_str().to_string()),
        })
        .collect();

    let view = CurrentView {
        page_index,
        page_count: DeckIndex::page_count(template, key.deck()),
        trail,
        page_name: shown.page().name().map(|name| name.as_str().to_string()),
        page,
        key,
    };

    RenderState {
        view,
        sidebar,
        sidebar_side: state.sidebar_side(),
        locked: state.is_locked(),
        can_swipe: state.lock_allows(template.swipe_lock_rule()),
        theme: theme_vars(template.theme()),
        page_transition_ms: template.theme().ms("motion.page-transition").unwrap_or(0),
        effects: template.effects(),
        gestures: template.gestures(),
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::ports::KeyEvent;
    use crate::testing::{FakeClock, FakeInputSender, FakeKeybindProvider};
    use plinth_domain::testing::{ComponentBuilder, TemplateFixture};
    use plinth_domain::{
        ActionCatalog, FolderId, KeyChord, KeyMacro, PageId, ScanCode, Sequence, SidebarSide, Step,
    };

    const M: u16 = 50;
    const Q: u16 = 16;

    fn page_id(n: usize) -> PageId {
        PageId::declared(&format!("p{n}")).unwrap()
    }

    fn nav(intent: NavIntent) -> Step {
        Step::App(AppAction::Navigate(intent))
    }

    fn tap_m() -> Step {
        Step::Keys {
            keys: KeyMacro::new(vec![KeyChord::single(ScanCode(M))]).unwrap(),
            hold: Duration::ZERO,
        }
    }

    fn steps_button(id: &str, col: u16, steps: Vec<Step>) -> Component {
        ComponentBuilder::button(id)
            .at(0, col)
            .label(id)
            .tap(Action::Sequence(Sequence::new(steps).unwrap()))
            .build()
    }

    /// Literal keys: a tap of `code`.
    fn keys(code: u16) -> Action {
        Action::Keys(KeyMacro::new(vec![KeyChord::single(ScanCode(code))]).unwrap())
    }

    fn app(intent: NavIntent) -> Action {
        Action::App(AppAction::Navigate(intent))
    }

    /// Page 0 with `b`, a tap of M and a long press of `long_press`, and
    /// `plain`, a tap of M only; page 1 so a next page goes somewhere.
    fn with_a_long_press(long_press: Action) -> Template {
        TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("b")
                    .tap(keys(M))
                    .long_press(long_press)
                    .build(),
                ComponentBuilder::button("plain")
                    .at(0, 1)
                    .tap(keys(M))
                    .build(),
            ])
            .page(vec![ComponentBuilder::button("x").build()])
            .build()
    }

    /// `gesture` on `id` of `template`, seen on the view on screen: its
    /// result and the keys it sent.
    fn press_with(
        template: &Template,
        state: &mut RuntimeState,
        id: &str,
        gesture: Gesture,
    ) -> (Result<Outcome, AppError>, Vec<KeyEvent>) {
        let input = FakeInputSender::new();
        let seen = state.nav().current();
        let result = press(
            &ComponentId::new(id),
            gesture,
            &seen,
            template,
            state,
            &input,
            &FakeKeybindProvider::new(vec![], ActionCatalog::from_actions([])),
            &FakeClock::new(),
        );
        (result, input.recorded())
    }

    fn tap_of(code: u16) -> Vec<KeyEvent> {
        vec![KeyEvent::down(ScanCode(code)), KeyEvent::up(ScanCode(code))]
    }

    #[test]
    fn a_long_press_runs_its_own_action() {
        let template = with_a_long_press(keys(Q));
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));

        let (result, sent) = press_with(&template, &mut state, "b", Gesture::LongPress);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(Q));
        // The tap still sends its own.
        let (result, sent) = press_with(&template, &mut state, "b", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(M));
    }

    /// W, the key of a double tap.
    const W: u16 = 17;

    #[test]
    fn a_double_tap_runs_its_own_action() {
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("b")
                .tap(keys(M))
                .long_press(keys(Q))
                .double_tap(keys(W))
                .build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));

        let (result, sent) = press_with(&template, &mut state, "b", Gesture::DoubleTap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(W));
        // The tap and the long press still send their own.
        let (_, sent) = press_with(&template, &mut state, "b", Gesture::Tap);
        assert_eq!(sent, tap_of(M));
        let (_, sent) = press_with(&template, &mut state, "b", Gesture::LongPress);
        assert_eq!(sent, tap_of(Q));

        // A button without a double tap refuses one, and sends nothing.
        let template = with_a_long_press(keys(Q));
        let (result, sent) = press_with(&template, &mut state, "b", Gesture::DoubleTap);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::NoGesture))),
            "{result:?}"
        );
        assert!(sent.is_empty());
    }

    #[test]
    fn availability_follows_the_double_tap() {
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("b")
                    .tap(keys(M))
                    .double_tap(app(NavIntent::NextPage))
                    .build(),
                ComponentBuilder::button("plain")
                    .at(0, 1)
                    .tap(keys(M))
                    .build(),
            ])
            .page(vec![ComponentBuilder::button("x").build()])
            .build();
        let views = |locked: bool| {
            let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
            if locked {
                state.toggle_lock();
            }
            query_render_state(&template, &state, 1)
                .view
                .page
                .components
        };
        let gestures = |c: &ComponentView| (c.id.clone(), c.enabled, c.long_press, c.double_tap);
        let enabled = Some(GestureView { enabled: true });
        let disabled = Some(GestureView { enabled: false });

        let unlocked: Vec<_> = views(false).iter().map(gestures).collect();
        assert_eq!(
            unlocked,
            vec![
                ("b".into(), true, None, enabled),
                ("plain".into(), true, None, None)
            ]
        );
        // The lock stops the page change of the double tap, not the keys of the tap.
        let locked: Vec<_> = views(true).iter().map(gestures).collect();
        assert_eq!(
            locked,
            vec![
                ("b".into(), true, None, disabled),
                ("plain".into(), true, None, None)
            ]
        );
    }

    #[test]
    fn the_lock_refuses_a_long_press_it_blocks() {
        let template = with_a_long_press(app(NavIntent::NextPage));
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.toggle_lock();

        // The keys of the tap go through the lock…
        let (result, sent) = press_with(&template, &mut state, "b", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(M));
        // …and the page change of the long press does not.
        let before = state.clone();
        let (result, sent) = press_with(&template, &mut state, "b", Gesture::LongPress);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
            "{result:?}"
        );
        assert_eq!(sent, vec![]);
        assert_eq!(state, before);
    }

    #[test]
    fn a_gesture_the_button_lacks_is_refused() {
        let template = with_a_long_press(keys(Q));
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let before = state.clone();

        for gesture in [Gesture::LongPress, Gesture::DoubleTap] {
            let (result, sent) = press_with(&template, &mut state, "plain", gesture);
            assert!(
                matches!(result, Err(AppError::Refused(Refusal::NoGesture))),
                "{gesture}: {result:?}"
            );
            assert_eq!(sent, vec![], "{gesture}");
        }
        // `b` has a long press, not a double tap.
        let (result, sent) = press_with(&template, &mut state, "b", Gesture::DoubleTap);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::NoGesture))),
            "{result:?}"
        );
        assert_eq!(sent, vec![]);
        assert_eq!(state, before);
    }

    #[test]
    fn after_press_follows_the_gesture() {
        let raid = FolderId::new("raid").unwrap();
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("open")
                .tap(app(NavIntent::OpenFolder(raid.clone())))
                .build()])
            .page(vec![ComponentBuilder::button("x").build()])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![
                    // A tap of keys, a long press that goes to page 1.
                    ComponentBuilder::button("jump")
                        .tap(keys(M))
                        .long_press(app(NavIntent::GoToPage(page_id(1))))
                        .build(),
                    // A tap that goes back, a long press of keys.
                    ComponentBuilder::button("ready")
                        .at(0, 1)
                        .tap(app(NavIntent::Back))
                        .long_press(keys(Q))
                        .build(),
                ]],
            )
            .build();
        let in_raid = || {
            let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
            navigate(&mut state, &template, &NavIntent::OpenFolder(raid.clone())).unwrap();
            state
        };

        // The long press chose the view: no `close` after it.
        let mut state = in_raid();
        let (result, sent) = press_with(&template, &mut state, "jump", Gesture::LongPress);
        assert_eq!(
            result.unwrap(),
            Outcome {
                transition: NavTransition::Replace,
                quit: false
            }
        );
        assert_eq!(sent, vec![]);
        assert_eq!(state.nav().current(), ViewKey::root(page_id(1)));

        // The long press sent keys: the folder closes after them.
        let mut state = in_raid();
        let (result, sent) = press_with(&template, &mut state, "ready", Gesture::LongPress);
        assert_eq!(
            result.unwrap(),
            Outcome {
                transition: NavTransition::Pop,
                quit: false
            }
        );
        assert_eq!(sent, tap_of(Q));
        assert_eq!(state.nav().current(), ViewKey::root(page_id(0)));
    }

    #[test]
    fn availability_follows_the_gesture() {
        let template = with_a_long_press(app(NavIntent::NextPage));
        let views = |locked: bool| {
            let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
            if locked {
                state.toggle_lock();
            }
            query_render_state(&template, &state, 1)
                .view
                .page
                .components
        };
        let gestures = |c: &ComponentView| (c.id.clone(), c.enabled, c.long_press);
        let enabled = Some(GestureView { enabled: true });
        let disabled = Some(GestureView { enabled: false });

        let unlocked: Vec<_> = views(false).iter().map(gestures).collect();
        assert_eq!(
            unlocked,
            vec![("b".into(), true, enabled), ("plain".into(), true, None)]
        );
        // The lock stops the page change of the long press, not the keys of the tap.
        let locked: Vec<_> = views(true).iter().map(gestures).collect();
        assert_eq!(
            locked,
            vec![("b".into(), true, disabled), ("plain".into(), true, None)]
        );
    }

    #[test]
    fn a_sequence_with_a_panel_step_does_not_close_its_folder() {
        let raid = FolderId::new("raid").unwrap();
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("open")
                .tap(Action::App(AppAction::Navigate(NavIntent::OpenFolder(
                    raid.clone(),
                ))))
                .build()])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![steps_button(
                    "go_home",
                    0,
                    vec![tap_m(), nav(NavIntent::Home)],
                )]],
            )
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        navigate(&mut state, &template, &NavIntent::OpenFolder(raid)).unwrap();
        let input = FakeInputSender::new();

        let outcome = press(
            &ComponentId::new("go_home"),
            Gesture::Tap,
            &state.nav().current(),
            &template,
            &mut state,
            &input,
            &FakeKeybindProvider::new(vec![], ActionCatalog::from_actions([])),
            &FakeClock::new(),
        );

        // The steps go home; the folder's `close` does not run after them.
        assert_eq!(
            outcome.unwrap(),
            Outcome {
                transition: NavTransition::Pop,
                quit: false
            }
        );
        assert_eq!(state.nav().current(), ViewKey::root(page_id(0)));
        assert_eq!(
            input.recorded(),
            vec![KeyEvent::down(ScanCode(M)), KeyEvent::up(ScanCode(M))]
        );
    }

    #[test]
    fn availability_follows_every_panel_step() {
        let template = TemplateFixture::new()
            .page(vec![
                steps_button("once", 0, vec![tap_m(), nav(NavIntent::NextPage)]),
                // The second next page is past the last: only applied in
                // order does it fail.
                steps_button(
                    "twice",
                    1,
                    vec![nav(NavIntent::NextPage), nav(NavIntent::NextPage)],
                ),
                steps_button("keys", 2, vec![tap_m()]),
            ])
            .page(vec![steps_button(
                "last",
                0,
                vec![tap_m(), nav(NavIntent::NextPage)],
            )])
            .build();
        let enabled = |n: usize| {
            let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
            navigate(&mut state, &template, &NavIntent::GoToPage(page_id(n))).unwrap();
            query_render_state(&template, &state, 1)
                .view
                .page
                .components
                .iter()
                .map(|c| (c.id.clone(), c.enabled))
                .collect::<Vec<_>>()
        };
        let row = |id: &str, enabled: bool| (id.to_string(), enabled);
        assert_eq!(
            enabled(0),
            vec![row("once", true), row("twice", false), row("keys", true)]
        );
        assert_eq!(enabled(1), vec![row("last", false)]);
    }
}
