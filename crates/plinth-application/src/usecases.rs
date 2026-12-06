//! Use cases = inbound ports. Thin functions that orchestrate the domain and the
//! outbound ports. The UI layer (in a later phase) calls these entry points; it
//! never touches the ports or the domain directly.

use std::time::Duration;

use plinth_domain::{
    Action, AfterPress, AppAction, Component, ComponentId, DeckId, DeckIndex, DomainError,
    ImageRef, NavIntent, NavTransition, Refusal, RuntimeState, Template, ViewKey, Visible,
};

use crate::dto::{ActionKind, ComponentView, Crumb, CurrentView, PageView, RenderState};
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

/// Press — the one use case of a press on a component.
///
/// `seen` is the view the press was made on. Before anything is sent it is
/// refused if `seen` is not the view on screen (`StaleView`) or the
/// component is not in it (`NotVisible`); a component the template does not
/// have is `UnknownComponent`. Then it is refused if the lock blocks the
/// button, as its [`Component::lock_rule`] says (`LockEngaged`), whatever
/// its action. Then the action is compiled to a
/// [`Plan`](crate::plan::Plan), which refuses an unbound game action, an
/// app action an edge stops or a press too long before anything is sent,
/// and the plan is run: each step does exactly one thing, an app step only
/// changes the `RuntimeState` and a key step only sends keys; a button's
/// `steps` may hold both kinds.
///
/// A button on the page of a folder that sends keys and changes nothing
/// (a game, key or steps button) then does what the folder's `after_press`
/// says, once its keys went out. A button whose `steps` change the view
/// does not.
pub fn press<I, P, C>(
    component: &ComponentId,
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

    // The lock, as the button's rule says, before anything is compiled: a
    // key it blocks sends nothing.
    let rule = component.lock_rule();
    if !state.lock_allows(rule) {
        return Err(Refusal::LockEngaged.into());
    }

    // The split by step is the security guarantee: an app step only
    // mutates the `RuntimeState` (never injects keys); a game or key step
    // only emits keys (never touches navigation). `compile` refuses before
    // anything is sent; every app action goes through the one lock gate,
    // quitting too.
    let mut plan = compile(&component.action, rule, provider, state, template)?;
    plan.on_success
        .extend(after_press(&visible, component, state, template));
    run_plan(&plan, state, template, input, clock)
}

/// What a press on `component` of `visible` does after its keys went out:
/// close the folder on screen (`Back`) or go back to the root (`Home`), as
/// the folder's `after_press` says; `stay` does nothing. Only a game, key or
/// steps button on the folder's page closes it, not one in the sidebar, not
/// one whose steps hold a panel action (it already chose the view), and
/// not with the lock on: the keys go out and the view stays.
fn after_press(
    visible: &Visible<'_>,
    component: &Component,
    state: &RuntimeState,
    template: &Template,
) -> Option<AppAction> {
    let DeckId::Folder(folder) = visible.key().deck() else {
        return None;
    };
    // A sequence with a panel step already chose the view; one without
    // always sends keys, since it cannot end with a wait.
    let sends_keys = match &component.action {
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

/// Whether a press on `component` now would do what it says: not while the
/// lock blocks it, as its `lock_rule` says; then an app action through the
/// same gate as `apply`, the edges; a sequence, its panel steps applied in
/// order on a copy of the state, each through that gate; a game or key
/// action is never refused by an edge.
pub(crate) fn is_available(
    component: &Component,
    state: &RuntimeState,
    template: &Template,
) -> bool {
    let rule = component.lock_rule();
    if !state.lock_allows(rule) {
        return false;
    }
    match &component.action {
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
        enabled: is_available(c, state, template),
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
