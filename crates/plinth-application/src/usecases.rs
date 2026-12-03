//! Use cases = inbound ports. Thin functions that orchestrate the domain and the
//! outbound ports. The UI layer (in a later phase) calls these entry points; it
//! never touches the ports or the domain directly.

use std::time::Duration;

use plinth_domain::{
    Action, AppAction, Component, ComponentId, Container, DeckIndex, DomainError, GameAction,
    ImageRef, KeyMacro, KeySequence, KeyStepKind, NavIntent, NavTransition, Refusal, RuntimeState,
    Template, ViewKey,
};

use crate::dto::{ActionKind, ComponentView, CurrentView, PageView, RenderState};
use crate::ports::{
    Clock, GameKeybindProvider, InputSender, KeyEvent, ProviderError, ResolveError, TemplateError,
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
/// None before the first step or after the last.
pub const MACRO_STEP_GAP: Duration = Duration::from_millis(30);

/// LoadTemplate — loads an already-validated template from a `TemplateSource`.
pub fn load_template<S: TemplateSource>(source: &S, reference: &str) -> Result<Template, AppError> {
    Ok(source.load(reference)?)
}

/// RefreshKeybinds — re-reads the game's real keybind configuration.
pub fn refresh_keybinds<P: GameKeybindProvider>(provider: &mut P) -> Result<(), AppError> {
    Ok(provider.refresh()?)
}

/// Navigate — moves as `intent` says, through the lock first, and reports
/// the transition.
pub fn navigate(
    state: &mut RuntimeState,
    template: &Template,
    intent: &NavIntent,
) -> Result<NavTransition, AppError> {
    Ok(state.apply(&AppAction::Navigate(intent.clone()), template)?)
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
/// have is `UnknownComponent`. Then the lock and the dispatch: an app action
/// only changes the `RuntimeState`, a game or key action only sends keys.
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

    // The split by type is the security guarantee: an app action only
    // mutates the `RuntimeState` (never injects keys); a game or key action
    // only emits keys (never touches navigation). A button cannot do both.
    match &component.action {
        // Every app action goes through the one lock gate, quitting too.
        Action::App(app) => Ok(Outcome {
            transition: state.apply(app, template)?,
            quit: matches!(app, AppAction::Quit),
        }),
        Action::Game(game) => {
            let binding = resolve_binding(provider, game)?;
            run_sequence(&binding, &component.id, state, input, clock)?;
            Ok(Outcome {
                transition: NavTransition::None,
                quit: false,
            })
        }
        Action::Keys(keys) => {
            run_macro(keys, input, clock)?;
            Ok(Outcome {
                transition: NavTransition::None,
                quit: false,
            })
        }
    }
}

fn resolve_binding<P: GameKeybindProvider>(
    provider: &P,
    game: &GameAction,
) -> Result<KeySequence, AppError> {
    provider.resolve(game).map_err(|e| match e {
        ResolveError::NotBound(g) => AppError::Domain(DomainError::ActionNotBound(g.0)),
        other => AppError::Resolve(other),
    })
}

/// Expands a `KeySequence` into input events, interleaving `Clock::sleep` on
/// `Hold` steps. `Toggle` steps read/write the component's toggle state in the
/// `RuntimeState`.
fn run_sequence<I: InputSender, C: Clock>(
    sequence: &KeySequence,
    component_id: &ComponentId,
    state: &mut RuntimeState,
    input: &I,
    clock: &C,
) -> Result<(), AppError> {
    for step in sequence.steps() {
        match step.kind {
            KeyStepKind::Press => {
                input.emit(&[KeyEvent::down(step.code), KeyEvent::up(step.code)])?;
            }
            KeyStepKind::Hold(dur) => {
                input.emit(&[KeyEvent::down(step.code)])?;
                clock.sleep(dur);
                input.emit(&[KeyEvent::up(step.code)])?;
            }
            KeyStepKind::Toggle => {
                // A press that flips the state in the game; we mirror the
                // perceived state in the runtime so the UI can highlight it.
                state.flip_toggle(component_id);
                input.emit(&[KeyEvent::down(step.code), KeyEvent::up(step.code)])?;
            }
        }
    }
    Ok(())
}

/// Fires a literal macro: each chord in one batch (modifiers down in order,
/// key down, key up, modifiers up in reverse), with [`MACRO_STEP_GAP`]
/// between chords. It never reads or writes the runtime state.
fn run_macro<I: InputSender, C: Clock>(
    keys: &KeyMacro,
    input: &I,
    clock: &C,
) -> Result<(), AppError> {
    for (i, chord) in keys.steps().iter().enumerate() {
        if i > 0 {
            clock.sleep(MACRO_STEP_GAP);
        }
        let mut events: Vec<KeyEvent> = chord
            .modifiers()
            .iter()
            .map(|&code| KeyEvent::down(code))
            .collect();
        events.push(KeyEvent::down(chord.key()));
        events.push(KeyEvent::up(chord.key()));
        events.extend(
            chord
                .modifiers()
                .iter()
                .rev()
                .map(|&code| KeyEvent::up(code)),
        );
        input.emit(&events)?;
    }
    Ok(())
}

/// The id of a template's image for the UI: `t<generation>i<index>`. The
/// host raises `generation` on every template it loads, so an id never
/// points to an image of the template before.
pub fn image_id(generation: u64, image: ImageRef) -> String {
    format!("t{generation}i{}", image.0)
}

/// Whether a press on a key with `action` now would do what it says: an app
/// action through the same gate as `apply`, the lock and the edges; a game or
/// key action is never refused by either.
pub(crate) fn is_available(action: &Action, state: &RuntimeState, template: &Template) -> bool {
    match action {
        Action::App(a) => state.can(a, template),
        Action::Game(_) | Action::Keys(_) => true,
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
        },
        toggled: state.toggle_state(&c.id),
        enabled: is_available(&c.action, state, template),
    };

    let mut pages = Vec::new();
    let mut sidebar: Vec<ComponentView> = Vec::new();
    for container in template.containers() {
        match container {
            Container::Page { index, page } => {
                let grid = page.grid_size();
                pages.push(PageView {
                    components: page.components().iter().map(to_view).collect(),
                    rows: grid.rows,
                    cols: grid.cols,
                    background_id: template
                        .page_background(index)
                        .map(|background| image_id(generation, background)),
                });
            }
            Container::Sidebar(bar) => {
                // The sidebar is one column, shown top to bottom by `row`
                // (then `col`), whatever order the template lists its
                // buttons in. The sort is stable.
                sidebar = bar.components.iter().map(to_view).collect();
                sidebar.sort_by_key(|c| (c.row, c.col));
            }
        }
    }

    // A state only holds pages of its template: the host rebuilds it with
    // every template (`panel.rs`, `put_template`).
    let page_index = state.nav().position(template).unwrap_or(0);
    let key = state.nav().current();
    let view = CurrentView {
        page_index,
        page_count: DeckIndex::page_count(template, key.deck()),
        page: pages[page_index].clone(),
        key,
    };

    RenderState {
        view,
        pages,
        current_page: page_index,
        sidebar,
        sidebar_side: state.sidebar_side(),
        locked: state.is_locked(),
        theme: theme_vars(template.theme()),
        page_transition_ms: template.theme().ms("motion.page-transition").unwrap_or(0),
        effects: template.effects(),
    }
}
